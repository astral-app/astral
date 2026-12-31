use astral_core::app;
use astral_core::app::exchange::{self, Decision};
use astral_core::lua::host::http::HttpRequest;
use astral_core::support::address::{host_of, path_of};
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JThrowable, JValue};

use crate::phoenix::classes::{self, local};
use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

use super::bodies::body_bytes;
use super::headers::{header_value, request_headers};
use super::requests::rebuilt_request;
use super::responses::{finish_response, local_response, no_content};
use super::shape::global;
use super::urls::remove_gateway_compression;

use super::{
    API_PREFIX, CARRIED, NO_ANSWER, Progress, STAGES, TEMPLATE, Template, UNREADABLE, proceed,
    progress, set_progress, shape,
};

fn read_exchange(env: &mut Env, request: &JObject, method: &str) -> Result<(Decision, Vec<u8>)> {
    let shape = shape()?;
    let url = reflection::get(env, shape.request_url.as_obj(), request)?;

    if url.is_null() {
        return Err(reflection::missing("Phoenix request URL"));
    }

    let url = reflection::to_text(env, &url)?;
    let headers = request_headers(env, request)?;
    let body = reflection::get(env, shape.request_body.as_obj(), request)?;

    let body = if body.is_null() {
        Vec::new()
    } else {
        body_bytes(env, &body)?
    };

    let outgoing = HttpRequest {
        method: method.to_owned(),
        url,
        path: String::new(),
        headers,
        body: body.clone(),
        ..HttpRequest::default()
    };

    Ok((exchange::begin_request(outgoing, STAGES), body))
}

pub(super) fn logged<T>(env: &mut Env, operation: &str, outcome: Result<T>) -> Option<T> {
    match outcome {
        Ok(value) => Some(value),
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to {operation}: {described}"));
            None
        }
    }
}

/// Tells addons about a request that failed, which may call into Java, and leaves its exception as it was.
fn abandoned(env: &mut Env, exchange: u64, error: Error) -> Error {
    let thrown = env.exception_occurred();
    env.exception_clear();
    exchange::abandon(exchange, NO_ANSWER);

    match thrown {
        Some(thrown) => env.throw(thrown).err().unwrap_or(error),
        None => error,
    }
}

fn forward<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    request: &JObject,
    changed: Option<&HttpRequest>,
    sent_bytes: &[u8],
    exchange_id: Option<u64>,
) -> Result<JObject<'local>> {
    let rebuilt = changed.and_then(|changed| {
        let outcome = rebuilt_request(env, request, changed, sent_bytes);
        logged(env, "rewrite a Discord request for a plugin", outcome)
    });

    let outgoing = match &rebuilt {
        Some(rebuilt) => rebuilt,
        None => request,
    };

    let response = match proceed(env, chain, outgoing) {
        Ok(response) => response,
        Err(error) => {
            return Err(match exchange_id {
                Some(id) => abandoned(env, id, error),
                None => error,
            });
        }
    };

    let Some(id) = exchange_id else {
        return Ok(response);
    };

    if response.is_null() {
        exchange::abandon(id, NO_ANSWER);
        return Ok(response);
    }

    let finished = finish_response(env, &response, id);

    if logged(env, "change a Discord response for a plugin", finished).is_none() {
        exchange::abandon(id, UNREADABLE);
    }

    Ok(response)
}

fn exchange_request<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    request: &JObject,
    method: &str,
) -> Result<JObject<'local>> {
    let decision = read_exchange(env, request, method);

    let Some((decision, sent_bytes)) = logged(env, "read a Discord request for plugins", decision)
    else {
        return proceed(env, chain, request);
    };

    match decision {
        Decision::Block => no_content(env, request),
        Decision::Respond(answer) => {
            let answered = local_response(env, request, &answer);

            match logged(env, "answer a Discord request for a plugin", answered) {
                Some(answered) => Ok(answered),
                None => proceed(env, chain, request),
            }
        }
        Decision::Forward {
            request: changed,
            exchange,
        } => forward(
            env,
            chain,
            request,
            changed.as_ref(),
            &sent_bytes,
            exchange.filter(|id| *id != 0),
        ),
    }
}

fn find_call<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    client: &JClass,
) -> Result<Option<JObject<'local>>> {
    let chain_class = reflection::class_of(env, chain)?;

    for field in reflection::instance_fields(env, &chain_class)? {
        let value = reflection::get(env, &field, chain)?;

        if value.is_null() {
            continue;
        }

        let value_class = reflection::class_of(env, &value)?;

        if !reflection::fields_of_type(env, &value_class, client)?.is_empty() {
            return Ok(Some(value));
        }
    }

    Ok(None)
}

fn remember_template(
    env: &mut Env,
    chain: &JObject,
    request: &JObject,
    host: &str,
    path: &str,
) -> Result<()> {
    if host != "discord.com" || !path.starts_with(API_PREFIX) {
        return Ok(());
    }

    let headers = request_headers(env, request)?;

    if header_value(&headers, "authorization").is_none_or(str::is_empty) {
        return Ok(());
    }

    let request = global(env, request)?;
    let mut held = TEMPLATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if let Some(template) = held.as_mut() {
        template.request = request;
        return Ok(());
    }

    drop(held);
    let classes = classes::classes()?;
    let client_class = local(env, &classes.client)?;

    let Some(call) = find_call(env, chain, &client_class)? else {
        return Ok(());
    };

    let call_class = reflection::class_of(env, &call)?;
    let client_field = reflection::fields_of_type(env, &call_class, &client_class)?.remove(0);
    let client = reflection::get(env, &client_field, &call)?;

    let template = Template {
        request,
        client: global(env, &client)?,
        call_class: global(env, &call_class)?,
    };

    *TEMPLATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(template);

    Ok(())
}

