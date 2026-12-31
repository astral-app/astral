use core::cell::RefCell;
use core::time::Duration;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use astral_core::app;
use astral_core::app::host::Reply;
use astral_core::lua::host::haptics::length_ms;
use astral_core::lua::host::score::{self, MOST_SCORES, OutputDelay, Part, Score, Step};
use astral_core::support::playing::{Players, Stop};
use astral_core::wire::loops::FRAME_MS;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AllocAnyThread, DefinedClass, class, define_class, msg_send, sel};
use objc2_foundation::NSString;

use crate::runtime::shared::Shared;

use super::audio::{audio_session, end, open_player, silent_player};
use super::haptic_pattern::{self, Loaded};
use super::main_thread::{main_after, main_async};

const MS_PER_SECOND: f64 = 1000.0;

/// How long scheduling everything may take before the first cue is due.
const READY_MS: f64 = 30.0;

/// A change waits for the next frame, and Phoenix shows it in the one after.
const PICTURE_FRAMES: f64 = 2.0;

const END_MARGIN_MS: f64 = 300.0;

unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
}

struct Running {
    id: u64,
    sounds: Vec<Shared<AnyObject>>,
    vibration: Option<Loaded>,
}

impl Running {
    /// Drops what is still to come, and gives back the sounds to end.
    fn cancel(self) -> Vec<Shared<AnyObject>> {
        score::ended(self.id);

        if let Some(vibration) = &self.vibration {
            vibration.cancel();
        }

        self.sounds
    }
}

static RUNNING: Mutex<Players<Running>> = Mutex::new(Players::at_most(MOST_SCORES));

fn running() -> MutexGuard<'static, Players<Running>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

type Work = RefCell<Option<Box<dyn FnOnce()>>>;

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralNextFrame"]
    #[ivars = Work]
    struct NextFrame;

    impl NextFrame {
        #[unsafe(method(tick:))]
        fn tick(&self, link: &AnyObject) {
            let work = self.ivars().take();
            let _: () = unsafe { msg_send![link, invalidate] };

            if let Some(work) = work {
                work();
            }
        }
    }
);

fn at_next_frame(work: impl FnOnce() + 'static) {
    let target = NextFrame::alloc().set_ivars(RefCell::new(Some(Box::new(work))));
    let target: Retained<NextFrame> = unsafe { msg_send![super(target), init] };

    let link: Retained<AnyObject> = unsafe {
        msg_send![class!(CADisplayLink), displayLinkWithTarget: &*target, selector: sel!(tick:)]
    };

    let run_loop: Retained<AnyObject> = unsafe { msg_send![class!(NSRunLoop), mainRunLoop] };

    let _: () =
        unsafe { msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes] };
}

fn output_delay() -> OutputDelay {
    let latency: f64 = unsafe { msg_send![&*audio_session(), outputLatency] };

    OutputDelay {
        sound_ms: latency * MS_PER_SECOND,
        vibration_ms: 0.0,
        picture_ms: PICTURE_FRAMES * FRAME_MS,
    }
}

fn play_after(player: &AnyObject, seconds: f64) {
    unsafe {
        let now: f64 = msg_send![player, deviceCurrentTime];
        let _: bool = msg_send![player, playAtTime: now + seconds];
    }
}

/// Keeps the audio clock running for as long as a score plays, so that no cue waits for the hardware.
fn started_clock() -> Option<Retained<AnyObject>> {
    let silence = silent_player()?;
    let _: bool = unsafe { msg_send![&*silence, play] };

    Some(silence)
}

fn length_of(player: &AnyObject) -> f64 {
    let seconds: f64 = unsafe { msg_send![player, duration] };

    seconds * MS_PER_SECOND
}

fn start(score: &Score) {
    let id = score.id;
    let players: Vec<Option<Retained<AnyObject>>> = score
        .sounds
        .iter()
        .map(|sound| {
            let player = open_player(&sound.path, sound.volume as f32)?;
            let _: bool = unsafe { msg_send![&*player, prepareToPlay] };

            Some(player)
        })
        .collect();
    let silence = players
        .iter()
        .any(Option::is_some)
        .then(started_clock)
        .flatten();
    let vibration = haptic_pattern::load(&score.vibration);
    let plan = score.plan(&output_delay(), READY_MS);
    let clock = Instant::now();
    let left = |step: &Step| (step.at_ms / MS_PER_SECOND - clock.elapsed().as_secs_f64()).max(0.0);
    let mut is_felt = false;
    let mut ends_ms: f64 = 0.0;

    for step in &plan {
        let length = match step.part {
            Part::Sound(position) => players[position].as_ref().map_or(0.0, |player| {
                play_after(player, left(step));
                length_of(player)
            }),
            Part::Vibration => {
                haptic_pattern::allow_during_call(&score.vibration, step.at_ms);
                is_felt = vibration
                    .as_ref()
                    .is_some_and(|loaded| loaded.start_after(left(step)));

                if !is_felt {
                    haptic_pattern::play_impacts(&score.vibration, left(step), move || {
                        running().holds(id)
                    });
                }

                length_ms(&score.vibration)
            }
            Part::Picture(position) => {
                main_after(Duration::from_secs_f64(left(step)), move || {
                    at_next_frame(move || app::show_score_picture(id, position));
                });

                PICTURE_FRAMES * FRAME_MS
            }
        };

        ends_ms = ends_ms.max(step.at_ms + length);
    }

    let begun = Running {
        id,
        sounds: players
            .into_iter()
            .chain([silence])
            .flatten()
            .map(Shared)
            .collect(),
        vibration: vibration.filter(|_| is_felt),
    };

    let oldest = running().add(score.sound(), begun);
    end(oldest.into_iter().flat_map(Running::cancel));

    main_after(
        Duration::from_secs_f64((ends_ms + END_MARGIN_MS) / MS_PER_SECOND),
        move || {
            let over = running().finished(id);
            end(over.into_iter().flat_map(Running::cancel));
        },
    );
}

pub(super) fn play(score: &Score) -> Reply {
    let score = score.clone();
    main_async(move || start(&score));

    Reply::Flag(true)
}

/// Ends scores, and gives back their sounds so that they end like the others.
pub(super) fn stop(stop: &Stop) -> Vec<Shared<AnyObject>> {
    let stopped = running().stop(stop);

    stopped.into_iter().flat_map(Running::cancel).collect()
}
