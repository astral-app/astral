use std::cell::Cell;
use std::sync::{Arc, Mutex, OnceLock};

use crate::runtime::java::GlobalRef;
use astral_core::app::exchange;
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JObject, JValue};

use crate::phoenix::classes::{self, local};
use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

pub use discord_requests::send_discord_request;
use interceptor::{add_interceptor, install_unwrapping, intercept_carrying};
use shape::{global, verify_shape};

mod bodies;
mod discord_requests;
mod headers;
mod interceptor;
mod requests;
mod responses;
mod shape;
mod urls;

const CARRIED: &str = "astral carried failure";
const INTERCEPTOR_FIELD: &str = "c";
const STAGES: u32 = exchange::BLOCK | exchange::MARK_STAFF | exchange::INTERCEPT;
const MAX_BODY_WRAPPERS: usize = 4;
const NO_ANSWER: &str = "Discord could not be reached";
const UNREADABLE: &str = "the answer could not be read";
const API_PREFIX: &str = "/api/v";
const NOT_READY: &str = "Discord has not called its API yet";

const DROPPED_TEMPLATE_HEADERS: [&str; 9] = [
    "content-length",
    "content-type",
    "content-encoding",
    "x-context-properties",
    "x-audit-log-reason",
    "if-none-match",
    "if-modified-since",
    "range",
    "idempotency-key",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Before,
    Proceeded,
    ProceedFailed,
}

thread_local! {
    static PROGRESS: Cell<Progress> = const { Cell::new(Progress::Before) };
}

struct Shape {
    chain_request: GlobalRef,
    chain_proceed: GlobalRef,
    request_url: GlobalRef,
    request_method: GlobalRef,
    request_headers: GlobalRef,
    request_body: GlobalRef,
    builder_request: GlobalRef,
    builder_protocol: GlobalRef,
    builder_code: GlobalRef,
    builder_message: GlobalRef,
    builder_body: GlobalRef,
    build: GlobalRef,
    response: GlobalRef,
    response_status: GlobalRef,
    response_headers: GlobalRef,
    response_body: GlobalRef,
    headers_constructor: GlobalRef,
    http11: GlobalRef,
    source_of_stream: GlobalRef,
    buffered_source: GlobalRef,
    body_constructor: GlobalRef,
}

#[derive(Clone)]
struct Template {
    request: GlobalRef,
    client: GlobalRef,
    call_class: GlobalRef,
}

static SHAPE: OnceLock<Shape> = OnceLock::new();
static TEMPLATE: Mutex<Option<Template>> = Mutex::new(None);
static BUFFER_CLASS: OnceLock<GlobalRef> = OnceLock::new();

fn shape() -> Result<&'static Shape> {
    SHAPE
        .get()
        .ok_or(Error::NullPtr("Phoenix's OkHttp shape is not verified"))
}

fn set_progress(progress: Progress) {
    PROGRESS.with(|cell| cell.set(progress));
}

fn progress() -> Progress {
    PROGRESS.with(Cell::get)
}

fn proceed<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    request: &JObject,
) -> Result<JObject<'local>> {
    let shape = shape()?;

    match reflection::invoke(env, shape.chain_proceed.as_obj(), chain, &[request]) {
        Ok(response) => {
            set_progress(Progress::Proceeded);
            astral_core::app::bridge_compare::hook_reply();
            Ok(response)
        }
        Err(error) => {
            set_progress(Progress::ProceedFailed);
            Err(error)
        }
    }
}

struct ReadResponse<'local> {
    body: JObject<'local>,
    status: i32,
    headers: Vec<(String, String)>,
}

pub fn install(env: &mut Env) -> Result<()> {
    let verified = verify_shape(env)?;
    let _ = SHAPE.set(verified);
    let classes = classes::classes()?;
    let interceptor_type = local(env, &classes.interceptor)?;
    let interceptor = java::proxy(
        env,
        &interceptor_type,
        Arc::new(|env, invocation| {
            if invocation.method != "a" {
                return Ok(JObject::null());
            }

            let chain = java::element(env, &invocation.arguments, 0)?;

            if chain.is_null() {
                return Ok(JObject::null());
            }

            intercept_carrying(env, &chain)
        }),
    )?;
    let interceptor = global(env, &interceptor)?;
    install_unwrapping(env)?;
    let builder_type = local(env, &classes.builder)?;
    let client_type = local(env, &classes.client)?;
    let field = reflection::named_field(env, &builder_type, INTERCEPTOR_FIELD)?;
    let field = global(env, &field)?;
    let parameters = java::class_array(env, &[&builder_type])?;
    let constructor = env
        .call_method(
            &client_type,
            jni::jni_str!("getDeclaredConstructor"),
            jni::jni_sig!("([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;"),
            &[JValue::Object(&parameters)],
        )?
        .l()?;
    java::hook(env, &constructor, move |env, chain| {
        let builder = java::argument(env, chain, 0)?;
        let added = add_interceptor(env, &builder, field.as_obj(), interceptor.as_obj());
        java::log_failure(env, "add the Phoenix network interceptor", added);
        java::proceed(env, chain)
    })?;
    log("Hooked Phoenix's shaded OkHttp client");

    Ok(())
}
