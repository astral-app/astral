use std::sync::atomic::Ordering;

use astral_core::app;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::JObject;

use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

use super::delivery::{deliver_invalid_session, dispatch_binary};
use super::{GOING_AWAY, INVALID_SESSION, INVALIDATE_AFTER_HELLO, has_stream, snapshot};

pub fn dispatch_local(env: &mut JNIEnv, message: &str) -> bool {
    let Some(current) = snapshot() else {
        return false;
    };

    if let Some(method) = current.on_binary.clone().filter(|_| {
        current.uncompressed && has_stream(env, current.listener.as_obj()).unwrap_or(false)
    }) {
        return dispatch_binary(env, &current, &method, message);
    }

    let Some(method) = current.on_message.filter(|_| current.uncompressed) else {
        return false;
    };

    let delivered = java::string(env, message).and_then(|message| {
        reflection::invoke(
            env,
            method.as_obj(),
            current.listener.as_obj(),
            &[current.socket.as_obj(), &message],
        )
        .map(drop)
    });

    match delivered {
        Ok(()) => true,
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to deliver a local gateway event: {described}"
            ));
            false
        }
    }
}

pub fn send(env: &mut JNIEnv, message: &str) -> bool {
    let Some(current) = snapshot() else {
        return false;
    };

    let Some(sender) = current.sender else {
        return false;
    };

    let sent = java::string(env, message)
        .and_then(|message| {
            reflection::invoke(env, sender.as_obj(), current.socket.as_obj(), &[&message])
        })
        .and_then(|result| {
            if result.is_null() {
                return Ok(false);
            }

            env.call_method(&result, "booleanValue", "()Z", &[])?.z()
        });

    match sent {
        Ok(sent) => sent,
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to send a gateway frame: {described}"));
            false
        }
    }
}

fn close_method<'local>(env: &mut JNIEnv<'local>, socket: &JObject) -> Result<JObject<'local>> {
    let class = reflection::class_of(env, socket)?;
    let int = reflection::primitive(env, "java/lang/Integer")?;
    let boolean = reflection::primitive(env, "java/lang/Boolean")?;
    let string = env.find_class("java/lang/String")?;
    let mut found = Vec::new();

    for method in reflection::public_methods(env, &class)? {
        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.len() == 2
            && reflection::same(env, &parameters[0], &int)?
            && reflection::same(env, &parameters[1], &string)?
            && reflection::same(env, &returned, &boolean)?
        {
            found.push(method);
        }
    }

    if found.len() != 1 {
        return Err(reflection::missing("a single WebSocket close method"));
    }

    Ok(found.remove(0))
}

pub(super) fn close(env: &mut JNIEnv, socket: &JObject) -> Result<()> {
    let method = close_method(env, socket)?;
    let code = java::boxed_int(env, GOING_AWAY)?;
    reflection::invoke(env, &method, socket, &[&code, &JObject::null()])?;

    Ok(())
}

pub fn restart(env: &mut JNIEnv) {
    let staff_tools = app::staff_dev_tools_enabled();

    let Some(current) = snapshot() else {
        return;
    };

    if current.uncompressed
        && !staff_tools
        && current.on_binary.is_some()
        && has_stream(env, current.listener.as_obj()).unwrap_or(false)
    {
        if dispatch_local(env, INVALID_SESSION) {
            log("Asked Discord for a new gateway session");
        }

        return;
    }

    if let Some(method) = current
        .on_message
        .as_ref()
        .filter(|_| current.uncompressed && !staff_tools)
    {
        deliver_invalid_session(
            env,
            current.listener.as_obj(),
            current.socket.as_obj(),
            method.as_obj(),
        );
        return;
    }

    INVALIDATE_AFTER_HELLO.store(true, Ordering::Release);

    match close(env, current.socket.as_obj()) {
        Ok(()) => log("Closed the gateway so it reconnects with the new settings"),
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to close the gateway: {described}"));
        }
    }
}
