use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use astral_core::network::gateway_zstd::GatewayTranscoder;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{GlobalRef, JObject};

use crate::phoenix::classes::{self, local};
use crate::runtime::bridge::log;
use crate::runtime::seen::Seen;
use crate::runtime::{java, reflection};

pub use control::{dispatch_local, restart, send};
use openers::{opened_socket, opener};

mod control;
mod delivery;
mod listeners;
mod openers;
mod senders;

const INVALID_SESSION: &str = r#"{"op":9,"d":false}"#;
const GOING_AWAY: i32 = 1001;

struct Session {
    socket: GlobalRef,
    listener: GlobalRef,
    sender: Option<GlobalRef>,
    on_message: Option<GlobalRef>,
    on_binary: Option<GlobalRef>,
    uncompressed: bool,
}

#[derive(Clone)]
struct Snapshot {
    socket: GlobalRef,
    listener: GlobalRef,
    sender: Option<GlobalRef>,
    on_message: Option<GlobalRef>,
    on_binary: Option<GlobalRef>,
    uncompressed: bool,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static INVALIDATE_AFTER_HELLO: AtomicBool = AtomicBool::new(false);
static HOOKED_LISTENERS: Seen<String> = Seen::new();
static HOOKED_SENDERS: Seen<String> = Seen::new();
static STREAMS: Mutex<Vec<(GlobalRef, GatewayTranscoder)>> = Mutex::new(Vec::new());
static QUEUED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static DELIVERY: Mutex<()> = Mutex::new(());
const MAX_STREAMS: usize = 4;

thread_local! {
    static DELIVERING: Cell<bool> = const { Cell::new(false) };
}

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn snapshot() -> Option<Snapshot> {
    session().as_ref().map(|current| Snapshot {
        socket: current.socket.clone(),
        listener: current.listener.clone(),
        sender: current.sender.clone(),
        on_message: current.on_message.clone(),
        on_binary: current.on_binary.clone(),
        uncompressed: current.uncompressed,
    })
}

fn streams() -> std::sync::MutexGuard<'static, Vec<(GlobalRef, GatewayTranscoder)>> {
    STREAMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn with_stream<T>(
    env: &mut JNIEnv,
    listener: &JObject,
    work: impl FnOnce(&mut GatewayTranscoder) -> T,
) -> Result<Option<T>> {
    let mut streams = streams();

    for (owner, stream) in streams.iter_mut() {
        if env.is_same_object(owner.as_obj(), listener)? {
            return Ok(Some(work(stream)));
        }
    }

    Ok(None)
}

fn has_stream(env: &mut JNIEnv, listener: &JObject) -> Result<bool> {
    Ok(with_stream(env, listener, |_| ())?.is_some())
}

fn forget_stream(env: &mut JNIEnv, listener: &JObject) -> Result<()> {
    let mut streams = streams();
    let mut kept = Vec::with_capacity(streams.len());

    for (owner, stream) in streams.drain(..) {
        if !env.is_same_object(owner.as_obj(), listener)? {
            kept.push((owner, stream));
        }
    }

    *streams = kept;

    Ok(())
}

fn queued() -> std::sync::MutexGuard<'static, Vec<String>> {
    QUEUED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn install(env: &mut JNIEnv) -> Result<()> {
    let classes = classes::classes()?;
    let client = local(env, &classes.client)?;
    let request = local(env, &classes.request)?;
    let method = opener(env, &client, &request)?;
    let socket_type = reflection::return_type(env, &method)?;
    let socket_type = env.new_global_ref(socket_type)?;
    java::hook(env, &method, move |env, chain| {
        opened_socket(env, chain, &socket_type)
    })?;
    let client_name = reflection::class_name(env, &client)?;
    let method_name = reflection::member_name(env, &method)?;
    log(&format!(
        "Hooked Phoenix WebSocket creation through {client_name}.{method_name}"
    ));

    Ok(())
}
