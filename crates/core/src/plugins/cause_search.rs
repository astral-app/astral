use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::support::files::{read_text, write_atomically};

const FILE: &str = "cause-search.toml";
const MOST_LAUNCHES: u32 = 40;

/// An addon that may cause the crash, with every addon it can't run without.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suspect {
    pub id: String,
    #[serde(default)]
    pub needs: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    WithoutAddons,
    Together,
    Halving,
    Confirming,
    WithoutTheCause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Named(String),
    AlsoWithoutAddons,
    NotTogether,
    NoSingleAddon,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Next(Search),
    Ended(End),
}

impl Step {
    pub fn ended(self) -> Option<End> {
        match self {
            Step::Next(_) => None,
            Step::Ended(end) => Some(end),
        }
    }
}

/// A search for the addon that crashes Discord at launch. Every launch runs some addons and says whether they crash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Search {
    stage: Stage,
    launches: u32,
    healthy: bool,
    from: usize,
    to: usize,
    suspects: Vec<Suspect>,
}

fn needed_first(suspects: Vec<Suspect>) -> Vec<Suspect> {
    let mut waiting = suspects;
    let mut ordered: Vec<Suspect> = Vec::with_capacity(waiting.len());

    while !waiting.is_empty() {
        let names: BTreeSet<String> = waiting.iter().map(|suspect| suspect.id.clone()).collect();

        let free = |suspect: &Suspect| {
            !suspect
                .needs
                .iter()
                .any(|need| *need != suspect.id && names.contains(need))
        };

        let (ready, blocked): (Vec<Suspect>, Vec<Suspect>) = waiting.into_iter().partition(free);

        if ready.is_empty() {
            ordered.extend(blocked);
            break;
        }

        ordered.extend(ready);
        waiting = blocked;
    }

    ordered
}

impl Search {
    pub fn new(suspects: Vec<Suspect>) -> Self {
        let suspects = needed_first(suspects);

        Self {
            stage: Stage::WithoutAddons,
            launches: 0,
            healthy: false,
            from: 0,
            to: suspects.len(),
            suspects,
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn launches(&self) -> u32 {
        self.launches
    }

    pub fn healthy(&self) -> bool {
        self.healthy
    }

    pub fn note_healthy(&mut self) {
        self.healthy = true;
    }

    fn middle(&self) -> usize {
        self.from + (self.to - self.from) / 2
    }

    fn cause(&self) -> Option<&Suspect> {
        self.suspects.get(self.from)
    }

    /// The addons that run in this launch.
    pub fn running(&self) -> BTreeSet<String> {
        let tested = match self.stage {
            Stage::WithoutAddons => 0..0,
            Stage::Together | Stage::WithoutTheCause => 0..self.suspects.len(),
            Stage::Halving => self.from..self.middle(),
            Stage::Confirming => self.from..self.to,
        };

        let mut running: BTreeSet<String> = self
            .suspects
            .get(tested)
            .into_iter()
            .flatten()
            .flat_map(|suspect| suspect.needs.iter().chain([&suspect.id]))
            .cloned()
            .collect();

        if let (Stage::WithoutTheCause, Some(cause)) = (self.stage, self.cause()) {
            running.remove(&cause.id);
        }

        running
    }

    fn enter(mut self, stage: Stage) -> Step {
        self.stage = stage;
        self.healthy = false;

        Step::Next(self)
    }

    fn narrowed(mut self, from: usize, to: usize) -> Step {
        self.from = from;
        self.to = to;
        let single = to - from == 1;

        self.enter(if single {
            Stage::Confirming
        } else {
            Stage::Halving
        })
    }

    fn named(&self) -> End {
        self.cause()
            .map_or(End::NoSingleAddon, |cause| End::Named(cause.id.clone()))
    }

    /// What follows when the last launch crashed or stayed open.
    pub fn answered(self, crashed: bool) -> Step {
        let (from, middle, to) = (self.from, self.middle(), self.to);

        match (self.stage, crashed) {
            (Stage::WithoutAddons, true) => Step::Ended(End::AlsoWithoutAddons),
            (Stage::WithoutAddons, false) => self.enter(Stage::Together),
            (Stage::Together, false) => Step::Ended(End::NotTogether),
            (Stage::Together, true) if to > from => self.narrowed(from, to),
            (Stage::Halving, true) => self.narrowed(from, middle),
            (Stage::Halving, false) => self.narrowed(middle, to),
            (Stage::Confirming, true) => self.enter(Stage::WithoutTheCause),
            (Stage::WithoutTheCause, false) => Step::Ended(self.named()),
            (Stage::Together | Stage::WithoutTheCause, true) | (Stage::Confirming, false) => {
                Step::Ended(End::NoSingleAddon)
            }
        }
    }

    /// What this launch does, from how the last one ended. One that was closed too early is repeated.
    pub fn opened(self, crashed: bool) -> Step {
        let step = if self.healthy {
            self.answered(false)
        } else if crashed {
            self.answered(true)
        } else {
            Step::Next(self)
        };

        match step {
            Step::Next(search) if search.launches >= MOST_LAUNCHES => {
                Step::Ended(End::NoSingleAddon)
            }
            Step::Next(mut search) => {
                search.launches += 1;
                Step::Next(search)
            }
            ended @ Step::Ended(_) => ended,
        }
    }

    fn sound(&self) -> bool {
        self.from < self.to && self.to <= self.suspects.len()
    }
}

/// How many launches a search among this many addons takes at most.
pub fn most_launches(suspects: usize) -> u32 {
    let halvings = suspects.max(1).next_power_of_two().trailing_zeros();

    halvings + 2
}

fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

pub fn read(state: &Path) -> Option<Search> {
    let text = String::from_utf8(read_text(&path(state))?).ok()?;

    toml::from_str(&text).ok().filter(Search::sound)
}

pub fn save(state: &Path, search: &Search) -> bool {
    toml::to_string(search).is_ok_and(|text| write_atomically(&path(state), text.as_bytes()))
}

pub fn forget(state: &Path) {
    let _ = std::fs::remove_file(path(state));
}
