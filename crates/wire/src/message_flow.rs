use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::abi::Callback;

const LOOKAHEAD: Duration = Duration::from_millis(1500);
const MINIMUM_AHEAD: u32 = 8;
const MAXIMUM_AHEAD: u32 = 50;
const RATE_WEIGHT: f32 = 0.5;
const MAXIMUM_PENDING: usize = 256;

pub type MessagesAhead = unsafe fn(channel: u64, anchor: u64, older: bool, count: u32);

static MESSAGES_AHEAD: Callback = Callback::new();
static FLOW: Mutex<Flow> = Mutex::new(Flow::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub channel: u64,
    pub anchor: u64,
    pub older: bool,
    pub count: u32,
}

pub struct Flow {
    channel: u64,
    lowest: u64,
    highest: u64,
    rate: f32,
    flushed_at: Option<Instant>,
    asked: Option<(u64, bool)>,
    pending: Vec<u64>,
}

impl Flow {
    pub const fn new() -> Self {
        Flow {
            channel: 0,
            lowest: 0,
            highest: 0,
            rate: 0.0,
            flushed_at: None,
            asked: None,
            pending: Vec::new(),
        }
    }

    pub fn note(&mut self, message: u64) {
        if message != 0 && self.pending.len() < MAXIMUM_PENDING {
            self.pending.push(message);
        }
    }

    fn reset(&mut self, channel: u64) {
        *self = Flow {
            channel,
            pending: core::mem::take(&mut self.pending),
            ..Flow::new()
        };
    }

    fn rate_after(&self, rows: usize, now: Instant) -> f32 {
        let seconds = self
            .flushed_at
            .map_or(0.0, |flushed| now.duration_since(flushed).as_secs_f32());

        if seconds <= 0.0 {
            return self.rate;
        }

        let current = rows as f32 / seconds;

        self.rate.mul_add(1.0 - RATE_WEIGHT, current * RATE_WEIGHT)
    }

    fn count(&self) -> u32 {
        let wanted = (self.rate * LOOKAHEAD.as_secs_f32()).ceil() as u32;

        wanted.clamp(MINIMUM_AHEAD, MAXIMUM_AHEAD)
    }

    pub fn flush(&mut self, channel: u64, now: Instant) -> Option<Ahead> {
        if channel == 0 {
            self.pending.clear();
            return None;
        }

        if channel != self.channel {
            self.reset(channel);
        }

        let pending = core::mem::take(&mut self.pending);

        let (Some(lowest), Some(highest)) = (pending.iter().min(), pending.iter().max()) else {
            return None;
        };

        let first = self.lowest == 0;
        let older = pending.iter().filter(|id| **id < self.lowest).count();
        let newer = pending.iter().filter(|id| **id > self.highest).count();
        let arrived = if first { pending.len() } else { older + newer };

        self.rate = if first {
            0.0
        } else {
            self.rate_after(arrived, now)
        };

        self.flushed_at = Some(now);

        self.lowest = if first {
            *lowest
        } else {
            self.lowest.min(*lowest)
        };

        self.highest = self.highest.max(*highest);

        if arrived == 0 {
            return None;
        }

        let going_older = first || older >= newer;

        let anchor = if going_older {
            self.lowest
        } else {
            self.highest
        };

        if self.asked == Some((anchor, going_older)) {
            return None;
        }

        self.asked = Some((anchor, going_older));

        Some(Ahead {
            channel,
            anchor,
            older: going_older,
            count: self.count(),
        })
    }
}

impl Default for Flow {
    fn default() -> Self {
        Flow::new()
    }
}

pub fn astral_wire_set_messages_ahead(callback: Option<MessagesAhead>) {
    MESSAGES_AHEAD.set(callback);
}

pub fn note(message: u64) {
    FLOW.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .note(message);
}

/// The oldest and newest message drawn in the open chat.
pub fn seen(channel: u64) -> Option<(u64, u64)> {
    let flow = FLOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    (channel != 0 && flow.channel == channel && flow.lowest != 0)
        .then_some((flow.lowest, flow.highest))
}

pub fn flush() {
    let Some(callback) = MESSAGES_AHEAD.get::<MessagesAhead>() else {
        return;
    };

    let ahead = FLOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .flush(crate::ids::current_channel(), Instant::now());

    if let Some(ahead) = ahead {
        unsafe { callback(ahead.channel, ahead.anchor, ahead.older, ahead.count) };
    }
}
