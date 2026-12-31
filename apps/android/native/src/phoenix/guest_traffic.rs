use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use astral_core::app::bridge_traffic::{self, Carrier, DISPATCH_HEAD, Delivery};
use jni::errors::Result;
use jni::objects::{JByteArray, JClass, JObject, JValue};
use jni::sys::jlong;
use jni::{Env, JavaVM};

use crate::runtime::java::GlobalRef;
use crate::runtime::{java, reflection};

use super::guest_host;

/// A running Phoenix. Each one lives on a thread of its own.
struct Guest {
    host: Option<GlobalRef>,
    handler: GlobalRef,
    handle: Option<jlong>,
    /// Events from before Phoenix could take any.
    waiting: Vec<Delivery>,
}

#[derive(Clone, Copy)]
struct Known {
    guest: u64,
    has_host: bool,
    has_handle: bool,
}

thread_local! {
    static KNOWN: Cell<Option<Known>> = const { Cell::new(None) };
    static REDELIVERING: Cell<bool> = const { Cell::new(false) };
}

static NEXT_GUEST: AtomicU64 = AtomicU64::new(1);
static GUESTS: Mutex<BTreeMap<u64, Guest>> = Mutex::new(BTreeMap::new());
static MACHINE: OnceLock<JavaVM> = OnceLock::new();
static DISPATCH: OnceLock<GlobalRef> = OnceLock::new();

fn guests() -> MutexGuard<'static, BTreeMap<u64, Guest>> {
    GUESTS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn own_handler<'local>(env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
    let looper = env
        .call_static_method(
            jni::jni_str!("android/os/Looper"),
            jni::jni_str!("myLooper"),
            jni::jni_sig!("()Landroid/os/Looper;"),
            &[],
        )?
        .l()?;

    if looper.is_null() {
        return Ok(None);
    }

    env.new_object(
        jni::jni_str!("android/os/Handler"),
        jni::jni_sig!("(Landroid/os/Looper;)V"),
        &[JValue::Object(&looper)],
    )
    .map(Some)
}

fn known(env: &mut Env) -> Result<Option<Known>> {
    if let Some(known) = KNOWN.get() {
        return Ok(Some(known));
    }

    let Some(handler) = own_handler(env)? else {
        return Ok(None);
    };

    let known = Known {
        guest: NEXT_GUEST.fetch_add(1, Ordering::Relaxed),
        has_host: false,
        has_handle: false,
    };
    guests().insert(
        known.guest,
        Guest {
            host: None,
            handler: java::keep(env, handler)?,
            handle: None,
            waiting: Vec::new(),
        },
    );
    KNOWN.set(Some(known));

    Ok(Some(known))
}

/// The guest that calls on this thread, or `None` on a thread that is no guest's.
pub(super) fn caller(env: &mut Env, chain: &JObject) -> Result<Option<u64>> {
    let Some(known) = known(env)? else {
        return Ok(None);
    };

    if !known.has_host {
        let host = java::this_object(env, chain)?;
        let host = java::keep(env, host)?;

        if let Some(guest) = guests().get_mut(&known.guest) {
            guest.host = Some(host);
        }

        KNOWN.set(Some(Known {
            has_host: true,
            ..known
        }));
    }

    Ok(Some(known.guest))
}

fn long_argument(env: &mut Env, chain: &JObject, index: i32) -> Result<jlong> {
    let boxed = java::argument(env, chain, index)?;

    env.call_method(
        &boxed,
        jni::jni_str!("longValue"),
        jni::jni_sig!("()J"),
        &[],
    )?
    .j()
}

/// The guest this event is for, or `None` when the event comes from this module or its thread has no loop.
pub(super) fn receiver(env: &mut Env, chain: &JObject) -> Result<Option<u64>> {
    if REDELIVERING.replace(false) {
        return Ok(None);
    }

    let Some(known) = known(env)? else {
        return Ok(None);
    };

    if known.has_handle {
        return Ok(Some(known.guest));
    }

    let handle = long_argument(env, chain, 0)?;

    let waiting = guests()
        .get_mut(&known.guest)
        .map(|guest| {
            guest.handle = Some(handle);
            std::mem::take(&mut guest.waiting)
        })
        .unwrap_or_default();

    KNOWN.set(Some(Known {
        has_handle: true,
        ..known
    }));

    for delivery in waiting {
        post(env, delivery)?;
    }

    Ok(Some(known.guest))
}

