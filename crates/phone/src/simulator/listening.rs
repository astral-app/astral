use astral_mirror::{Playing, Voice, bar_count};
use serde_json::json;

use super::Simulator;

const SPEEDS: [f64; 3] = [1.0, 1.5, 2.0];

/// A voice message someone listens to, or paused.
#[derive(Clone)]
pub struct Listening {
    message: String,
    channel: String,
    voice: Voice,
    heard: f64,
    since_ms: f64,
    speed: f64,
    is_on: bool,
    shown: (u64, u64),
}

impl Listening {
    fn bar(&self) -> f64 {
        self.voice.seconds / bar_count(self.voice.seconds) as f64
    }

    fn shows_at(&self, now_ms: f64) -> (u64, u64) {
        let heard = self.heard_at(now_ms);

        ((heard / self.bar()).round() as u64, heard.round() as u64)
    }

    fn heard_at(&self, now_ms: f64) -> f64 {
        let passed = if self.is_on {
            (now_ms - self.since_ms).max(0.0) / 1000.0 * self.speed
        } else {
            0.0
        };

        (self.heard + passed).min(self.voice.seconds)
    }

    fn settle(&mut self, now_ms: f64) {
        self.heard = self.heard_at(now_ms);
        self.since_ms = now_ms;
    }

    fn next_ms(&self, now_ms: f64) -> f64 {
        let heard = self.heard_at(now_ms);
        let until_change = |step: f64| ((heard / step).round() + 0.5) * step - heard;
        let left = self.voice.seconds - heard;

        until_change(self.bar()).min(until_change(1.0)).min(left) / self.speed * 1000.0
    }
}

impl Simulator {
    pub(super) fn playing(&self) -> Option<Playing> {
        self.listening.as_ref().map(|listening| Playing {
            message: listening.message.clone(),
            seconds: listening.heard_at(self.now_ms),
            speed: listening.speed,
            is_on: listening.is_on,
        })
    }

    pub(super) fn listen(&mut self, message: &str) {
        let now_ms = self.now_ms;

        match &mut self.listening {
            Some(listening) if listening.message == message => {
                listening.settle(now_ms);
                listening.is_on = !listening.is_on;
            }
            _ => {
                let voice = self
                    .client
                    .message(&self.channel, message)
                    .and_then(|stored| self.client.shown_message(stored).voice);

                self.listening = voice.map(|voice| Listening {
                    message: message.to_owned(),
                    channel: self.channel.clone(),
                    voice,
                    heard: 0.0,
                    since_ms: now_ms,
                    speed: SPEEDS[0],
                    is_on: true,
                    shown: (0, 0),
                });
            }
        }

        self.tell_player();
    }

    pub(super) fn change_speed(&mut self) {
        let now_ms = self.now_ms;

        if let Some(listening) = &mut self.listening {
            let place = SPEEDS
                .iter()
                .position(|speed| *speed == listening.speed)
                .unwrap_or_default();

            listening.settle(now_ms);
            listening.speed = SPEEDS[(place + 1) % SPEEDS.len()];
        }

        self.tell_player();
    }

    fn tell_player(&mut self) {
        let heard = self.listening.as_ref().filter(|listening| listening.is_on);

        self.effects.push(heard.map_or_else(
            || json!({ "kind": "voice", "url": null }),
            |listening| {
                json!({
                    "kind": "voice",
                    "url": listening.voice.url,
                    "at": listening.heard,
                    "speed": listening.speed,
                })
            },
        ));
        self.stale = true;
    }

    pub(super) fn keep_listening(&mut self) {
        let Some(listening) = &mut self.listening else {
            return;
        };

        let shows = listening.shows_at(self.now_ms);
        let is_over = listening.heard_at(self.now_ms) >= listening.voice.seconds;
        let is_gone = listening.channel != self.channel
            || self
                .client
                .message(&self.channel, &listening.message)
                .is_none();

        if is_over || is_gone {
            self.listening = None;
            self.tell_player();
        } else if listening.shown != shows {
            listening.shown = shows;
            self.stale = true;
        }
    }

    pub(super) fn listening_due_in(&self) -> Option<f64> {
        self.listening
            .as_ref()
            .filter(|listening| listening.is_on)
            .map(|listening| listening.next_ms(self.now_ms))
    }
}
