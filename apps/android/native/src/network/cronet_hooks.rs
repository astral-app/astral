use std::cell::Cell;

use astral_core::app::{self, bridge_traffic, exchange};
use astral_core::support::address::path_of;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject};

use crate::runtime::bridge::log;
use crate::runtime::seen::Seen;
use crate::{runtime::java, runtime::reflection};

const ENGINE_BUILDER: &str = "org.chromium.net.CronetEngine$Builder";
const NEW_REQUEST: &str = "newUrlRequestBuilder";

thread_local! {
    static IS_BUILDING: Cell<bool> = const { Cell::new(false) };
}

static HOOKED_ENGINES: Seen<String> = Seen::new();

fn blocked_replacement(url: &str) -> Option<String> {
    if exchange::plan_flags("POST", url, false) & exchange::BLOCK == 0 {
        return None;
    }

    Some(app::sink_url()).filter(|sink| !sink.is_empty())
}

fn answered_replacement(url: &str) -> Option<String> {
    if exchange::plan_flags("GET", url, false) & exchange::INTERCEPT == 0 {
        return None;
    }

    if bridge_traffic::already_handled_at(url) {
        return None;
    }

    app::answered_get_url(url)
}

fn record_blocked(url: &str) {
    app::note_blocked_request();
    log(&format!("Blocked telemetry request {}", path_of(url)));
}

fn replacement(url: &str) -> Option<String> {
    if let Some(sink) = blocked_replacement(url) {
        record_blocked(url);
        return Some(sink);
    }

    answered_replacement(url)
}

/// Cronet's builders call each other; only the first one a request reaches is looked at.
fn redirect_once<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
) -> Result<JObject<'local>> {
    if IS_BUILDING.replace(true) {
        return java::proceed(env, chain);
    }

    let builder = redirect(env, chain);
    IS_BUILDING.set(false);

    builder
}

fn redirect<'local>(env: &mut Env<'local>, chain: &JObject<'local>) -> Result<JObject<'local>> {
    let url = java::argument(env, chain, 0)?;

    if url.is_null() || !env.is_instance_of(&url, jni::jni_str!("java/lang/String"))? {
        return java::proceed(env, chain);
    }

    let address = java::text(env, &url)?;

    let Some(replaced) = replacement(&address) else {
        return java::proceed(env, chain);
    };

    let replaced = java::string(env, &replaced)?;

    reflection::proceed_replacing(env, chain, 0, &replaced)
}

fn is_request_builder(env: &mut Env, method: &JObject, string: &JClass) -> Result<bool> {
    if reflection::member_name(env, method)? != NEW_REQUEST || reflection::is_abstract(env, method)?
    {
        return Ok(false);
    }

    let parameters = reflection::parameter_types(env, method)?;

    match parameters.first() {
        Some(first) => reflection::same(env, first, string),
        None => Ok(false),
    }
}

fn hook_engine(env: &mut Env, engine: &JObject) -> Result<()> {
    let class = reflection::class_of(env, engine)?;

    if !HOOKED_ENGINES.first(reflection::class_name(env, &class)?) {
        return Ok(());
    }

    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let mut current = Some(class);

    while let Some(class) = current {
        let name = reflection::class_name(env, &class)?;

        if name == "java.lang.Object" {
            break;
        }

        for method in reflection::declared_methods(env, &class)? {
            if !is_request_builder(env, &method, &string)? {
                continue;
            }

            java::hook(env, &method, redirect_once)?;
            let count = reflection::parameter_types(env, &method)?.len();
            log(&format!("Hooked {name}.{NEW_REQUEST}({count})"));
        }

        current = reflection::superclass(env, &class)?;
    }

    Ok(())
}

pub fn install(env: &mut Env) -> Result<()> {
    let builder = java::discord_class(env, ENGINE_BUILDER, false)?
        .ok_or_else(|| reflection::missing(ENGINE_BUILDER))?;
    let build = java::declared_method(env, &builder, "buildExperimental", &[])?;
    java::hook(env, &build, |env, chain| {
        let engine = java::proceed(env, chain)?;

        if !engine.is_null() {
            let hooked = hook_engine(env, &engine);
            java::log_failure(env, "hook Cronet", hooked);
        }

        Ok(engine)
    })?;
    log("Hooked CronetEngine.Builder.buildExperimental");

    Ok(())
}
