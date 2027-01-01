use std::collections::VecDeque;

use astral_core::lua::host;
use serde::Serialize;
use serde_json::{Value, json};

use super::steps::{Act, act_of, patience, replies};
use super::{blocks, order, split, tables};
use crate::Simulator;
use crate::silence;
use crate::web_answers;

const SECOND_MS: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outcome {
    pub block: usize,
    /// What went wrong, if anything did.
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Progress {
    /// Where the playhead is, in seconds.
    pub at: f64,
    pub done: Vec<Outcome>,
    pub playing: bool,
}

struct Waiting {
    block: usize,
    at_ms: f64,
    patience_ms: f64,
    act: Act,
}

/// A scenario being played on a phone that is already on, at the times its blocks have.
pub struct Playing {
    plugin: String,
    waiting: VecDeque<Waiting>,
    began_ms: Option<f64>,
    asked_ms: Option<f64>,
    now_ms: f64,
    length_ms: f64,
    done: Vec<Outcome>,
}

fn shows(simulator: &mut Simulator, locator: &str) -> bool {
    let tree = simulator.phone().tree().unwrap_or_default();

    shown_in(&tree, locator)
}

fn text_of(props: &Value) -> String {
    let spans = props["spans"].as_array().into_iter().flatten();
    let own = props["text"].as_str().unwrap_or_default();

    spans.fold(own.to_owned(), |text, span| {
        text + span["text"].as_str().unwrap_or_default()
    })
}

fn shown_in(node: &Value, locator: &str) -> bool {
    let props = &node["props"];
    let own = props["accessibilityId"].as_str().unwrap_or_default();

    let matches = match locator.strip_prefix("id:") {
        Some(wanted) => wanted
            .strip_suffix('*')
            .map_or(own == wanted, |start| own.starts_with(start)),
        None => {
            let text = locator.strip_prefix("text:").unwrap_or(locator);

            text_of(props).contains(text)
                || props["accessibilityLabel"]
                    .as_str()
                    .is_some_and(|label| label.contains(text))
        }
    };

    matches
        || node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|child| shown_in(child, locator))
}

impl Playing {
    /// Reads `text` and plans its web answers. Steps that name no addon run in `plugin`.
    pub fn new(text: &str, plugin: &str) -> Result<Self, String> {
        let steps = tables(&split(text))?;
        let blocks = blocks(&steps);

        let waiting = order(&blocks)
            .into_iter()
            .map(|block| {
                Ok(Waiting {
                    block,
                    at_ms: blocks[block].at * SECOND_MS,
                    patience_ms: patience(&steps[block]) * SECOND_MS,
                    act: act_of(&steps[block])
                        .map_err(|error| format!("step {}: {error}", block + 1))?,
                })
            })
            .collect::<Result<_, String>>()?;

        web_answers::plan(replies(text)?);

        Ok(Self {
            plugin: plugin.to_owned(),
            waiting,
            began_ms: None,
            asked_ms: None,
            now_ms: 0.0,
            length_ms: blocks
                .iter()
                .map(|block| (block.at + block.seconds) * SECOND_MS)
                .fold(0.0, f64::max),
            done: Vec::new(),
        })
    }

    pub fn progress(&self) -> Progress {
        Progress {
            at: self.now_ms / SECOND_MS,
            done: self.done.clone(),
            playing: !self.waiting.is_empty() || self.now_ms < self.length_ms,
        }
    }

    /// Nothing when it worked, or why it did not yet.
    fn attempt(&self, simulator: &mut Simulator, act: &Act) -> Option<String> {
        match act {
            Act::Nothing => None,
            Act::Do(deed) => (!silence::act(simulator, deed))
                .then(|| "the phone does not show what this needs".to_owned()),
            Act::Link(link) => {
                let answer = simulator.dev(&json!({
                    "method": "POST", "route": "/open", "body": json!({ "link": link }).to_string(),
                }));

                answer["body"]["error"].as_str().map(str::to_owned)
            }
            Act::Answer(url) => (!web_answers::arrive(url)).then(|| web_answers::missing(url)),
            Act::Look { locator, present } => (shows(simulator, locator) != *present).then(|| {
                let state = if *present { "not there" } else { "still there" };

                format!("{locator} is {state}")
            }),
            Act::Eval {
                plugin,
                code,
                expect,
            } => {
                let result = host::eval(plugin.as_deref().unwrap_or(&self.plugin), code);

                expect
                    .as_ref()
                    .filter(|expected| result.trim() != expected.trim())
                    .map(|expected| format!("expected {expected}, got {result}"))
            }
        }
    }

    /// Does everything whose time has come. A step that can't be done yet holds up the ones after it.
    pub fn advance(&mut self, simulator: &mut Simulator, now_ms: f64) {
        let began = *self.began_ms.get_or_insert(now_ms);
        self.now_ms = now_ms - began;

        while let Some(next) = self.waiting.front()
            && next.at_ms <= self.now_ms
        {
            let problem = self.attempt(simulator, &next.act);
            let asked = *self.asked_ms.get_or_insert(self.now_ms);

            if problem.is_some() && self.now_ms - asked < next.patience_ms {
                return;
            }

            let failed = problem.is_some();
            self.done.push(Outcome {
                block: next.block,
                problem,
            });
            self.asked_ms = None;
            self.waiting.pop_front();

            if failed {
                self.waiting.clear();
                self.length_ms = self.now_ms;
            }
        }
    }
}
