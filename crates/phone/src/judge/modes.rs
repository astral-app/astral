//! Finds settings that change what leaves the phone while the screen looks the same.

use std::collections::VecDeque;

use astral_world::ids;
use serde::Serialize;
use serde_json::{Value, json};

use super::stage::{Sent, Stage};
use crate::hunt::{self, Choices, Deed};
use crate::simulator::Simulator;

const COMPOSER: &str = "composer";
const ID_DIGITS: usize = 17;
const NEW: &str = "new";
const SAID: &str = "On my way";
const EDITED: &str = "On my way, five minutes";

/// How long the servers need to answer, as what they answer can be the sign.
const ANSWERED_MS: f64 = 600.0;

const ACTIONS: [Action; 4] = [Action::Type, Action::Edit, Action::Reply, Action::Send];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Type,
    Send,
    Reply,
    Edit,
}

/// What a person sees around one action, and what it sent.
struct Seen {
    before: Value,
    after: Value,
    sent: Vec<Sent>,
}

/// A setting that changed what an action sent although nothing on the screen told.
#[derive(Clone, Debug, Serialize)]
pub struct HiddenMode {
    pub key: String,
    pub usual: Value,
    pub value: Value,
    /// Another setting that has to be away from its default first, as it hides the sign.
    pub with: Option<(String, Value)>,
    pub action: Action,
    pub sent_usually: Vec<Sent>,
    pub sent: Vec<Sent>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HiddenModes {
    pub done: bool,
    pub settings: usize,
    pub tried: usize,
    pub found: Vec<HiddenMode>,
}

/// One value of a setting to compare with its default.
struct Comparison {
    setting: usize,
    value: Value,
    with: Option<(String, Value)>,
}

pub struct Search {
    stage: Stage,
    since_ms: i64,
    settings: Vec<Choices>,
    waiting: VecDeque<Comparison>,
    tried: usize,
    usual: Option<Vec<Seen>>,
    found: Vec<HiddenMode>,
}

/// A screen without what tells nobody anything: the numbers nodes are known by, and clocks that went on.
fn looks_of(node: &Value) -> Value {
    match node {
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "id" | "key" | "on"))
            .map(|(name, value)| (name.clone(), looks_of(value)))
            .collect(),
        Value::Array(items) => items.iter().map(looks_of).collect(),
        Value::String(text) => text
            .chars()
            .filter(|character| !character.is_ascii_digit())
            .collect::<String>()
            .into(),
        other => other.clone(),
    }
}

/// A text in which everything made after `since_ms` has the same number, as that differs each time.
fn without_new_numbers(text: &str, since_ms: i64) -> String {
    let is_new = |digits: &str| digits.len() >= ID_DIGITS && ids::created_at(digits) >= since_ms;

    text.split_inclusive(|character: char| !character.is_ascii_digit())
        .map(|part| {
            let digits = part.trim_end_matches(|character: char| !character.is_ascii_digit());

            if is_new(digits) {
                format!("{NEW}{}", &part[digits.len()..])
            } else {
                part.to_owned()
            }
        })
        .collect()
}

/// What was sent that others can notice, in no order. Asking for something tells nobody anything.
fn changed_by(sent: &[Sent], since_ms: i64) -> Vec<String> {
    let mut changes: Vec<String> = sent
        .iter()
        .filter(|sent| !sent.only_reads())
        .map(|sent| without_new_numbers(&format!("{sent:?}"), since_ms))
        .collect();

    changes.sort();
    changes
}

fn act(simulator: &mut Simulator, stage: &mut Stage, action: Action) {
    match action {
        Action::Type => stage.act(
            simulator,
            &Deed::Type {
                label: COMPOSER.to_owned(),
                after: 0,
                text: SAID.to_owned(),
            },
        ),
        Action::Send => simulator.say(SAID),
        Action::Reply => {
            if let Some(message) = simulator.newest_message(false) {
                simulator.reply_to(&message);
                stage.settle(simulator);
                simulator.say(SAID);
            }
        }
        Action::Edit => {
            if let Some(message) = simulator.newest_message(true) {
                simulator.edit(&message);
                stage.settle(simulator);
                simulator.say(EDITED);
            }
        }
    }
}

