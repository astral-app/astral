use std::cell::RefCell;
use std::time::Duration;

use astral_core::app::host::Reply;
use astral_core::lua::host::haptics::{HapticEvent, core_haptics_pattern};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSData;

use super::main_thread::{main_after, main_async};

const IMMEDIATELY: f64 = 0.0;
const SOFT_STYLE: isize = 3;
const MEDIUM_STYLE: isize = 1;
const RIGID_STYLE: isize = 4;
const SOFT_BELOW: f64 = 0.33;
const RIGID_ABOVE: f64 = 0.66;

thread_local! {
    static ENGINE: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

fn core_haptics_class(name: &core::ffi::CStr) -> Option<&'static AnyClass> {
    if let Some(class) = AnyClass::get(name) {
        return Some(class);
    }

    unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/CoreHaptics.framework/CoreHaptics".as_ptr(),
            libc::RTLD_LAZY,
        )
    };

    AnyClass::get(name)
}

fn hardware_plays_haptics(engine_class: &AnyClass) -> bool {
    let capabilities: Option<Retained<AnyObject>> =
        unsafe { msg_send![engine_class, capabilitiesForHardware] };

    capabilities.is_some_and(|capabilities| {
        let supported: Bool = unsafe { msg_send![&*capabilities, supportsHaptics] };
        supported.as_bool()
    })
}

fn new_engine(engine_class: &AnyClass) -> Option<Retained<AnyObject>> {
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let engine: Option<Retained<AnyObject>> =
        unsafe { msg_send![msg_send![engine_class, alloc], initAndReturnError: failure] };
    let engine = engine?;
    let _: () = unsafe { msg_send![&*engine, setIsAutoShutdownEnabled: Bool::YES] };

    Some(engine)
}

fn started_engine(engine_class: &AnyClass) -> Option<Retained<AnyObject>> {
    let engine = ENGINE.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = new_engine(engine_class);
        }

        slot.clone()
    })?;
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let started: Bool = unsafe { msg_send![&*engine, startAndReturnError: failure] };

    started.as_bool().then_some(engine)
}

fn pattern_object(events: &[HapticEvent]) -> Option<Retained<AnyObject>> {
    let pattern_class = core_haptics_class(c"CHHapticPattern")?;
    let json = core_haptics_pattern(events).to_string();
    let data = NSData::with_bytes(json.as_bytes());
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let dictionary: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(NSJSONSerialization), JSONObjectWithData: &*data, options: 0usize, error: failure]
    };
    let dictionary = dictionary?;

    unsafe {
        msg_send![msg_send![pattern_class, alloc], initWithDictionary: &*dictionary, error: failure]
    }
}

fn play_core_haptics(events: &[HapticEvent]) -> bool {
    let Some(engine_class) = core_haptics_class(c"CHHapticEngine") else {
        return false;
    };

    if !hardware_plays_haptics(engine_class) {
        return false;
    }

    let (Some(engine), Some(pattern)) = (started_engine(engine_class), pattern_object(events))
    else {
        return false;
    };
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let player: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*engine, createPlayerWithPattern: &*pattern, error: failure] };

    player.is_some_and(|player| {
        let started: Bool =
            unsafe { msg_send![&*player, startAtTime: IMMEDIATELY, error: failure] };
        started.as_bool()
    })
}

fn impact_style(sharpness: f64) -> isize {
    if sharpness < SOFT_BELOW {
        SOFT_STYLE
    } else if sharpness > RIGID_ABOVE {
        RIGID_STYLE
    } else {
        MEDIUM_STYLE
    }
}

fn impact(event: HapticEvent) {
    let generator: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(UIImpactFeedbackGenerator), alloc], initWithStyle: impact_style(event.sharpness)]
    };
    let _: () = unsafe { msg_send![&*generator, prepare] };
    let _: () = unsafe { msg_send![&*generator, impactOccurredWithIntensity: event.intensity] };
}

fn play_impacts(events: &[HapticEvent]) {
    for event in events.iter().copied() {
        main_after(Duration::from_secs_f64(event.time / 1000.0), move || {
            impact(event)
        });
    }
}

pub(super) fn haptic_pattern(events: &[HapticEvent]) -> Reply {
    let events = events.to_vec();

    main_async(move || {
        if !play_core_haptics(&events) {
            play_impacts(&events);
        }
    });

    Reply::Flag(true)
}
