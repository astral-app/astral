//! Lives through a day of the simulated Discord and keeps every time the addon asks for attention.

use astral_core::lua::host::activity;
use astral_world::Pace;
use serde::Serialize;
use serde_json::{Value, json};

use super::stage::Stage;
use crate::simulator::Simulator;

const HOUR_MS: f64 = 3_600_000.0;
const HOURS: usize = 24;
const SHORTEST_STEP_MS: f64 = 1_000.0;
const LONGEST_STEP_MS: f64 = 30_000.0;

/// What asks for attention, by the part of the API that does it.
const CALLS: [(&str, Way); 12] = [
    ("ui.toast", Way::Toast),
    ("toasts.show", Way::Toast),
    ("toasts.success", Way::Toast),
    ("toasts.info", Way::Toast),
    ("toasts.warning", Way::Toast),
    ("toasts.error", Way::Toast),
    ("ui.haptic", Way::Buzz),
    ("ui.haptic_pattern", Way::Buzz),
    ("haptics.pattern", Way::Buzz),
    ("audio.play", Way::Sound),
    ("audio.speak", Way::Spoken),
    ("ui.announce", Way::Spoken),
];

const NOTICES: [&str; 2] = ["ui.notify", "ui.alert"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Toast,
    Buzz,
    Sound,
    Notification,
    Spoken,
}

/// One time the addon asked for attention.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Interruption {
    /// How long after midnight, on the clock of the simulated phone.
    pub at_ms: f64,
    pub way: Way,
    /// The line that asked, such as `studio.badge:12`.
    pub line: Option<String>,
    /// Who did what the addon answered to.
    pub person: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Day {
    pub done: bool,
    pub hours: usize,
    /// How many messages others wrote.
    pub messages: usize,
    pub interruptions: Vec<Interruption>,
}

pub struct Life {
    stage: Stage,
    seed: u64,
    hours: usize,
    messages: usize,
    interruptions: Vec<Interruption>,
}

/// How lively others are at an hour of the day, or nobody at night.
fn pace_at(hour: usize) -> Option<Pace> {
    match hour {
        0..=6 => None,
        12..=13 | 17 => Some(Pace::Normal),
        18..=21 => Some(Pace::Busy),
        _ => Some(Pace::Calm),
    }
}

fn way_of(path: &str) -> Option<Way> {
    if NOTICES.contains(&path) {
        return Some(Way::Notification);
    }

    CALLS
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, way)| *way)
}

fn asked_for_attention(plugin: &str) -> Vec<(Way, Option<String>)> {
    let report = activity::handle(&json!({}));
    activity::clear();

    report["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "call" && entry["plugin"] == plugin)
        .filter_map(|entry| {
            let way = way_of(entry["path"].as_str()?)?;

            Some((way, entry["line"].as_str().map(str::to_owned)))
        })
        .collect()
}

impl Life {
    /// Starts a day at midnight. The same `seed` always lives the same day.
    pub fn new(simulator: &mut Simulator, plugin: &str, seed: u64) -> Result<Self, String> {
        let mut stage = Stage::new(simulator, plugin)?;
        stage.begin_again(simulator, &[]);
        let until_midnight = HOURS as f64 * HOUR_MS - simulator.since_midnight_ms();
        stage.pass(simulator, until_midnight);
        activity::clear();
        simulator.set_dark(true);
        simulator.take_authors();

        Ok(Self {
            stage,
            seed,
            hours: 0,
            messages: 0,
            interruptions: Vec::new(),
        })
    }

    /// Lives through the next hour.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if self.hours >= HOURS {
            return;
        }

        let seed = self.seed.wrapping_add(self.hours as u64);
        simulator.gather(pace_at(self.hours).map(|pace| (seed, pace, false)));
        self.hours += 1;
        let end = self.hours as f64 * HOUR_MS;
        let mut now = end - HOUR_MS;
        let mut wait = SHORTEST_STEP_MS;

        while now < end {
            wait = wait.min(end - now);
            now += wait;
            let next = self.stage.pass(simulator, wait);
            wait = next
                .unwrap_or(LONGEST_STEP_MS)
                .clamp(SHORTEST_STEP_MS, LONGEST_STEP_MS);
            let authors = simulator.take_authors();
            self.messages += authors.len();
            let person = authors.last().cloned();

            self.interruptions
                .extend(
                    asked_for_attention(self.stage.plugin())
                        .into_iter()
                        .map(|(way, line)| Interruption {
                            at_ms: now,
                            way,
                            line,
                            person: person.clone(),
                        }),
                );
        }

        if self.hours == HOURS {
            simulator.gather(None);
            simulator.set_dark(false);
        }
    }

    pub fn report(&self) -> Day {
        Day {
            done: self.hours >= HOURS,
            hours: self.hours,
            messages: self.messages,
            interruptions: self.interruptions.clone(),
        }
    }
}

/// The name of whoever wrote or did what a gateway event tells of.
pub fn author_of(event: &Value) -> Option<String> {
    let author = &event["d"]["author"];

    author["global_name"]
        .as_str()
        .or_else(|| author["username"].as_str())
        .map(str::to_owned)
}
