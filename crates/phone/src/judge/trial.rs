//! The checks that try an addon again and again, one short step at a time.

use serde::{Deserialize, Serialize};

use super::day::{Day, Life};
use super::dead_taps::{self, DeadTaps};
use super::drafts::{self, Drafts};
use super::modes::{self, HiddenModes};
use super::old_information::{self, OldInformation};
use crate::hunt::effect::{self, Shown};
use crate::simulator::Simulator;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trial {
    DeadTaps { patience_ms: f64 },
    Modes,
    Day { seed: u64 },
    Drafts,
    OldInformation,
    Effect { seed: u64 },
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tried {
    DeadTaps(DeadTaps),
    Modes(HiddenModes),
    Day(Day),
    Drafts(Drafts),
    OldInformation(OldInformation),
    Effect(Shown),
}

impl Tried {
    pub fn is_done(&self) -> bool {
        match self {
            Self::DeadTaps(found) => found.done,
            Self::Modes(found) => found.done,
            Self::Day(day) => day.done,
            Self::Drafts(found) => found.done,
            Self::OldInformation(found) => found.done,
            Self::Effect(shown) => shown.done,
        }
    }
}

pub enum Trying {
    DeadTaps(Box<dead_taps::Search>),
    Modes(Box<modes::Search>),
    Day(Box<Life>),
    Drafts(Box<drafts::Search>),
    OldInformation(Box<old_information::Search>),
    Effect(Box<effect::Search>),
}

impl Trying {
    pub fn begin(simulator: &mut Simulator, plugin: &str, trial: &Trial) -> Result<Self, String> {
        simulator.set_unseen(true);

        Ok(match trial {
            Trial::DeadTaps { patience_ms } => Self::DeadTaps(Box::new(dead_taps::Search::new(
                simulator,
                plugin,
                *patience_ms,
            )?)),
            Trial::Modes => Self::Modes(Box::new(modes::Search::new(simulator, plugin)?)),
            Trial::Day { seed } => Self::Day(Box::new(Life::new(simulator, plugin, *seed)?)),
            Trial::Drafts => Self::Drafts(Box::new(drafts::Search::new(simulator, plugin)?)),
            Trial::OldInformation => {
                Self::OldInformation(Box::new(old_information::Search::new(simulator, plugin)?))
            }
            Trial::Effect { seed } => {
                Self::Effect(Box::new(effect::Search::begin(simulator, plugin, *seed)?))
            }
        })
    }

    pub fn step(&mut self, simulator: &mut Simulator) {
        match self {
            Self::DeadTaps(search) => search.step(simulator),
            Self::Modes(search) => search.step(simulator),
            Self::Day(life) => life.step(simulator),
            Self::Drafts(search) => search.step(simulator),
            Self::OldInformation(search) => search.step(simulator),
            Self::Effect(search) => search.step(simulator),
        }
    }

    pub fn report(&self) -> Tried {
        match self {
            Self::DeadTaps(search) => Tried::DeadTaps(search.report()),
            Self::Modes(search) => Tried::Modes(search.report()),
            Self::Day(life) => Tried::Day(life.report()),
            Self::Drafts(search) => Tried::Drafts(search.report()),
            Self::OldInformation(search) => Tried::OldInformation(search.report()),
            Self::Effect(search) => Tried::Effect(search.report()),
        }
    }
}
