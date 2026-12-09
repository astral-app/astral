use core::time::Duration;
use std::sync::atomic::Ordering;

use serde_json::{Map, Value, json};

use super::route::notify_route_changed;
use super::{FIRST_FRAME_RECORDED, TIMINGS};

pub(super) fn record_timing(name: &str, value: Value) {
    if let Ok(mut timings) = TIMINGS.lock() {
        timings
            .get_or_insert_with(Map::new)
            .insert(name.to_owned(), value);
    }
}

pub fn timings() -> Value {
    TIMINGS
        .lock()
        .ok()
        .and_then(|timings| timings.clone())
        .map_or_else(|| json!({}), Value::Object)
}

fn process_start() -> Option<Duration> {
    let mut info = [0u8; 1024];
    let mut size = info.len();
    let mut name = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID,
        unsafe { libc::getpid() },
    ];
    let failed = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            4,
            info.as_mut_ptr().cast(),
            &mut size,
            core::ptr::null_mut(),
            0,
        )
    } != 0;

    if failed {
        return None;
    }

    let start: libc::timeval = unsafe { core::ptr::read_unaligned(info.as_ptr().cast()) };
    let seconds = u64::try_from(start.tv_sec).ok()?;
    let micros = u32::try_from(start.tv_usec).ok()?;

    Some(Duration::new(seconds, micros * 1000))
}

fn milliseconds_since_launch() -> f64 {
    let Some(start) = process_start() else {
        return -1.0;
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();

    (now.as_secs_f64() - start.as_secs_f64()) * 1000.0
}

pub(super) fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

pub(super) fn record_moment_now(name: &str) {
    record_timing(name, json!(rounded(milliseconds_since_launch())));
}

pub(super) fn record_first_frame(batch: &[u8]) {
    if FIRST_FRAME_RECORDED.swap(true, Ordering::Relaxed) {
        return;
    }

    let identifier = batch.get(2..6).map_or(0, |bytes| {
        i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    });
    record_moment_now("firstFrameMs");
    record_timing(
        "firstFrameCreatesRoot",
        json!(batch.len() >= 6 && batch[1] == 1 && identifier == 1),
    );
    notify_route_changed();
}

pub fn record_moment(name: &str) {
    record_moment_now(name);
}
