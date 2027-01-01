use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use astral_core::support::executor;
use serde_json::Value;

const MICROS_PER_SECOND: u64 = 1_000_000;
const OTHER_THREADS: Duration = Duration::from_millis(3);
const MOST_WAITS: usize = 40;

#[repr(C)]
struct Moment {
    seconds: i64,
    nanos: i64,
}

#[repr(C)]
struct Day {
    seconds: i64,
    micros: i32,
}

unsafe extern "C" {
    fn gettimeofday(day: *mut Day, zone: *mut core::ffi::c_void) -> i32;
}

static SKIPPED_MICROS: AtomicU64 = AtomicU64::new(0);

/// Seconds that really passed, whatever was skipped.
pub fn real_seconds() -> f64 {
    let mut day = Day {
        seconds: 0,
        micros: 0,
    };

    unsafe { gettimeofday(&raw mut day, core::ptr::null_mut()) };

    day.seconds as f64 + f64::from(day.micros) / MICROS_PER_SECOND as f64
}

/// Takes the place of the system's clock in this test program, so a test can live through a day at once.
#[unsafe(no_mangle)]
unsafe extern "C" fn clock_gettime(_clock: u32, moment: *mut Moment) -> i32 {
    let mut day = Day {
        seconds: 0,
        micros: 0,
    };

    unsafe { gettimeofday(&raw mut day, core::ptr::null_mut()) };
    let micros = day.seconds as u64 * MICROS_PER_SECOND
        + day.micros as u64
        + SKIPPED_MICROS.load(Ordering::Relaxed);

    unsafe {
        *moment = Moment {
            seconds: (micros / MICROS_PER_SECOND) as i64,
            nanos: (micros % MICROS_PER_SECOND * 1000) as i64,
        };
    }

    0
}

/// Answers the phone like a page that can move its clocks.
pub fn answer(asked: &Value) -> Value {
    if asked["kind"] != "skip" {
        return Value::Null;
    }

    let micros = asked["ms"].as_f64().unwrap_or_default() * 1000.0;
    SKIPPED_MICROS.fetch_add(micros as u64, Ordering::Relaxed);

    for _ in 0..MOST_WAITS {
        std::thread::sleep(OTHER_THREADS);

        if !executor::is_working() {
            break;
        }
    }

    Value::Bool(true)
}