impl Search {
    pub fn new(simulator: &mut Simulator, plugin: &str) -> Result<Self, String> {
        let settings = hunt::choices(plugin);
        let waiting = settings
            .iter()
            .enumerate()
            .flat_map(|(at, setting)| {
                setting
                    .values
                    .iter()
                    .skip(1)
                    .filter(|value| **value != setting.values[0])
                    .map(move |value| Comparison {
                        setting: at,
                        value: value.clone(),
                        with: None,
                    })
            })
            .collect();

        Ok(Self {
            since_ms: simulator.now_ms() as i64,
            stage: Stage::new(simulator, plugin)?,
            settings,
            waiting,
            tried: 0,
            usual: None,
            found: Vec::new(),
        })
    }

    fn live(&mut self, simulator: &mut Simulator, settings: &[(String, Value)]) -> Vec<Seen> {
        self.stage.begin_again(simulator, settings);

        ACTIONS
            .iter()
            .map(|action| {
                let before = looks_of(&simulator.phone().tree().unwrap_or_default());
                self.stage.take_sent(simulator);
                act(simulator, &mut self.stage, *action);
                self.stage.wait(simulator, ANSWERED_MS, |_, _| false);

                Seen {
                    before,
                    after: looks_of(&simulator.phone().tree().unwrap_or_default()),
                    sent: self.stage.take_sent(simulator),
                }
            })
            .collect()
    }

    /// Compares what was seen and sent, and says whether a sign told of it, or nothing when all sent the same.
    fn compare(&mut self, comparison: &Comparison, usual: &[Seen], other: &[Seen]) -> Option<bool> {
        let since_ms = self.since_ms;
        let at = usual.iter().zip(other).position(|(usual, other)| {
            changed_by(&usual.sent, since_ms) != changed_by(&other.sent, since_ms)
        })?;
        let is_told = usual[..=at]
            .iter()
            .zip(other)
            .any(|(usual, other)| usual.before != other.before || usual.after != other.after);

        if !is_told {
            let setting = &self.settings[comparison.setting];
            self.found.push(HiddenMode {
                key: setting.key.clone(),
                usual: setting.values[0].clone(),
                value: comparison.value.clone(),
                with: comparison.with.clone(),
                action: ACTIONS[at],
                sent_usually: usual[at].sent.clone(),
                sent: other[at].sent.clone(),
            });
        }

        Some(is_told)
    }

    /// Whether the setting is already known to change something unseen.
    fn is_found(&self, comparison: &Comparison) -> bool {
        let key = &self.settings[comparison.setting].key;

        self.found.iter().any(|found| found.key == *key)
    }

    /// Where a sign tells of a setting, another switch may hide that sign.
    fn try_hiding(&mut self, comparison: &Comparison) {
        let key = &self.settings[comparison.setting].key;
        let hiding = self
            .settings
            .iter()
            .filter(|other| other.key != *key)
            .filter_map(|other| Some((other.key.clone(), json!(!other.values[0].as_bool()?))))
            .map(|switch| Comparison {
                setting: comparison.setting,
                value: comparison.value.clone(),
                with: Some(switch),
            });

        for comparison in hiding.collect::<Vec<_>>().into_iter().rev() {
            self.waiting.push_front(comparison);
        }
    }

    /// Compares the next value of a setting with its default.
    pub fn step(&mut self, simulator: &mut Simulator) {
        let Some(comparison) = self.waiting.pop_front() else {
            return;
        };

        self.tried += 1;

        if self.is_found(&comparison) {
            return;
        }

        let around: Vec<_> = comparison.with.iter().cloned().collect();

        let kept = if around.is_empty() {
            self.usual.take()
        } else {
            None
        };

        let usual = kept.unwrap_or_else(|| self.live(simulator, &around));
        let changed = (
            self.settings[comparison.setting].key.clone(),
            comparison.value.clone(),
        );
        let settings: Vec<_> = around.into_iter().chain([changed]).collect();
        let other = self.live(simulator, &settings);
        let told = self.compare(&comparison, &usual, &other);

        if comparison.with.is_none() {
            self.usual = Some(usual);
        }

        if told == Some(true) && comparison.with.is_none() {
            self.try_hiding(&comparison);
        }
    }

    pub fn report(&self) -> HiddenModes {
        HiddenModes {
            done: self.waiting.is_empty(),
            settings: self.settings.len(),
            tried: self.tried,
            found: self.found.clone(),
        }
    }
}
