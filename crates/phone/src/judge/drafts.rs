//! Finds text fields that lose a half-written sentence when something interrupts the person.

use astral_core::app;
use serde::Serialize;
use serde_json::Value;

use super::reach::{Reach, Reached};
use super::stage::Stage;
use crate::Network;
use crate::hunt::{self, Deed};
use crate::routes;
use crate::simulator::Simulator;

const AWAY: &str = "app.background";
const BACK: &str = "app.foreground";
const HOME: &str = "home";

/// Unlike what is typed on the way to a field, as an addon may show that elsewhere.
const HALF_WRITTEN: &str = "I had almost finished writing this";

const WAITING_MS: f64 = 500.0;

const INTERRUPTIONS: [Interruption; 5] = [
    Interruption::Swiped,
    Interruption::Away,
    Interruption::Called,
    Interruption::Offline,
    Interruption::Restarted,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Interruption {
    /// The sheet or page is swiped away.
    Swiped,
    /// Discord goes to the background and comes back.
    Away,
    /// Someone calls, and the call is declined.
    Called,
    /// The network is gone at the moment of sending.
    Offline,
    /// The phone closes Discord, which then starts again.
    Restarted,
}

#[derive(Clone, Debug, Serialize)]
pub struct Survived {
    pub interruption: Interruption,
    /// Whether the sentence was still there, or nothing when this cannot happen to the field.
    pub kept: Option<bool>,
}

/// A text field of the addon, and what became of a sentence in it.
#[derive(Clone, Debug, Serialize)]
pub struct Draft {
    pub label: String,
    /// The way to the field, ending with the sentence being typed.
    pub deeds: Vec<Deed>,
    pub offset: Option<usize>,
    pub outcomes: Vec<Survived>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Drafts {
    pub done: bool,
    pub fields: usize,
    pub found: Vec<Draft>,
}

pub struct Search {
    stage: Stage,
    reach: Reach,
    tried: usize,
    found: Vec<Draft>,
}

fn shows_sentence(simulator: &mut Simulator) -> bool {
    simulator
        .phone()
        .tree()
        .is_some_and(|tree| tree.to_string().contains(HALF_WRITTEN))
}

/// The field while it stays on the screen, with the text the phone put into it.
fn field_of(simulator: &mut Simulator, reached: &Reached) -> Option<(i64, Value)> {
    let Deed::Type { label, after, .. } = &reached.deed else {
        return None;
    };

    let field = hunt::field(simulator, label, *after)?;

    Some((field["id"].as_i64()?, field["props"]["value"].clone()))
}

fn listener(simulator: &mut Simulator, event: &str) -> Option<i32> {
    let tree = simulator.phone().tree()?;
    let found = topmost(&tree, event)?;

    i32::try_from(found["id"].as_i64()?).ok()
}

/// What is drawn last lies above the rest, as a sheet over another one.
fn topmost<'a>(node: &'a Value, event: &str) -> Option<&'a Value> {
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find_map(|child| topmost(child, event))
        .or_else(|| routes::listens(node, event).then_some(node))
}

impl Search {
    pub fn new(simulator: &mut Simulator, plugin: &str) -> Result<Self, String> {
        Ok(Self {
            stage: Stage::new(simulator, plugin)?,
            reach: Reach::new(simulator),
            tried: 0,
            found: Vec::new(),
        })
    }

    fn wait(&mut self, simulator: &mut Simulator) {
        self.stage.wait(simulator, WAITING_MS, |_, _| false);
    }

    /// Does one thing to a person who is typing, or says that it cannot happen here.
    fn interrupt(
        &mut self,
        simulator: &mut Simulator,
        reached: &Reached,
        interruption: Interruption,
    ) -> bool {
        match interruption {
            Interruption::Swiped => match listener(simulator, "dismiss") {
                Some(sheet) => simulator.dismiss(sheet),
                None => return simulator.back(),
            },
            Interruption::Away => {
                simulator.announce(AWAY);
                self.wait(simulator);
                simulator.announce(BACK);
            }
            Interruption::Called => {
                if !simulator.let_someone_call() {
                    return false;
                }

                self.wait(simulator);
                simulator.decline_call();
            }
            Interruption::Offline => {
                simulator.set_network(Network::Offline);
                self.stage.take_sent(simulator);
                self.send(simulator, reached);
                self.wait(simulator);
                simulator.set_network(Network::Online);

                return !self.stage.take_sent(simulator).is_empty();
            }
            Interruption::Restarted => {
                while app::page_open() && simulator.back() {}

                simulator.visit(HOME);
                self.stage.act(simulator, &Deed::Restart);
            }
        }

        true
    }

    /// Sends the field with the keyboard, as its own button does the same.
    fn send(&mut self, simulator: &mut Simulator, reached: &Reached) {
        let node = field_of(simulator, reached).and_then(|(id, _)| i32::try_from(id).ok());

        if let Some(node) = node {
            simulator.submit(node);
        }
    }

    fn survives(
        &mut self,
        simulator: &mut Simulator,
        reached: &Reached,
        interruption: Interruption,
    ) -> Option<bool> {
        self.stage.begin_again(simulator, &[]);
        self.stage.act_all(simulator, &reached.way);
        self.stage.act(simulator, &reached.deed);
        self.wait(simulator);

        let typed = field_of(simulator, reached)?;

        if !self.interrupt(simulator, reached, interruption) {
            return None;
        }

        self.wait(simulator);

        if shows_sentence(simulator) || field_of(simulator, reached) == Some(typed) {
            return Some(true);
        }

        simulator.visit(HOME);
        self.stage.act_all(simulator, &reached.way);
        self.wait(simulator);

        Some(shows_sentence(simulator))
    }

    /// Looks for more text fields, or interrupts someone in the next one.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if !self.reach.is_done() {
            self.reach.step(simulator, &mut self.stage);
            return;
        }

        let field = self.tried / INTERRUPTIONS.len();
        let interruption = INTERRUPTIONS[self.tried % INTERRUPTIONS.len()];

        let Some(mut reached) = self.reach.fields.get(field).cloned() else {
            return;
        };

        if let Deed::Type { text, .. } = &mut reached.deed {
            HALF_WRITTEN.clone_into(text);
        }

        self.tried += 1;
        let kept = self.survives(simulator, &reached, interruption);

        if self.found.len() <= field {
            self.found.push(Draft {
                label: reached.label.clone(),
                deeds: reached.way.iter().cloned().chain([reached.deed]).collect(),
                offset: reached.offset,
                outcomes: Vec::new(),
            });
        }

        self.found[field]
            .outcomes
            .push(Survived { interruption, kept });
    }

    pub fn report(&self) -> Drafts {
        Drafts {
            done: self.reach.is_done()
                && self.tried >= self.reach.fields.len() * INTERRUPTIONS.len(),
            fields: self.reach.fields.len(),
            found: self.found.clone(),
        }
    }
}

/// Whether a sentence survived everything that can happen to its field.
pub fn is_safe(draft: &Draft) -> bool {
    draft
        .outcomes
        .iter()
        .all(|outcome| outcome.kept != Some(false))
}
