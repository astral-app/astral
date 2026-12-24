use std::sync::atomic::Ordering;

use astral_core::app;
use astral_core::wire::rewrite;

use super::rewrite::{queue, schedule_retry, schedule_tween};
use super::route::notify_route_changed;
use super::wire_hooks::{frame_of, host_original, host_vtable_original};
use super::{HOST_CALLBACKS, HOST_CONTEXT, LOCK, REWRITE_DISABLED};

fn host_reachable() -> bool {
    (host_vtable_original().is_some() && !HOST_CALLBACKS.load(Ordering::Acquire).is_null())
        || (host_original().is_some() && !HOST_CONTEXT.load(Ordering::Acquire).is_null())
}

pub(super) fn live() -> bool {
    host_reachable()
        && rewrite::astral_wire_unsupported_version() == 0
        && !REWRITE_DISABLED.load(Ordering::SeqCst)
}

pub(super) fn send_bytes(bytes: &[u8]) {
    app::shown_screen::note(bytes);
    let mut frame = vec![0u8; 4];
    frame.extend_from_slice(bytes);
    let callbacks = HOST_CALLBACKS.load(Ordering::Acquire);

    match (host_vtable_original(), host_original()) {
        (Some(original), _) if !callbacks.is_null() => {
            unsafe { original(callbacks, frame.as_ptr(), frame.len()) };
        }
        (_, Some(original)) => {
            unsafe {
                original(
                    HOST_CONTEXT.load(Ordering::Acquire),
                    frame.as_ptr(),
                    frame.len(),
                    core::ptr::null_mut(),
                )
            };
        }
        _ => {}
    }
}

pub fn astral_phoenix_deliver(bytes: *const u8, length: usize) {
    let Some(queue) = queue() else {
        return;
    };

    if bytes.is_null() || length == 0 {
        return;
    }

    let batch = frame_of(bytes, length).to_vec();
    queue.exec_async(move || {
        LOCK.held(|| {
            if live() {
                send_bytes(&batch);
            }
        });
        schedule_tween();
        notify_route_changed();
    });
}

pub fn astral_phoenix_lock_wire() {
    LOCK.lock();
}

pub fn astral_phoenix_unlock_wire() {
    LOCK.unlock();
}

pub(super) fn flush() {
    let Some(queue) = queue() else {
        return;
    };

    queue.exec_async(|| {
        if live() {
            let updates = app::pending_updates();
            LOCK.held(|| {
                if !updates.is_empty() && live() {
                    send_bytes(&updates);
                }
            });
        }

        schedule_retry();
    });
}

pub fn astral_phoenix_send_updates() {
    flush();
}

pub fn astral_phoenix_refresh_decorations() {
    app::refresh_decorations();
    flush();
}
