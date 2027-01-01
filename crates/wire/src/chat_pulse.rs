use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::ids::current_channel;

/// How long a message moves a shader that waits for messages.
pub const WAVE_MS: f64 = 3000.0;

pub const NUMBERS: usize = 3;

const MINUTE_MS: f64 = 60_000.0;
const MOTION_PER_MINUTE_MS: f64 = 15_000.0;
const TYPING_MS: f64 = 10_000.0;
const HALF_LIFE_MS: f64 = 30_000.0;
const LIVELY_MESSAGES: f64 = 5.0;

/// A shader that lights up for each message would flash too often if it heard of every one in a rush.
pub const SHORTEST_QUIET_MS: f64 = 400.0;

const LONGEST_QUIET_SECONDS: f64 = 3600.0;
const MOST_WAITING: usize = 128;

static LISTENS: AtomicBool = AtomicBool::new(false);
static WAKES: AtomicBool = AtomicBool::new(false);
static WAITING: Mutex<VecDeque<Heard>> = Mutex::new(VecDeque::new());
static PULSE: Mutex<Pulse> = Mutex::new(Pulse::new());

/// What happened in a chat. Only who did it is known, never what they wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happening {
    Message { author: u64 },
    Typing { user: u64 },
}

struct Heard {
    at: Instant,
    channel: u64,
    happening: Happening,
}

/// How lively the open chat is, from the times of its messages alone.
#[derive(Debug)]
pub struct Pulse {
    channel: u64,
    level: f64,
    last_message: Option<f64>,
    shown_message: Option<f64>,
    typing: Vec<(u64, f64)>,
    wave: Option<f64>,
    minute: f64,
    moved_ms: f64,
}

impl Default for Pulse {
    fn default() -> Self {
        Self::new()
    }
}

impl Pulse {
    pub const fn new() -> Self {
        Self {
            channel: 0,
            level: 0.0,
            last_message: None,
            shown_message: None,
            typing: Vec::new(),
            wave: None,
            minute: f64::NEG_INFINITY,
            moved_ms: 0.0,
        }
    }

    fn enter(&mut self, channel: u64) {
        if self.channel == channel {
            return;
        }

        self.channel = channel;
        self.level = 0.0;
        self.last_message = None;
        self.shown_message = None;
        self.typing.clear();
    }

    fn level(&self, now: f64) -> f64 {
        self.last_message.map_or(0.0, |last| {
            self.level * 0.5_f64.powf((now - last).max(0.0) / HALF_LIFE_MS)
        })
    }

    pub fn note(&mut self, channel: u64, happening: Happening, now: f64) {
        self.enter(channel);
        self.typing.retain(|(_, until)| *until > now);

        match happening {
            Happening::Message { author } => {
                self.typing.retain(|(user, _)| *user != author);
                self.level = self.level(now) + 1.0;
                self.last_message = Some(now);

                if self
                    .shown_message
                    .is_none_or(|shown| now - shown >= SHORTEST_QUIET_MS)
                {
                    self.shown_message = Some(now);
                }

                self.start_wave(now);
            }
            Happening::Typing { user } => {
                self.typing.retain(|(known, _)| *known != user);
                self.typing.push((user, now + TYPING_MS));
            }
        }
    }

    /// A very busy chat would never let the shader rest, so each minute has only so much motion.
    fn start_wave(&mut self, now: f64) {
        if now - self.minute >= MINUTE_MS {
            self.minute = now;
            self.moved_ms = 0.0;
        }

        let more = now + WAVE_MS - self.wave_end().max(now);

        if self.moved_ms + more > MOTION_PER_MINUTE_MS {
            return;
        }

        self.moved_ms += more;
        self.wave = Some(now);
    }

    /// When the motion of the last message is over, long ago when there was none.
    pub fn wave_end(&self) -> f64 {
        self.wave.map_or(f64::NEG_INFINITY, |start| start + WAVE_MS)
    }

    /// How fast a waiting shader moves: at full speed when a message arrives, then slower until it stops.
    pub fn pace(&self, now: f64) -> f64 {
        let left = ((self.wave_end() - now) / WAVE_MS).clamp(0.0, 1.0);

        left * left
    }

    /// How lively the chat is from 0 to 1, the seconds since its last message and how many people type.
    pub fn numbers(&self, channel: u64, now: f64) -> [f32; NUMBERS] {
        if channel != self.channel {
            return [0.0, LONGEST_QUIET_SECONDS as f32, 0.0];
        }

        let liveliness = 1.0 - (-self.level(now) / LIVELY_MESSAGES).exp();
        let quiet = self.shown_message.map_or(LONGEST_QUIET_SECONDS, |last| {
            ((now - last) / 1000.0).clamp(0.0, LONGEST_QUIET_SECONDS)
        });
        let typing = self.typing.iter().filter(|(_, until)| *until > now).count();

        [liveliness as f32, quiet as f32, typing as f32]
    }
}

fn waiting() -> MutexGuard<'static, VecDeque<Heard>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Says whether the shader behind the chats reads the chat's numbers, and whether it waits for messages.
pub(super) fn listen(listens: bool, wakes: bool) {
    let listens = listens && !cfg!(target_family = "wasm");
    LISTENS.store(listens, Ordering::Release);
    WAKES.store(listens && wakes, Ordering::Release);

    if !listens {
        waiting().clear();
    }
}

pub fn listens() -> bool {
    LISTENS.load(Ordering::Acquire)
}

/// Takes in what happened in a chat: `true` when a resting shader has to move for it.
pub fn note(channel: u64, happening: Happening) -> bool {
    if !listens() || channel == 0 || channel != current_channel() {
        return false;
    }

    let mut waiting = waiting();

    if waiting.len() == MOST_WAITING {
        waiting.pop_front();
    }

    waiting.push_back(Heard {
        at: Instant::now(),
        channel,
        happening,
    });

    WAKES.load(Ordering::Acquire) && matches!(happening, Happening::Message { .. })
}

/// The chat's numbers on the clock of whoever draws, which may count from another moment than astral does.
pub(super) fn with_pulse<T>(now: f64, read: impl FnOnce(&Pulse) -> T) -> T {
    let mut pulse = PULSE.lock().unwrap_or_else(PoisonError::into_inner);

    for heard in waiting().drain(..) {
        let at = now - heard.at.elapsed().as_secs_f64() * 1000.0;
        pulse.note(heard.channel, heard.happening, at);
    }

    read(&pulse)
}
