//! Lives through a day of the simulated Discord and keeps every time the addon asks for attention.

use astral_core::lua::host::activity;
use astral_world::{Dice, Pace};
use serde::Serialize;
use serde_json::{Value, json};

use super::stage::{HOME, Stage};
use crate::simulator::Simulator;

const HOUR_MS: f64 = 3_600_000.0;
const HOURS: usize = 24;
const PARTS_OF_AN_HOUR: usize = 6;
const PARTS: usize = HOURS * PARTS_OF_AN_HOUR;
const PART_MS: f64 = HOUR_MS / PARTS_OF_AN_HOUR as f64;
const CALLS_PER_MILLE: u64 = 80;
const ANSWERS_PER_MILLE: u64 = 300;
const ANSWER: &str = "sounds good, talk later";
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
    /// How many messages others wrote.
    pub messages: usize,
    pub interruptions: Vec<Interruption>,
}

pub struct Life {
    stage: Stage,
    seed: u64,
    dice: Dice,
    parts: usize,
    messages: usize,
    interruptions: Vec<Interruption>,
}

/// Someone who wrote a message, and where.
#[derive(Clone, Debug)]
pub struct Writer {
    pub user: String,
    pub name: String,
    pub channel: String,
    pub is_direct: bool,
}

/// In how many of the six parts of an hour others talk. At night nobody does.
fn talkative_parts(hour: usize) -> u64 {
    match hour {
        20 => 3,
        8 | 10 | 12 | 14 | 16..=19 | 21 | 22 => 1,
        _ => 0,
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
        simulator.visit(HOME);
        activity::clear();
        simulator.set_dark(true);
        simulator.take_writers();

        Ok(Self {
            stage,
            seed,
            dice: Dice::new(seed),
            parts: 0,
            messages: 0,
            interruptions: Vec::new(),
        })
    }

    /// Some of those who write also call for the owner of the phone, who answers some private messages.
    fn go_on(&mut self, simulator: &mut Simulator, writers: &[Writer]) {
        for writer in writers {
            if writer.is_direct {
                if !self.dice.chance(ANSWERS_PER_MILLE) {
                    continue;
                }

                simulator.discord_request(
                    "POST",
                    &format!("/channels/{}/messages", writer.channel),
                    &json!({ "content": ANSWER }),
                );
            } else if self.dice.chance(CALLS_PER_MILLE) {
                let call = json!({
                    "kind": "message",
                    "user": writer.user,
                    "channel": writer.channel,
                    "content": format!("<@{}> what do you think?", simulator.owner()),
                });

                let _ = simulator.act_as(&call);
            }
        }
    }

    /// Lives through the next ten minutes.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if self.parts >= PARTS {
            return;
        }

        let hour = self.parts / PARTS_OF_AN_HOUR;
        let seed = self.seed.wrapping_add(self.parts as u64);
        let is_lively = self.dice.below(PARTS_OF_AN_HOUR as u64) < talkative_parts(hour);
        simulator.gather(is_lively.then_some((seed, Pace::Normal, false)));

        let mut now = self.parts as f64 * PART_MS;
        self.parts += 1;
        let end = self.parts as f64 * PART_MS;
        let mut wait = SHORTEST_STEP_MS;

        while now < end {
            wait = wait.min(end - now);
            now += wait;
            let next = self.stage.pass(simulator, wait);
            wait = next
                .unwrap_or(LONGEST_STEP_MS)
                .clamp(SHORTEST_STEP_MS, LONGEST_STEP_MS);
            let writers = simulator.take_writers();
            self.messages += writers.len();
            let person = writers.last().map(|writer| writer.name.clone());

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
            self.go_on(simulator, &writers);
        }

        if self.parts == PARTS {
            simulator.gather(None);
            simulator.set_dark(false);
        }
    }

    pub fn report(&self) -> Day {
        Day {
            done: self.parts >= PARTS,
            messages: self.messages,
            interruptions: self.interruptions.clone(),
        }
    }
}

/// Whoever wrote the message a gateway event tells of.
pub fn writer_of(event: &Value) -> Option<Writer> {
    let message = &event["d"];
    let author = &message["author"];

    Some(Writer {
        user: author["id"].as_str()?.to_owned(),
        name: author["global_name"]
            .as_str()
            .or_else(|| author["username"].as_str())?
            .to_owned(),
        channel: message["channel_id"].as_str()?.to_owned(),
        is_direct: message["guild_id"].is_null(),
    })
}