fn intercept<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    request: &JObject,
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let url = reflection::get(env, shape.request_url.as_obj(), request)?;

    if url.is_null() {
        return proceed(env, chain, request);
    }

    let address = reflection::to_text(env, &url)?;
    let host = host_of(&address);
    let path = path_of(&address);
    let remembered = remember_template(env, chain, request, &host, &path);
    logged(env, "remember Discord's API request shape", remembered);
    let method = reflection::get(env, shape.request_method.as_obj(), request)?;
    let method = Some(java::text(env, &method)?)
        .filter(|method| !method.is_empty())
        .unwrap_or_else(|| "GET".into());
    app::bridge_compare::hook_request(&method, &address);
    let flags = exchange::plan_flags(&method, &address, false);

    if flags & exchange::BLOCK != 0 {
        app::note_blocked_request();
        log(&format!("Blocked telemetry request {path}"));
        return no_content(env, request);
    }

    if flags & exchange::PLAIN_GATEWAY != 0 {
        let removed = remove_gateway_compression(env, &url, &address);
        logged(env, "remove gateway compression", removed);
    }

    if flags & (exchange::MARK_STAFF | exchange::INTERCEPT) == 0 {
        return proceed(env, chain, request);
    }

    exchange_request(env, chain, request, &method)
}

fn carry_checked(env: &mut Env) -> Result<()> {
    let Some(thrown) = reflection::take_exception(env)? else {
        return Ok(());
    };

    if env.is_instance_of(&thrown, jni::jni_str!("java/lang/RuntimeException"))?
        || env.is_instance_of(&thrown, jni::jni_str!("java/lang/Error"))?
    {
        return env.throw(thrown);
    }

    let message = env.new_string(CARRIED)?;
    let carried = env.new_object(
        jni::jni_str!("java/lang/RuntimeException"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/Throwable;)V"),
        &[JValue::Object(&message), JValue::Object(&thrown)],
    )?;

    env.throw(crate::runtime::java::typed::<JThrowable>(carried))
}

pub(super) fn intercept_carrying<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let request = reflection::get(env, shape.chain_request.as_obj(), chain)?;

    if request.is_null() {
        return Ok(JObject::null());
    }

    set_progress(Progress::Before);
    let outcome = intercept(env, chain, &request);

    match (outcome, progress()) {
        (Ok(response), _) => Ok(response),
        (Err(error), Progress::ProceedFailed) => {
            carry_checked(env)?;
            Err(error)
        }
        (Err(error), Progress::Before) => {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to process a Phoenix request: {described}"));
            proceed(env, chain, &request).inspect_err(|_| {
                let _ = carry_checked(env);
            })
        }
        (Err(error), Progress::Proceeded) => Err(error),
    }
}

fn unwrap_carried(env: &mut Env) -> Result<()> {
    let Some(thrown) = reflection::take_exception(env)? else {
        return Ok(());
    };

    if !env.is_instance_of(&thrown, jni::jni_str!("java/lang/RuntimeException"))? {
        return env.throw(thrown);
    }

    let message = env
        .call_method(
            &thrown,
            jni::jni_str!("getMessage"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    if java::text(env, &message)? != CARRIED {
        return env.throw(thrown);
    }

    let cause = env
        .call_method(
            &thrown,
            jni::jni_str!("getCause"),
            jni::jni_sig!("()Ljava/lang/Throwable;"),
            &[],
        )?
        .l()?;

    if cause.is_null() {
        return env.throw(thrown);
    }

    env.throw(crate::runtime::java::typed::<JThrowable>(cause))
}

pub(super) fn install_unwrapping(env: &mut Env) -> Result<()> {
    let shape = shape()?;

    java::hook_passthrough(
        env,
        shape.chain_proceed.as_obj(),
        |env, chain| match java::proceed(env, chain) {
            Ok(response) => Ok(response),
            Err(Error::JavaException) => {
                unwrap_carried(env)?;
                Err(Error::JavaException)
            }
            Err(other) => Err(other),
        },
    )
}

pub(super) fn add_interceptor(
    env: &mut Env,
    builder: &JObject,
    field: &JObject,
    interceptor: &JObject,
) -> Result<()> {
    if builder.is_null() {
        return Ok(());
    }

    let configured = reflection::get(env, field, builder)?;

    if configured.is_null() {
        return Ok(());
    }

    let present = env
        .call_method(
            &configured,
            jni::jni_str!("contains"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(interceptor)],
        )?
        .z()?;

    if present {
        return Ok(());
    }

    let replacement = env.new_object(
        jni::jni_str!("java/util/ArrayList"),
        jni::jni_sig!("(Ljava/util/Collection;)V"),
        &[JValue::Object(&configured)],
    )?;
    env.call_method(
        &replacement,
        jni::jni_str!("add"),
        jni::jni_sig!("(Ljava/lang/Object;)Z"),
        &[JValue::Object(interceptor)],
    )?;

    reflection::set(env, field, builder, &replacement)
}
