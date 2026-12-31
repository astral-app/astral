use std::time::{Duration, Instant};

use astral_core::lua::host::haptics::HapticEvent;
use astral_core::lua::host::score::{OutputDelay, Part, Score};
use astral_core::support::playing::Stop;
use serde_json::{Value, json};

/// What a score does at one moment.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    Effect(Value),
    Picture { score: u64, position: usize },
}

struct Waiting {
    due: Instant,
    owner: String,
    score: u64,
    beat: Beat,
}

/// The scores of a simulated phone: nothing is late here, so every cue happens exactly at its time.
#[derive(Default)]
pub struct Scores {
    waiting: Vec<Waiting>,
}

pub fn felt(events: &[HapticEvent]) -> Value {
    let pattern: Vec<Value> = events
        .iter()
        .map(|event| {
            json!({
                "time": event.time,
                "intensity": event.intensity,
                "duration": event.duration,
            })
        })
        .collect();

    json!({ "kind": "haptics", "count": events.len(), "events": pattern })
}

fn beats(score: &Score) -> Vec<(f64, Beat)> {
    let mut beats = Vec::new();

    for step in score.plan(&OutputDelay::default(), 0.0) {
        match step.part {
            Part::Sound(position) => {
                let sound = &score.sounds[position];
                beats.push((
                    step.at_ms,
                    Beat::Effect(json!({
                        "kind": "sound", "volume": sound.volume, "path": sound.path,
                        "owner": score.owner, "sound": score.id,
                    })),
                ));
            }
            Part::Vibration => beats.extend(score.vibration.iter().map(|event| {
                let now = HapticEvent {
                    time: 0.0,
                    ..*event
                };

                (step.at_ms + event.time, Beat::Effect(felt(&[now])))
            })),
            Part::Picture(position) => beats.push((
                step.at_ms,
                Beat::Picture {
                    score: score.id,
                    position,
                },
            )),
        }
    }

    beats
}

impl Scores {
    pub fn add(&mut self, score: &Score, now: Instant) {
        self.waiting
            .extend(beats(score).into_iter().map(|(at_ms, beat)| Waiting {
                due: now + Duration::from_secs_f64(at_ms / 1000.0),
                owner: score.owner.clone(),
                score: score.id,
                beat,
            }));
        self.waiting.sort_by_key(|waiting| waiting.due);
    }

    pub fn stop(&mut self, stop: &Stop) {
        self.waiting.retain(|waiting| {
            waiting.owner != stop.owner || stop.id.is_some_and(|id| id != waiting.score)
        });
    }

    pub fn take_due(&mut self, now: Instant) -> Vec<Beat> {
        let due = self.waiting.partition_point(|waiting| waiting.due <= now);

        self.waiting
            .drain(..due)
            .map(|waiting| waiting.beat)
            .collect()
    }

    pub fn next_due(&self) -> Option<Instant> {
        self.waiting.first().map(|waiting| waiting.due)
    }
}
