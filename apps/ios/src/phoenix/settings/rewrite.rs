use core::time::Duration;
use std::sync::OnceLock;
use std::sync::atomic::Ordering;
use std::time::Instant;

use astral_core::app;
use astral_core::wire::out::AstralWireBuffer;
use astral_core::wire::{mentions, rewrite, tween};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::autoreleasepool;
use serde_json::json;

use super::capture::{capture, capture_rewrite};
use super::delivery::{flush, live, send_bytes};
use super::route::set_route;
use super::timings::{record_first_frame, record_timing};

use super::{
    COMMIT, LATER, LOCK, MAX_REWRITE_FAILURES, PLUGIN_WAIT, PLUGIN_WAIT_OVER, PLUGINS_READY, QUEUE,
    RETRY_SCHEDULED, REWRITE_DISABLED, SOON, TWEEN_FRAME, TWEEN_SCHEDULED, hooks_path, log,
    phoenix_uuid,
};

const WIRE_BLAME: &str = "astral wire";

fn disabled_key() -> String {
    format!("rewriteDisabled.{}.{COMMIT}", phoenix_uuid())
}

pub(super) fn rewrite_disabled_for_build() -> bool {
    app::hook_cache::flag(&hooks_path(), &disabled_key())
}

fn disable_rewriting() {
    if REWRITE_DISABLED.swap(true, Ordering::SeqCst) {
        return;
    }

    app::hook_cache::set_flag(&hooks_path(), &disabled_key());
    record_timing(
        "rewriteFailures",
        json!(rewrite::astral_wire_rewrite_failures()),
    );
    set_route("rewrite-disabled");
    log(
        "phoenix: rewritten batches failed to parse; rewriting is off for this Phoenix build until astral updates",
    );
}

pub(super) fn queue() -> Option<&'static DispatchQueue> {
    QUEUE.get().map(|queue| &**queue)
}

pub(super) fn later(delay: Duration) -> DispatchTime {
    DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW)
}

fn monotonic_ms() -> f64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();

    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

pub(super) fn take_buffer(buffer: &mut AstralWireBuffer) -> Vec<u8> {
    let bytes = if buffer.bytes.is_null() || buffer.length == 0 {
        Vec::new()
    } else {
        unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec()
    };

    unsafe { rewrite::astral_wire_buffer_free(buffer) };

    bytes
}

pub(super) fn empty_buffer() -> AstralWireBuffer {
    AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    }
}

pub(super) fn schedule_tween() {
    let Some(queue) = queue() else {
        return;
    };

    if tween::astral_wire_tweens_active() == 0 || TWEEN_SCHEDULED.swap(true, Ordering::SeqCst) {
        return;
    }

    let _ = queue.after(later(TWEEN_FRAME), || {
        LOCK.held(|| {
            let mut buffer = empty_buffer();
            let live = live();

            if unsafe { tween::astral_wire_tween_frame(&mut buffer, monotonic_ms()) } != 0 {
                let frame = take_buffer(&mut buffer);

                if live {
                    send_bytes(&frame);
                }
            }
        });
        TWEEN_SCHEDULED.store(false, Ordering::SeqCst);
        schedule_tween();
    });
}

pub fn wake_tweens() {
    schedule_tween();
}

pub(super) fn schedule_retry() {
    schedule_tween();

    let Some(queue) = queue() else {
        return;
    };

    let soon = app::decorations_pending();
    let pending = mentions::astral_wire_pending_mentions() != 0;

    if (!soon && !pending) || RETRY_SCHEDULED.swap(true, Ordering::SeqCst) {
        return;
    }

    let _ = queue.after(later(if soon { SOON } else { LATER }), || {
        RETRY_SCHEDULED.store(false, Ordering::SeqCst);
        flush();
    });
}

fn is_main_thread() -> bool {
    unsafe { libc::pthread_main_np() != 0 }
}

pub(super) fn wait_for_plugins() {
    if PLUGIN_WAIT_OVER.load(Ordering::SeqCst) || is_main_thread() {
        return;
    }

    let (ready, signal) = &PLUGINS_READY;

    if let Ok(guard) = ready.lock() {
        let _ = signal.wait_timeout_while(guard, PLUGIN_WAIT, |ready| !*ready);
    }

    PLUGIN_WAIT_OVER.store(true, Ordering::SeqCst);
}

pub fn plugins_ready() {
    let (ready, signal) = &PLUGINS_READY;

    if let Ok(mut ready) = ready.lock() {
        *ready = true;
    }

    signal.notify_all();
}

pub(super) fn is_batch(frame: &[u8]) -> bool {
    frame.len() >= 4 && frame[..4] == [0, 0, 0, 0]
}

pub(super) fn rewrite_batch<T>(frame: &[u8], forward: impl FnOnce(&[u8]) -> T) -> T {
    let handled = LOCK.held(|| {
        let batch = &frame[4..];
        record_first_frame(batch);
        autoreleasepool(|_| {
            let captured = capture(batch);
            let unsupported_before = rewrite::astral_wire_unsupported_version();
            let op_before = rewrite::astral_wire_unsupported_op();
            let mut rewritten = empty_buffer();
            let started = Instant::now();
            let changed = unsafe {
                rewrite::astral_settings_rewrite(batch.as_ptr(), batch.len(), &mut rewritten)
            } != 0;
            astral_core::diagnostics::frame_blame::record_run(
                WIRE_BLAME,
                if is_main_thread() {
                    "view batch, main thread"
                } else {
                    "view batch"
                },
                started,
                Instant::now(),
            );

            let handled = if changed {
                let bytes = take_buffer(&mut rewritten);
                capture_rewrite(&bytes, captured);
                app::shown_screen::note(&bytes);
                let mut replacement = vec![0u8; 4];
                replacement.extend_from_slice(&bytes);
                forward(&replacement)
            } else {
                app::shown_screen::note(batch);
                forward(frame)
            };

            if rewrite::astral_wire_rewrite_failures() >= MAX_REWRITE_FAILURES {
                disable_rewriting();
            }

            let unsupported = rewrite::astral_wire_unsupported_version();

            if unsupported != 0 && unsupported_before == 0 {
                set_route(&format!("unsupported-wire-v{unsupported}"));
            }

            let op = rewrite::astral_wire_unsupported_op();

            if op != op_before {
                set_route(&format!("unsupported-wire-op{op}"));
                log(&format!(
                    "phoenix: view batches are read only up to op {op}, which is unknown until astral updates"
                ));
            }

            handled
        })
    });
    schedule_retry();

    handled
}
