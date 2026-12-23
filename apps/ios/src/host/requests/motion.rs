use std::cell::RefCell;
use std::ptr::NonNull;

use astral_core::app;
use astral_core::app::host::Reply;
use astral_core::lua::host::motion::Sample;
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};

use super::main_thread::main_async;

const MS_PER_SECOND: f64 = 1000.0;
const ONE_AT_A_TIME: isize = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Axes {
    x: f64,
    y: f64,
    z: f64,
}

unsafe impl Encode for Axes {
    const ENCODING: Encoding =
        Encoding::Struct("?", &[f64::ENCODING, f64::ENCODING, f64::ENCODING]);
}

impl From<Axes> for [f64; 3] {
    fn from(axes: Axes) -> Self {
        [axes.x, axes.y, axes.z]
    }
}

struct Sensors {
    manager: Retained<AnyObject>,
    queue: Retained<AnyObject>,
}

thread_local! {
    static SENSORS: RefCell<Option<Sensors>> = const { RefCell::new(None) };
}

fn manager_class() -> Option<&'static AnyClass> {
    if let Some(class) = AnyClass::get(c"CMMotionManager") {
        return Some(class);
    }

    unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/CoreMotion.framework/CoreMotion".as_ptr(),
            libc::RTLD_LAZY,
        )
    };

    AnyClass::get(c"CMMotionManager")
}

fn new_sensors() -> Option<Sensors> {
    let manager: Retained<AnyObject> = unsafe { msg_send![manager_class()?, new] };
    let queue: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), new] };
    let _: () = unsafe { msg_send![&*queue, setMaxConcurrentOperationCount: ONE_AT_A_TIME] };

    Some(Sensors { manager, queue })
}

fn read(motion: &AnyObject) -> Sample {
    let gravity: Axes = unsafe { msg_send![motion, gravity] };
    let acceleration: Axes = unsafe { msg_send![motion, userAcceleration] };
    let rotation: Axes = unsafe { msg_send![motion, rotationRate] };
    let seconds: f64 = unsafe { msg_send![motion, timestamp] };

    Sample {
        at_ms: seconds * MS_PER_SECOND,
        gravity: gravity.into(),
        acceleration: acceleration.into(),
        rotation: rotation.into(),
    }
}

fn set_rate(sensors: &Sensors, rate: i64) {
    let Sensors { manager, queue } = sensors;

    if rate <= 0 {
        let _: () = unsafe { msg_send![&**manager, stopDeviceMotionUpdates] };
        return;
    }

    let interval = 1.0 / rate as f64;
    let _: () = unsafe { msg_send![&**manager, setDeviceMotionUpdateInterval: interval] };
    let running: Bool = unsafe { msg_send![&**manager, isDeviceMotionActive] };

    if running.as_bool() {
        return;
    }

    let handler = RcBlock::new(|motion: *mut AnyObject, _failure: *mut AnyObject| {
        if let Some(motion) = NonNull::new(motion) {
            app::motion_sample(read(unsafe { motion.as_ref() }));
        }
    });
    let _: () = unsafe {
        msg_send![&**manager, startDeviceMotionUpdatesToQueue: &**queue, withHandler: &*handler]
    };
}

pub(super) fn set_motion(rate: i64) -> Reply {
    main_async(move || {
        SENSORS.with_borrow_mut(|slot| {
            if slot.is_none() && rate > 0 {
                *slot = new_sensors();
            }

            if let Some(sensors) = slot {
                set_rate(sensors, rate);
            }
        });
    });

    Reply::Flag(true)
}
