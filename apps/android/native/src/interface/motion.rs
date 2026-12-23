use std::ffi::{c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};

use astral_core::app;
use astral_core::lua::host::motion::Sample;

const PACKAGE: &std::ffi::CStr = c"com.discord";
const ACCELEROMETER: c_int = 1;
const GYROSCOPE: c_int = 4;
const GRAVITY: c_int = 9;
const LINEAR_ACCELERATION: c_int = 10;
const LOOPER_IDENT: c_int = 1;
const POLL_MS: c_int = 250;
const MICROS_PER_SECOND: i64 = 1_000_000;
const NANOS_PER_MS: f64 = 1_000_000.0;
const EVENT_VALUES: usize = 16;

#[repr(C)]
struct SensorEvent {
    version: i32,
    sensor: i32,
    kind: i32,
    reserved: i32,
    timestamp: i64,
    values: [f32; EVENT_VALUES],
    flags: u32,
    reserved_after: [i32; 3],
}

#[link(name = "android")]
unsafe extern "C" {
    fn ALooper_prepare(options: c_int) -> *mut c_void;
    fn ALooper_pollOnce(
        timeout_ms: c_int,
        file: *mut c_int,
        events: *mut c_int,
        data: *mut *mut c_void,
    ) -> c_int;
    fn ASensorManager_getInstanceForPackage(package: *const c_char) -> *mut c_void;
    fn ASensorManager_getDefaultSensor(manager: *mut c_void, kind: c_int) -> *const c_void;
    fn ASensorManager_createEventQueue(
        manager: *mut c_void,
        looper: *mut c_void,
        ident: c_int,
        callback: *const c_void,
        data: *mut c_void,
    ) -> *mut c_void;
    fn ASensorManager_destroyEventQueue(manager: *mut c_void, queue: *mut c_void) -> c_int;
    fn ASensorEventQueue_registerSensor(
        queue: *mut c_void,
        sensor: *const c_void,
        period_us: i32,
        batch_us: i64,
    ) -> c_int;
    fn ASensorEventQueue_getEvents(
        queue: *mut c_void,
        events: *mut SensorEvent,
        count: usize,
    ) -> isize;
}

static SESSION: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct Latest {
    linear_acceleration: [f64; 3],
    rotation: [f64; 3],
}

fn axes(event: &SensorEvent) -> [f64; 3] {
    [event.values[0], event.values[1], event.values[2]].map(f64::from)
}

impl Latest {
    fn take(&mut self, event: &SensorEvent) {
        match event.kind {
            GYROSCOPE => self.rotation = axes(event),
            LINEAR_ACCELERATION => self.linear_acceleration = axes(event),
            GRAVITY | ACCELEROMETER => app::motion_sample(Sample::from_android(
                event.timestamp as f64 / NANOS_PER_MS,
                axes(event),
                self.linear_acceleration,
                self.rotation,
            )),
            _ => {}
        }
    }
}

fn listen(session: u64, rate: i64) {
    let period_us = i32::try_from(MICROS_PER_SECOND / rate).unwrap_or(i32::MAX);

    unsafe {
        let looper = ALooper_prepare(0);
        let manager = ASensorManager_getInstanceForPackage(PACKAGE.as_ptr());

        if looper.is_null() || manager.is_null() {
            return;
        }

        let queue =
            ASensorManager_createEventQueue(manager, looper, LOOPER_IDENT, null(), null_mut());

        if queue.is_null() {
            return;
        }

        let register = |kind| {
            let sensor = ASensorManager_getDefaultSensor(manager, kind);

            !sensor.is_null() && ASensorEventQueue_registerSensor(queue, sensor, period_us, 0) == 0
        };

        register(GYROSCOPE);
        register(LINEAR_ACCELERATION);

        if register(GRAVITY) || register(ACCELEROMETER) {
            let mut latest = Latest::default();

            while SESSION.load(Ordering::Acquire) == session {
                ALooper_pollOnce(POLL_MS, null_mut(), null_mut(), null_mut());
                let mut event = std::mem::zeroed::<SensorEvent>();

                while ASensorEventQueue_getEvents(queue, &raw mut event, 1) > 0 {
                    latest.take(&event);
                }
            }
        }

        ASensorManager_destroyEventQueue(manager, queue);
    }
}

pub fn set_motion(rate: i64) -> bool {
    let session = SESSION.fetch_add(1, Ordering::AcqRel) + 1;

    if rate <= 0 {
        return true;
    }

    std::thread::Builder::new()
        .name("astral-motion".to_owned())
        .spawn(move || listen(session, rate))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::SensorEvent;

    const NDK_EVENT_BYTES: usize = 104;

    #[test]
    fn events_have_the_ndks_size() {
        assert_eq!(size_of::<SensorEvent>(), NDK_EVENT_BYTES);
    }
}
