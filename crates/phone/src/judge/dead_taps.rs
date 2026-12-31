//! Finds buttons that give no sign after a tap, and what a second, impatient tap sends.

use astral_core::lua::host::activity;
use serde::Serialize;
use serde_json::{Value, json};

use super::reach::{Reach, Reached};
use super::stage::{Sent, Stage};
use crate::hunt::Deed;
use crate::simulator::Simulator;

/// How long a person waits for a sign before their thoughts wander, by a much used rule of thumb.
pub const PATIENCE_MS: f64 = 1000.0;

const ANSWER_AFTER_PATIENCE_MS: f64 = 1300.0;
const MOST_BUTTONS: usize = 80;

/// What a person sees, hears or feels, and what this phone cannot show.
const SIGNS: [&str; 26] = [
    "alert",
    "announce",
    "calendar",
    "capturePhoto",
    "composer",
    "dismissSheets",
    "editMedia",
    "editText",
    "haptic",
    "haptics",
    "importBackup",
    "notification",
    "offerPick",
    "open",
    "pickDate",
    "pickFile",
    "recordAudio",
    "reveal",
    "share",
    "sound",
    "speak",
    "theme",
    "tooltip",
    "unsimulated",
    "unsupported",
    "webAuth",
];

/// A button that showed nothing in time after a tap that sent something.
#[derive(Clone, Debug, Serialize)]
pub struct DeadTap {
    pub label: String,
    pub deeds: Vec<Deed>,
    pub offset: Option<usize>,
    /// The line that sent the request, such as `studio.badge:12`.
    pub line: Option<String>,
    pub waited_ms: f64,
    pub sent: Vec<Sent>,
    /// What a second tap sent once more.
    pub repeated: Vec<Sent>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeadTaps {
    pub done: bool,
    pub buttons: usize,
    pub tried: usize,
    pub found: Vec<DeadTap>,
}

pub struct Search {
    stage: Stage,
    reach: Reach,
    patience_ms: f64,
    tried: usize,
    found: Vec<DeadTap>,
}

fn gave_a_sign(effects: &[Value]) -> bool {
    effects.iter().any(|effect| {
        effect["kind"]
            .as_str()
            .is_some_and(|kind| SIGNS.contains(&kind))
    })
}

fn sending_line(plugin: &str) -> Option<String> {
    activity::handle(&json!({}))["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "call" && entry["plugin"] == plugin)
        .find(|entry| {
            entry["path"]
                .as_str()
                .is_some_and(|path| path.starts_with("net.") || path.starts_with("discord."))
        })
        .and_then(|entry| entry["line"].as_str().map(str::to_owned))
}

impl Search {
    pub fn new(simulator: &mut Simulator, plugin: &str, patience_ms: f64) -> Result<Self, String> {
        Ok(Self {
            stage: Stage::new(simulator, plugin)?,
            reach: Reach::new(simulator),
            patience_ms,
            tried: 0,
            found: Vec::new(),
        })
    }

    /// Presses once and says whether anything shows, buzzes or sounds in time.
    fn shows(&mut self, simulator: &mut Simulator, deed: &Deed) -> bool {
        let before = simulator.phone().tree();
        self.stage.take_effects();
        self.stage.act(simulator, deed);

        self.stage
            .wait(simulator, self.patience_ms, |stage, simulator| {
                gave_a_sign(&stage.take_effects()) || simulator.phone().tree() != before
            })
            .is_some()
    }

    fn press(&mut self, simulator: &mut Simulator, reached: &Reached) -> Option<DeadTap> {
        self.stage.begin_again(simulator, &[]);
        self.stage.act_all(simulator, &reached.way);
        self.stage.set_answers(
            simulator,
            false,
            self.patience_ms + ANSWER_AFTER_PATIENCE_MS,
        );
        self.stage.take_sent(simulator);
        activity::clear();

        if self.shows(simulator, &reached.deed) {
            return None;
        }

        let sent = self.stage.take_sent(simulator);

        if sent.is_empty() {
            return None;
        }

        let line = sending_line(self.stage.plugin());
        self.shows(simulator, &reached.deed);
        let repeated = self
            .stage
            .take_sent(simulator)
            .into_iter()
            .filter(|again| !again.only_reads() && sent.contains(again))
            .collect();

        Some(DeadTap {
            label: reached.label.clone(),
            deeds: reached
                .way
                .iter()
                .cloned()
                .chain([reached.deed.clone()])
                .collect(),
            offset: reached.offset,
            line,
            waited_ms: self.patience_ms,
            sent,
            repeated,
        })
    }

    /// Whether the same button was found under another message already.
    fn is_known(&self, tap: &DeadTap) -> bool {
        self.found
            .iter()
            .any(|known| known.label == tap.label && known.line == tap.line)
    }

    /// Looks for more buttons, or tries the next one.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if !self.reach.is_done() {
            self.reach.step(simulator, &mut self.stage);
        } else if let Some(reached) = self.reach.buttons.get(self.tried).cloned() {
            self.tried += 1;
            let found = self
                .press(simulator, &reached)
                .filter(|tap| !self.is_known(tap));
            self.found.extend(found);
        }
    }

    fn is_done(&self) -> bool {
        self.reach.is_done() && self.tried >= self.reach.buttons.len().min(MOST_BUTTONS)
    }

    pub fn report(&self) -> DeadTaps {
        DeadTaps {
            done: self.is_done(),
            buttons: self.reach.buttons.len(),
            tried: self.tried,
            found: self.found.clone(),
        }
    }
}
