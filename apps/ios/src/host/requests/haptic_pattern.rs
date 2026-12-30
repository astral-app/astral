use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use astral_core::app::host::Reply;

use astral_core::lua::host::haptics::{
    BorrowedSetting, HapticEvent, core_haptics_pattern, length_ms,
};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSData, NSString};

use super::audio::audio_session;
use super::main_thread::{main_after, main_async};
use super::{AVAudioSessionCategoryPlayAndRecord, AVAudioSessionCategoryRecord, log_line};

const IMMEDIATELY: f64 = 0.0;
const CALL_MARGIN: Duration = Duration::from_millis(100);
const SOFT_STYLE: isize = 3;
const MEDIUM_STYLE: isize = 1;
const RIGID_STYLE: isize = 4;
const SOFT_BELOW: f64 = 0.33;
const RIGID_ABOVE: f64 = 0.66;

static HAS_MOTOR: OnceLock<bool> = OnceLock::new();
static REFUSED: AtomicBool = AtomicBool::new(false);
static CLOCK: OnceLock<Instant> = OnceLock::new();

thread_local! {
    static ENGINE: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    static CALL_HAPTICS: RefCell<BorrowedSetting> = const { RefCell::new(BorrowedSetting::new()) };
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

fn has_motor() -> bool {
    *HAS_MOTOR
        .get_or_init(|| core_haptics_class(c"CHHapticEngine").is_some_and(hardware_plays_haptics))
}

fn now_ms() -> f64 {
    CLOCK.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

fn records_microphone(session: &AnyObject) -> bool {
    let category: Option<Retained<NSString>> = unsafe { msg_send![session, category] };

    category.is_some_and(|category| {
        let recording = unsafe {
            [
                AVAudioSessionCategoryPlayAndRecord,
                AVAudioSessionCategoryRecord,
            ]
        };

        recording.iter().any(|name| category.isEqualToString(name))
    })
}

fn set_call_haptics(session: &AnyObject, on: bool) {
    let failure: *mut *mut AnyObject = core::ptr::null_mut();

    let changed: bool = unsafe {
        msg_send![session, setAllowHapticsAndSystemSoundsDuringRecording: on, error: failure]
    };

    let outcome = if changed { "Turned" } else { "Failed to turn" };
    let state = if on { "on" } else { "off" };
    log_line(&format!("{outcome} haptics during recording {state}"));
}

/// iOS keeps haptics silent while the app records, as in a call, unless its audio session allows them.
fn allow_during_call(events: &[HapticEvent]) {
    let session = audio_session();

    if !records_microphone(&session) {
        return;
    }

    let is_on: bool = unsafe { msg_send![&*session, allowHapticsAndSystemSoundsDuringRecording] };
    let length = length_ms(events);

    if CALL_HAPTICS.with_borrow_mut(|setting| setting.borrow(now_ms(), length, is_on)) {
        set_call_haptics(&session, true);
    }

    main_after(
        Duration::from_secs_f64(length / 1000.0) + CALL_MARGIN,
        || {
            if CALL_HAPTICS.with_borrow_mut(|setting| setting.give_back(now_ms())) {
                set_call_haptics(&audio_session(), false);
            }
        },
    );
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
    let has_motor = has_motor();

    main_async(move || {
        allow_during_call(&events);
        let played = has_motor && play_core_haptics(&events);
        REFUSED.store(!played, Ordering::Relaxed);

        if !played {
            play_impacts(&events);
        }
    });

    Reply::Flag(has_motor && !REFUSED.load(Ordering::Relaxed))
}
