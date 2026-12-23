use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::read::{Meaning, Slot, Unit};
use super::{Id, Program, Target, api};

const LONGEST_PATH: usize = 6;
const PLUGIN_STATE: &str = "astral.state";

type Key = (usize, usize, Option<String>);
type Targets = Rc<Vec<Target>>;

#[derive(Default)]
pub(super) struct Memory {
    known: HashMap<Key, Targets>,
    last: HashMap<Key, Targets>,
    open: HashSet<Key>,
}

fn add(found: &mut Vec<Target>, target: Target) {
    if !found.contains(&target) {
        found.push(target);
    }
}

fn add_all(found: &mut Vec<Target>, targets: &[Target]) {
    for target in targets {
        add(found, target.clone());
    }
}

fn longer(path: &str, name: &str) -> Option<String> {
    (path.split('.').count() < LONGEST_PATH).then(|| format!("{path}.{name}"))
}

fn handle_field(name: &str) -> Target {
    api::handle_call(name).map_or(Target::Handle, Target::Api)
}

pub(super) fn shown(meaning: &Meaning, unit: &Unit) -> String {
    match meaning {
        Meaning::Symbol(symbol) => unit.names[*symbol].clone(),
        Meaning::Global(name) => name.clone(),
        Meaning::Field(base, name) => format!("{}.{name}", shown(base, unit)),
        Meaning::Returned(callee) => format!("{}()", shown(callee, unit)),
        Meaning::Module(name) => format!("require(\"{name}\")"),
        Meaning::Unknown(text) => text.clone(),
        _ => "…".to_owned(),
    }
}

impl Program {
    pub(super) fn next_round(&self) -> bool {
        let mut memory = self.memory.borrow_mut();
        let has_changed = memory.known != memory.last;
        memory.last = std::mem::take(&mut memory.known);
        has_changed
    }

    fn remembered(&self, key: Key, find: impl FnOnce(&mut Vec<Target>)) -> Targets {
        {
            let memory = self.memory.borrow();

            if let Some(known) = memory.known.get(&key) {
                return known.clone();
            }

            if memory.open.contains(&key) {
                return memory.last.get(&key).cloned().unwrap_or_default();
            }
        }

        self.memory.borrow_mut().open.insert(key.clone());
        let mut found = Vec::new();
        find(&mut found);
        let found = Rc::new(found);
        let mut memory = self.memory.borrow_mut();
        memory.open.remove(&key);
        memory.known.insert(key, found.clone());

        found
    }

    pub(super) fn resolve(&self, unit: usize, meaning: &Meaning) -> Vec<Target> {
        let found = self.follow(unit, meaning);

        if found.is_empty() {
            return vec![Target::Unknown(shown(meaning, &self.units[unit]))];
        }

        found.to_vec()
    }

    fn follow(&self, unit: usize, meaning: &Meaning) -> Targets {
        let key = (unit, std::ptr::from_ref(meaning).addr(), None);
        self.remembered(key, |found| self.find(unit, meaning, found))
    }

    fn field(&self, unit: usize, base: &Meaning, name: &str) -> Targets {
        let key = (unit, std::ptr::from_ref(base).addr(), Some(name.to_owned()));
        self.remembered(key, |found| self.find_field(unit, base, name, found))
    }

    fn held(&self, unit: usize, slot: &Slot) -> &[Meaning] {
        self.units[unit].held(slot)
    }

    fn exported(&self, module: &str) -> Option<(usize, &[Meaning])> {
        self.index
            .get(module)
            .map(|&unit| (unit, self.units[unit].functions[0].returns.as_slice()))
    }

    fn find(&self, unit: usize, meaning: &Meaning, found: &mut Vec<Target>) {
        let follow_held = |found: &mut Vec<Target>| {
            for held in Slot::of(meaning)
                .iter()
                .flat_map(|slot| self.held(unit, slot))
            {
                add_all(found, &self.follow(unit, held));
            }
        };

        match meaning {
            Meaning::Function(body) => add(found, Target::Function((unit, *body))),
            Meaning::Plain | Meaning::Table(_) => add(found, Target::Plain),
            Meaning::Unknown(text) => add(found, Target::Unknown(text.clone())),
            Meaning::OneOf(sides) => {
                for side in sides {
                    add_all(found, &self.follow(unit, side));
                }
            }
            Meaning::Symbol(symbol) => {
                if let Some((body, index)) = self.units[unit].parameters.get(symbol) {
                    add(found, self.parameter((unit, *body), *index));
                }

                follow_held(found);
            }
            Meaning::Global(name) => {
                follow_held(found);

                if name == "astral" {
                    add(found, Target::Api(name.clone()));
                } else if found.is_empty() && api::is_library(name) {
                    add(found, Target::Library(name.clone()));
                }
            }
            Meaning::Module(name) => match self.exported(name) {
                Some((module, returns)) => {
                    for exported in returns {
                        add_all(found, &self.follow(module, exported));
                    }
                }
                None => add(found, Target::Unknown(shown(meaning, &self.units[unit]))),
            },
            Meaning::Returned(callee) => {
                for callee in self.follow(unit, callee).iter() {
                    match callee {
                        Target::Function((unit, body)) => {
                            for returned in &self.units[*unit].functions[*body].returns {
                                add_all(found, &self.follow(*unit, returned));
                            }
                        }
                        Target::Api(_) | Target::Handle => add(found, Target::Handle),
                        Target::Library(_) | Target::Plain => add(found, Target::Plain),
                        Target::Parameter(..) | Target::Unknown(_) => {
                            add(found, Target::Unknown(shown(meaning, &self.units[unit])));
                        }
                    }
                }
            }
            Meaning::Field(base, name) => add_all(found, &self.field(unit, base, name)),
        }
    }

