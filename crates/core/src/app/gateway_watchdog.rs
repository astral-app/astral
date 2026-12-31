use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use super::host::{self, Request};
use crate::network::gateway_watchdog::{Stage, Stall, Watchdog};
use crate::support::bridge::epoch_ms;
use crate::support::executor;

const CHECK_EVERY: Duration = Duration::from_secs(5);
const FOREGROUND_GRACE: Duration = Duration::from_secs(5);
const RESTART_COOLDOWN_MS: u64 = 60_000;
const GATEWAY_READY_MARK: &str = "gateway ready";

static WATCHDOG: Mutex<Watchdog> = Mutex::new(Watchdog::new());
static HIDDEN: AtomicBool = AtomicBool::new(false);
static TICKING: AtomicBool = AtomicBool::new(false);
static LAST_RESTART: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    u64::try_from(epoch_ms()).unwrap_or_default()
}

fn with_watchdog<T>(work: impl FnOnce(&mut Watchdog) -> T) -> T {
    work(
        &mut WATCHDOG
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn reason(stall: Stall) -> &'static str {
    match stall {
        Stall::NeverIdentified => "the socket opened before Discord identified on it",
        Stall::NoReady => "Discord identified but the gateway never answered READY",
        Stall::Silent => "the gateway went silent for longer than its heartbeats allow",
    }
}

fn restart_if_stalled() {
    if HIDDEN.load(Ordering::Acquire) {
        return;
    }

    let now = now();
    let Some(stall) = with_watchdog(|watchdog| watchdog.poll(now)) else {
        return;
    };

    if now.saturating_sub(LAST_RESTART.load(Ordering::Acquire)) < RESTART_COOLDOWN_MS {
        return;
    }

    LAST_RESTART.store(now, Ordering::Release);
    with_watchdog(Watchdog::restarted);
    super::developer_log(&format!(
        "gateway watchdog: restarting the gateway because {}",
        reason(stall)
    ));
    host::request(Request::RestartGatewaySession);
}

fn tick() {
    if HIDDEN.load(Ordering::Acquire) {
        TICKING.store(false, Ordering::Release);
        return;
    }

    restart_if_stalled();
    executor::after(CHECK_EVERY, tick);
}

fn keep_ticking() {
    if !TICKING.swap(true, Ordering::AcqRel) {
        executor::after(CHECK_EVERY, tick);
    }
}

pub fn inbound(message: &str) {
    let went_live = with_watchdog(|watchdog| {
        let before = watchdog.stage;
        watchdog.inbound(message.as_bytes(), now());
        matches!(before, Stage::Hello | Stage::Identifying) && watchdog.stage == Stage::Live
    });

    if went_live {
        crate::support::trace::mark(GATEWAY_READY_MARK);
    }

    keep_ticking();
}

pub fn outbound(message: &str) {
    with_watchdog(|watchdog| watchdog.outbound(message.as_bytes(), now()));
}

/// Stops judging a gateway whose messages are no longer read.
pub fn stop() {
    with_watchdog(Watchdog::restarted);
}

pub fn request_new_session() {
    with_watchdog(Watchdog::request_new_session);
}

pub fn take_invalid_session() -> bool {
    with_watchdog(Watchdog::take_invalid_session)
}

pub fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Release);

    if !hidden {
        keep_ticking();
    }
}

pub fn foreground() {
    let now = now();
    with_watchdog(|watchdog| watchdog.foregrounded(now));
    executor::after(FOREGROUND_GRACE, restart_if_stalled);
}