/// Whether the event in this argument has to be read, from its first bytes.
pub(super) fn wants(env: &mut Env, chain: &JObject, index: i32) -> Result<bool> {
    let value = java::argument(env, chain, index)?;

    if value.is_null() {
        return Ok(false);
    }

    let bytes = java::typed::<JByteArray>(value);

    if bytes.len(env)? < DISPATCH_HEAD {
        return Ok(false);
    }

    let mut head = [0i8; DISPATCH_HEAD];
    bytes.get_region(env, 0, &mut head)?;

    Ok(bridge_traffic::wants_dispatch(&head.map(i8::cast_unsigned)))
}

fn redeliver(env: &mut Env, delivery: &Delivery) -> Result<()> {
    let handle = guests().get(&delivery.guest).and_then(|guest| guest.handle);

    let (Some(handle), Some(dispatch)) = (handle, DISPATCH.get()) else {
        return Ok(());
    };

    let handle = reflection::boxed_long(env, handle)?;
    let event = JObject::from(env.byte_array_from_slice(&delivery.frame)?);
    REDELIVERING.set(true);
    let delivered =
        reflection::invoke(env, dispatch.as_obj(), &JObject::null(), &[&handle, &event]);
    REDELIVERING.set(false);

    delivered.map(drop)
}

fn post(env: &mut Env, delivery: Delivery) -> Result<()> {
    let handler = guests()
        .get(&delivery.guest)
        .map(|guest| guest.handler.clone());

    let Some(handler) = handler else {
        return Ok(());
    };

    java::post_delayed(
        env,
        handler.as_obj(),
        0,
        "hand Phoenix its traffic",
        move |env| redeliver(env, &delivery),
    )
}

fn deliver(delivery: Delivery) -> bool {
    {
        let mut guests = guests();

        let Some(guest) = guests.get_mut(&delivery.guest) else {
            return false;
        };

        if guest.handle.is_none() {
            guest.waiting.push(delivery);
            return true;
        }
    }

    let Some(vm) = MACHINE.get() else {
        return false;
    };

    java::attached(vm, |env| {
        let posted = post(env, delivery);
        let is_posted = posted.is_ok();
        java::log_failure(env, "queue Phoenix's traffic", posted);
        is_posted
    })
    .unwrap_or(false)
}

fn call(guest: u64, frame: &[u8]) -> bool {
    let host = guests().get(&guest).and_then(|guest| guest.host.clone());

    let (Some(host), Some(vm)) = (host, MACHINE.get()) else {
        return false;
    };

    java::attached(vm, |env| {
        guest_host::send_as(env, host.as_obj(), frame).is_some()
    })
    .unwrap_or(false)
}

fn forget(handle: jlong) {
    let gone: Vec<u64> = guests()
        .iter()
        .filter(|(_, guest)| guest.handle == Some(handle))
        .map(|(id, _)| *id)
        .collect();

    for guest in gone {
        let ended = guests().remove(&guest);
        drop(ended);

        if KNOWN.get().is_some_and(|known| known.guest == guest) {
            KNOWN.set(None);
        }

        bridge_traffic::guest_gone(guest);
    }
}

/// Follows Phoenix from its first event to its end, so astral can hand it events itself.
pub(super) fn install(env: &mut Env, runtime: &JClass, dispatch: &JObject) -> Result<()> {
    let _ = MACHINE.set(env.get_java_vm()?);
    let _ = DISPATCH.set(java::keep(env, dispatch)?);
    let long = reflection::primitive(env, "java/lang/Long")?;
    let destroy = java::declared_method(env, runtime, "nativeDestroy", &[&long])?;
    java::hook(env, &destroy, |env, chain| {
        forget(long_argument(env, chain, 0)?);
        java::proceed(env, chain)
    })?;
    bridge_traffic::set_carrier(Carrier {
        call,
        event: deliver,
    });

    Ok(())
}
