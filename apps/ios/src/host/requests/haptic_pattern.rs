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

use crate::runtime::shared::Shared;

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
pub(super) fn allow_during_call(events: &[HapticEvent], starts_in_ms: f64) {
    let session = audio_session();

    if !records_microphone(&session) {
        return;
    }

    let is_on: bool = unsafe { msg_send![&*session, allowHapticsAndSystemSoundsDuringRecording] };
    let length = starts_in_ms + length_ms(events);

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

/// A pattern that is ready to start, and the engine whose clock it follows.
pub(super) struct Loaded {
    engine: Shared<AnyObject>,
    player: Shared<AnyObject>,
}

impl Loaded {
    fn start_at(&self, time: f64) -> bool {
        let failure: *mut *mut AnyObject = core::ptr::null_mut();

        let started: Bool =
            unsafe { msg_send![self.player.get(), startAtTime: time, error: failure] };

        started.as_bool()
    }

    pub(super) fn start_after(&self, seconds: f64) -> bool {
        let now: f64 = unsafe { msg_send![self.engine.get(), currentTime] };

        self.start_at(now + seconds)
    }

    pub(super) fn cancel(&self) {
        let failure: *mut *mut AnyObject = core::ptr::null_mut();
        let _: Bool = unsafe { msg_send![self.player.get(), cancelAndReturnError: failure] };
    }
}

/// Gets a pattern ready, unless there is none or this phone has no motor for it.
pub(super) fn load(events: &[HapticEvent]) -> Option<Loaded> {
    if events.is_empty() || !has_motor() {
        return None;
    }

    let engine = started_engine(core_haptics_class(c"CHHapticEngine")?)?;
    let pattern = pattern_object(events)?;
    let failure: *mut *mut AnyObject = core::ptr::null_mut();

    let player: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*engine, createPlayerWithPattern: &*pattern, error: failure] };

    Some(Loaded {
        engine: Shared(engine),
        player: Shared(player?),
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

pub(super) fn play_impacts(
    events: &[HapticEvent],
    seconds: f64,
    goes_on: impl Fn() -> bool + Clone + 'static,
) {
    for event in events.iter().copied() {
        let goes_on = goes_on.clone();

        main_after(
            Duration::from_secs_f64(seconds + event.time / 1000.0),
            move || {
                if goes_on() {
                    impact(event);
                }
            },
        );
    }
}

pub(super) fn haptic_pattern(events: &[HapticEvent]) -> Reply {
    let events = events.to_vec();
    let has_motor = has_motor();

    main_async(move || {
        allow_during_call(&events, 0.0);
        let played = load(&events).is_some_and(|loaded| loaded.start_at(IMMEDIATELY));
        REFUSED.store(!played, Ordering::Relaxed);

        if !played {
            play_impacts(&events, 0.0, || true);
        }
    });

    Reply::Flag(has_motor && !REFUSED.load(Ordering::Relaxed))
}