    fn parameter(&self, id: Id, index: usize) -> Target {
        if self.callbacks.contains(&id) {
            Target::Handle
        } else {
            Target::Parameter(id, index)
        }
    }

    fn find_field(&self, unit: usize, base: &Meaning, name: &str, found: &mut Vec<Target>) {
        let unknown = || Target::Unknown(format!("{}.{name}", shown(base, &self.units[unit])));

        if let Some(slot) = Slot::of(base) {
            for held in self.held(unit, &slot.clone().field(name)) {
                add_all(found, &self.follow(unit, held));
            }

            if !self.held(unit, &slot.clone().any_field()).is_empty() {
                add(found, unknown());
            }

            for held in self.held(unit, &slot) {
                add_all(found, &self.field(unit, held, name));
            }
        }

        match base {
            Meaning::Table(fields) => {
                for (_, value) in fields.iter().filter(|(known, _)| known == name) {
                    add_all(found, &self.follow(unit, value));
                }
            }
            Meaning::Module(module) => match self.exported(module) {
                Some((module, returns)) => {
                    for exported in returns {
                        add_all(found, &self.field(module, exported, name));
                    }
                }
                None => add(found, unknown()),
            },
            Meaning::OneOf(sides) => {
                for side in sides {
                    add_all(found, &self.field(unit, side, name));
                }
            }
            Meaning::Returned(callee) => {
                for callee in self.follow(unit, callee).iter() {
                    match callee {
                        Target::Function((unit, body)) => {
                            for returned in &self.units[*unit].functions[*body].returns {
                                add_all(found, &self.field(*unit, returned, name));
                            }
                        }
                        Target::Api(_) | Target::Handle => add(found, handle_field(name)),
                        Target::Library(_) | Target::Plain => {}
                        Target::Parameter(..) | Target::Unknown(_) => add(found, unknown()),
                    }
                }
            }
            _ => {
                for target in self.follow(unit, base).iter() {
                    match target {
                        Target::Api(path) if path == PLUGIN_STATE => add(found, unknown()),
                        Target::Api(path) => {
                            found.extend(longer(path, name).map(Target::Api));
                        }
                        Target::Library(path) => {
                            found.extend(longer(path, name).map(Target::Library));
                        }
                        Target::Handle => add(found, handle_field(name)),
                        Target::Parameter(..) | Target::Unknown(_) => add(found, unknown()),
                        Target::Function(_) | Target::Plain => {}
                    }
                }
            }
        }
    }

    pub(super) fn handed_over(&self, unit: usize, meaning: &Meaning) -> Vec<(Target, bool)> {
        let mut inside = Vec::new();
        self.find_inside(unit, meaning, &mut HashSet::new(), &mut inside);

        self.resolve(unit, meaning)
            .into_iter()
            .map(|target| (target, false))
            .chain(inside.into_iter().map(|target| (target, true)))
            .collect()
    }

    fn find_inside(
        &self,
        unit: usize,
        meaning: &Meaning,
        seen: &mut HashSet<usize>,
        found: &mut Vec<Target>,
    ) {
        if !seen.insert(std::ptr::from_ref(meaning).addr()) {
            return;
        }

        if let Meaning::Table(fields) = meaning {
            for (_, value) in fields.iter() {
                add_all(found, &self.follow(unit, value));
                self.find_inside(unit, value, seen, found);
            }
        }

        let Some(slot) = Slot::of(meaning) else {
            return;
        };

        for held in self.held(unit, &slot) {
            self.find_inside(unit, held, seen, found);
        }

        for held in self.units[unit].held_inside(&slot) {
            add_all(found, &self.follow(unit, held));
        }
    }
}
