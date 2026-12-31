use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::motion::{Motion, enabled};
use super::springs::{self, Spring};

pub const FRAME_MS: f64 = 1000.0 / 60.0;
const CALM_FRAME_MS: f64 = 1000.0 / 20.0;
const LEFT_ALONE_MS: f64 = 30_000.0;

/// How far a critically damped spring is by the end of its time: `1 - (1 + 6) * e^-6`, or 98 percent.
const SETTLE: f64 = 6.0;

static HIDDEN: AtomicBool = AtomicBool::new(false);
static REDUCED: AtomicBool = AtomicBool::new(false);
static SAVING: AtomicBool = AtomicBool::new(false);
static FRAMES_ONLY: AtomicBool = AtomicBool::new(false);
static TOUCHED: AtomicBool = AtomicBool::new(true);
static LEFT_ALONE: AtomicBool = AtomicBool::new(false);
static AWAKE_UNTIL: AtomicU64 = AtomicU64::new(0);

static PLANNED: Mutex<Planner> = Mutex::new(Planner {
    ticket: 0,
    due: None,
});

/// A loop that Discord's animation engine moves one half at a time, or astral frame by frame until it can.
#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    pub by_engine: bool,
    /// Whether this loop also rests while the phone saves power, and is drawn less often without the engine.
    pub calm: bool,
    next: Option<f64>,
    turns: u32,
    settled: bool,
}

impl Swing {
    pub fn calm() -> Swing {
        Swing {
            calm: true,
            ..Swing::default()
        }
    }

    /// Which way to swing when the next half is due: `true` away from where the loop started.
    pub fn turn(&mut self, now: f64, first: f64, half: f64) -> Option<bool> {
        self.settled = false;
        let due = *self.next.get_or_insert(first);

        if now < due {
            return None;
        }

        self.next = Some(now + half);
        self.turns = self.turns.wrapping_add(1);
        Some(self.turns % 2 == 1)
    }

    /// Whether the loop now stops for less motion, `false` when it already has.
    pub fn settle(&mut self) -> bool {
        self.next = None;
        self.turns = 0;
        !std::mem::replace(&mut self.settled, true)
    }

    /// Whether this loop has to stay where it is for now.
    pub fn rests(&self) -> bool {
        still() || (self.calm && saving())
    }

    /// Whether a calm loop stays at the end of its swing, as nobody has touched the phone for a while.
    pub fn pauses(&self, now: f64) -> bool {
        self.calm && self.by_engine && self.next.is_some_and(|next| now >= next) && left_alone(now)
    }

    pub fn settled(&self) -> bool {
        self.settled
    }

    /// Whether the engine takes this loop over, but its first half has not started yet.
    pub fn waits(&self, now: f64) -> bool {
        self.turns == 0 && engine_ready() && self.next.is_some_and(|next| now < next)
    }

    pub fn wait_ms(&self, now: f64) -> f64 {
        if !self.by_engine && !self.waits(now) {
            return if self.calm { CALM_FRAME_MS } else { 0.0 };
        }

        self.next.map_or(0.0, |next| (next - now).max(0.0))
    }
}

struct Planner {
    ticket: u64,
    due: Option<f64>,
}

/// A look at the tweens after `delay_ms`; it runs only while `begin` still takes its ticket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub delay_ms: f64,
    pub ticket: u64,
}

fn planner<T>(work: impl FnOnce(&mut Planner) -> T) -> T {
    work(
        &mut PLANNED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

/// The next look at the tweens, or `None` while nothing moves or an earlier look is planned already.
pub fn plan(now: f64) -> Option<Plan> {
    let delay_ms = super::tween::wait_ms(now)?.max(FRAME_MS);
    let due = now + delay_ms;

    planner(|planner| {
        if planner.due.is_some_and(|planned| planned <= due) {
            return None;
        }

        planner.ticket += 1;
        planner.due = Some(due);

        Some(Plan {
            delay_ms,
            ticket: planner.ticket,
        })
    })
}

/// Has to run when a planned look begins, or when it could not be planned: `false` when a sooner one replaced it.
pub fn begin(ticket: u64) -> bool {
    planner(|planner| {
        let current = planner.ticket == ticket;

        if current {
            planner.due = None;
        }

        current
    })
}

pub fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Release);
}

pub fn hidden() -> bool {
    HIDDEN.load(Ordering::Acquire)
}

/// Whether this changes what the phone asked for before.
pub fn set_reduced(reduced: bool) -> bool {
    REDUCED.swap(reduced, Ordering::AcqRel) != reduced
}

/// Whether the phone asks for less motion.
pub fn reduced() -> bool {
    REDUCED.load(Ordering::Acquire)
}

/// Tells calm loops that the phone is in Low Power Mode or warm.
pub fn set_saving(saving: bool) {
    SAVING.store(saving, Ordering::Release);
}

pub fn saving() -> bool {
    SAVING.load(Ordering::Acquire)
}

pub(super) fn left_alone(now: f64) -> bool {
    if TOUCHED.swap(false, Ordering::AcqRel) {
        AWAKE_UNTIL.store((now + LEFT_ALONE_MS).to_bits(), Ordering::Release);
    }

    let alone = now >= f64::from_bits(AWAKE_UNTIL.load(Ordering::Acquire));
    LEFT_ALONE.store(alone, Ordering::Release);

    alone
}

/// Notes that the phone is in use: `true` when loops may have paused and need another look.
pub fn note_touch() -> bool {
    TOUCHED.store(true, Ordering::Release);

    LEFT_ALONE.swap(false, Ordering::AcqRel)
}

pub fn still() -> bool {
    reduced() || !enabled(Motion::Transitions)
}

/// Draws every loop frame by frame, for a screen without Discord's animation engine.
pub fn draw_in_frames() {
    FRAMES_ONLY.store(true, Ordering::Release);
}

pub fn engine_ready() -> bool {
    !FRAMES_ONLY.load(Ordering::Acquire) && springs::ready()
}

pub fn spring(duration_ms: f64) -> Spring {
    let speed = SETTLE * 1000.0 / duration_ms;

    Spring {
        mass: 1.0,
        stiffness: (speed * speed) as f32,
        damping: (2.0 * speed) as f32,
    }
}
