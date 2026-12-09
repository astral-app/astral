use std::cell::Cell;
use std::sync::atomic::Ordering;

use astral_core::app;
use astral_core::network::gateway_url;
use astral_core::network::gateway_zstd::GatewayTranscoder;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{GlobalRef, JObject};

use crate::network::byte_string;
use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

use super::{
    DELIVERING, DELIVERY, INVALID_SESSION, INVALIDATE_AFTER_HELLO, MAX_STREAMS, Session, Snapshot,
    forget_stream, queued, session, snapshot, streams, with_stream,
};

pub(super) fn opened(
    env: &mut JNIEnv,
    socket: &JObject,
    listener: &JObject,
    uncompressed: bool,
    sender: Option<GlobalRef>,
) -> Result<()> {
    let opened = Session {
        socket: env.new_global_ref(socket)?,
        listener: env.new_global_ref(listener)?,
        sender,
        on_message: None,
        on_binary: None,
        uncompressed,
    };

    *session() = Some(opened);

    Ok(())
}

pub(super) fn prepare_stream(
    env: &mut JNIEnv,
    listener: &JObject,
    described: &str,
) -> Result<bool> {
    let wanted = app::staff_dev_tools_enabled() || app::needs_gateway_events();
    let zstd = gateway_url::is_zstd_stream(described);
    let stream = (wanted && zstd)
        .then(GatewayTranscoder::new)
        .and_then(std::result::Result::ok);
    let uncompressed = wanted && (!zstd || stream.is_some());
    forget_stream(env, listener)?;

    if let Some(stream) = stream {
        let owner = env.new_global_ref(listener)?;
        let mut streams = streams();

        if streams.len() >= MAX_STREAMS {
            streams.remove(0);
        }

        streams.push((owner, stream));
    }

    queued().clear();

    Ok(uncompressed)
}

pub(super) fn is_gateway(env: &mut JNIEnv, candidate: &JObject) -> Result<bool> {
    let Some(current) = snapshot() else {
        return Ok(false);
    };

    Ok(!candidate.is_null() && env.is_same_object(current.socket.as_obj(), candidate)?)
}

pub(super) fn deliver_invalid_session(
    env: &mut JNIEnv,
    target: &JObject,
    from: &JObject,
    method: &JObject,
) {
    let delivered = java::string(env, INVALID_SESSION)
        .and_then(|message| reflection::invoke(env, method, target, &[from, &message]).map(drop));

    match delivered {
        Ok(()) => log("Asked Discord for a new gateway session"),
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to ask Discord for a new gateway session: {described}"
            ));
        }
    }
}

pub(super) fn after_message(env: &mut JNIEnv, from: &JObject, method: &GlobalRef) -> Result<()> {
    if from.is_null() {
        return Ok(());
    }

    let target = {
        let mut guard = session();

        let Some(current) = guard.as_mut() else {
            return Ok(());
        };

        if !env.is_same_object(current.socket.as_obj(), from)? {
            return Ok(());
        }

        current.on_message = Some(method.clone());

        if !current.uncompressed || !INVALIDATE_AFTER_HELLO.swap(false, Ordering::AcqRel) {
            return Ok(());
        }

        current.listener.clone()
    };

    deliver_invalid_session(env, target.as_obj(), from, method.as_obj());

    Ok(())
}

fn deliver_binary(
    env: &mut JNIEnv,
    current: &Snapshot,
    method: &GlobalRef,
    text: &str,
) -> Result<()> {
    let encoded = with_stream(env, current.listener.as_obj(), |stream| {
        stream.encode(text.as_bytes())
    })?
    .ok_or_else(|| reflection::missing("the gateway zstd stream"))?
    .map_err(|error| reflection::missing(&format!("an encoded gateway frame: {error}")))?;
    let frame = byte_string::from_bytes(env, &encoded)?;

    reflection::invoke(
        env,
        method.as_obj(),
        current.listener.as_obj(),
        &[current.socket.as_obj(), &frame],
    )
    .map(drop)
}

pub(super) fn drain_queued(env: &mut JNIEnv, current: &Snapshot, method: &GlobalRef) {
    loop {
        let next = {
            let mut waiting = queued();
            (!waiting.is_empty()).then(|| waiting.remove(0))
        };

        let Some(text) = next else { return };
        let delivered = deliver_binary(env, current, method, &text);
        java::log_failure(env, "deliver a queued local gateway event", delivered);
    }
}

pub(super) fn with_delivery<T>(work: impl FnOnce() -> T) -> T {
    let _ordered = DELIVERY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    DELIVERING.with(|delivering| delivering.set(true));
    let result = work();
    DELIVERING.with(|delivering| delivering.set(false));

    result
}

pub(super) fn dispatch_binary(
    env: &mut JNIEnv,
    current: &Snapshot,
    method: &GlobalRef,
    message: &str,
) -> bool {
    if DELIVERING.with(Cell::get) {
        queued().push(message.to_owned());
        return true;
    }

    let delivered = with_delivery(|| {
        let delivered = deliver_binary(env, current, method, message);
        drain_queued(env, current, method);
        delivered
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
