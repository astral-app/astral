use std::cell::Cell;

use crate::runtime::java::GlobalRef;
use astral_core::app;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject};

use crate::network::byte_string;
use crate::phoenix::classes::{self};
use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

use super::control::{close, dispatch_local};
use super::delivery::{after_message, drain_queued, with_delivery};
use super::voice::is_voice;

use super::{
    DELIVERING, HOOKED_LISTENERS, INVALID_SESSION, forget_stream, has_stream, session, snapshot,
    with_stream,
};

fn incoming_frame<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
    method: &GlobalRef,
) -> Result<JObject<'local>> {
    let message = java::argument(env, chain, 1)?;

    if message.is_null() {
        return java::proceed(env, chain);
    }

    let frame = java::text(env, &message)?;
    let socket = java::argument(env, chain, 0)?;

    if is_voice(env, &socket)? {
        let Some(outgoing) = app::process_voice_gateway_message(&frame) else {
            return java::proceed(env, chain);
        };

        let outgoing = java::string(env, &outgoing)?;

        return reflection::proceed_replacing(env, chain, 1, &outgoing);
    }

    let result = match changed_text(&frame) {
        None => java::proceed(env, chain)?,
        Some(outgoing) => {
            let outgoing = java::string(env, &outgoing)?;
            reflection::proceed_replacing(env, chain, 1, &outgoing)?
        }
    };

    let followed = after_message(env, &socket, method);
    java::log_failure(env, "follow a gateway message", followed);

    Ok(result)
}

pub(super) fn changed_text(frame: &str) -> Option<String> {
    let processed = app::process_gateway_message(frame);

    if !app::staff_dev_tools_enabled() {
        return processed;
    }

    app::with_staff_ready(processed.as_deref().unwrap_or(frame)).or(processed)
}

fn drop_stream(env: &mut Env, listener: &JObject, socket: &JObject, error: &str) {
    log(&format!(
        "Failed to decode a compressed gateway frame, reconnecting: {error}"
    ));
    let forgotten = forget_stream(env, listener);
    java::log_failure(env, "forget the gateway zstd stream", forgotten);
    let closed = close(env, socket);
    java::log_failure(env, "close the gateway", closed);
}

fn decoded_frame(
    env: &mut Env,
    listener: &JObject,
    frame: &[u8],
) -> Result<std::result::Result<String, String>> {
    let decoded = with_stream(env, listener, |stream| stream.decode(frame))?;

    Ok(decoded.map_or_else(
        || Err("no zstd stream".to_owned()),
        |decoded| decoded.map_err(|error| error.to_string()),
    ))
}

/// The bytes Discord gets instead of `frame`, or `None` when it can have the message as it came.
fn replaced_frame(
    env: &mut Env,
    listener: &JObject,
    frame: &[u8],
    text: &str,
    changed: Option<&str>,
) -> Result<Option<Vec<u8>>> {
    with_stream(env, listener, |stream| {
        let passes = changed.is_none() && stream.passes(frame);
        (!passes).then(|| stream.write(changed.unwrap_or(text)))
    })?
    .ok_or_else(|| reflection::missing("the gateway zstd stream"))
}

fn incoming_binary<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
    method: &GlobalRef,
) -> Result<JObject<'local>> {
    let socket = java::argument(env, chain, 0)?;
    let message = java::argument(env, chain, 1)?;
    let listener = java::this_object(env, chain)?;

    if message.is_null() || DELIVERING.with(Cell::get) || !has_stream(env, &listener)? {
        return java::proceed(env, chain);
    }

    let received = byte_string::bytes_of(env, &message)?;

    let text = match decoded_frame(env, &listener, &received)? {
        Ok(text) => text,
        Err(error) => {
            drop_stream(env, &listener, &socket, &error);
            return Ok(JObject::null());
        }
    };

    let changed = changed_text(&text);
    let result = with_delivery(|| -> Result<JObject<'local>> {
        let replaced = replaced_frame(env, &listener, &received, &text, changed.as_deref())?;

        let result = match replaced {
            None => java::proceed(env, chain)?,
            Some(bytes) => {
                let frame = byte_string::from_bytes(env, &bytes)?;
                reflection::proceed_replacing(env, chain, 1, &frame)?
            }
        };

        if let Some(current) = snapshot() {
            drain_queued(env, &current, method);
        }

        Ok(result)
    })?;
    let followed = after_binary(env, &socket, method);
    java::log_failure(env, "follow a compressed gateway message", followed);

    Ok(result)
}

fn after_binary(env: &mut Env, from: &JObject, method: &GlobalRef) -> Result<()> {
    {
        let mut guard = session();

        let Some(current) = guard.as_mut() else {
            return Ok(());
        };

        if !env.is_same_object(current.socket.as_obj(), from)? {
            return Ok(());
        }

        current.on_binary = Some(method.clone());

        if !current.uncompressed || !app::take_invalid_gateway_session() {
            return Ok(());
        }
    }

    if dispatch_local(env, INVALID_SESSION) {
        log("Asked Discord for a new gateway session");
    }

    Ok(())
}

fn hook_binary_listener(env: &mut Env, listener: &JClass, socket_type: &JClass) -> Result<()> {
    let name = reflection::class_name(env, listener)?;
    let okio = classes::classes()?.okio_package.clone();
    let void = reflection::primitive(env, "java/lang/Void")?;
    let mut binaries = Vec::new();

    for method in reflection::declared_methods(env, listener)? {
        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.len() == 2
            && reflection::same(env, &returned, &void)?
            && reflection::assignable(env, &parameters[0], socket_type)?
            && reflection::package_of(&reflection::class_name(env, &parameters[1])?) == okio
        {
            binaries.push((
                method,
                crate::runtime::java::typed::<JClass>(env.new_local_ref(&parameters[1])?),
            ));
        }
    }

    if binaries.len() != 1 {
        log(&format!(
            "{name} has {} binary message callbacks; compressed gateway frames are not processed",
            binaries.len()
        ));
        return Ok(());
    }

    let (method, byte_string_class) = binaries.remove(0);
    byte_string::learn(env, &byte_string_class)?;
    let method_name = reflection::member_name(env, &method)?;
    let global = java::keep(env, &method)?;
    java::hook(env, &method, move |env, chain| {
        incoming_binary(env, chain, &global)
    })?;
    log(&format!(
        "Hooked compressed Phoenix WebSocket messages through {name}.{method_name}"
    ));

    Ok(())
}

pub(super) fn hook_listener(env: &mut Env, listener: &JClass, socket_type: &JClass) -> Result<()> {
    let name = reflection::class_name(env, listener)?;

    if !HOOKED_LISTENERS.first(name.clone()) {
        return Ok(());
    }

    let binary = hook_binary_listener(env, listener, socket_type);
    java::log_failure(env, "hook compressed WebSocket messages", binary);
    let void = reflection::primitive(env, "java/lang/Void")?;
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let mut messages = Vec::new();

    for method in reflection::declared_methods(env, listener)? {
        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.len() == 2
            && reflection::same(env, &returned, &void)?
            && reflection::assignable(env, &parameters[0], socket_type)?
            && reflection::same(env, &parameters[1], &string)?
        {
            messages.push(method);
        }
    }

    if messages.len() != 1 {
        log(&format!(
            "{name} has {} text message callbacks; its WebSocket messages are not processed",
            messages.len()
        ));
        return Ok(());
    }

    let method = messages.remove(0);
    let method_name = reflection::member_name(env, &method)?;
    let global = java::keep(env, &method)?;
    java::hook(env, &method, move |env, chain| {
        incoming_frame(env, chain, &global)
    })?;
    log(&format!(
        "Hooked Phoenix WebSocket messages through {name}.{method_name}"
    ));

    Ok(())
}
