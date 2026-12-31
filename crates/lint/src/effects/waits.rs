use std::collections::HashSet;

use super::read::{Call, Given, Meaning};
use super::{Id, Modules, Program, Target, api};
use crate::analysis::Span;

const WAITS: [&str; 3] = ["astral.await", "astral.sleep", "astral.task.yield"];
const STARTS_TASKS: [&str; 2] = ["astral.async", "astral.task.scope"];

const HOLDING_HOOKS: [(&str, &[&str]); 2] = [
    ("astral.net.intercept", &["request", "expired"]),
    ("astral.messages.hook", &["send"]),
];

impl Program {
    fn waits(&self, id: Id, seen: &mut HashSet<Id>) -> bool {
        seen.insert(id)
            && self.units[id.0].functions[id.1]
                .calls
                .iter()
                .any(|call| self.call_waits(id, call, seen))
    }

    fn call_waits(&self, id: Id, call: &Call, seen: &mut HashSet<Id>) -> bool {
        self.callees(id, call)
            .into_iter()
            .any(|target| match target {
                Target::Function(to) => self.waits(to, seen),
                Target::Api(path) if WAITS.contains(&path.as_str()) => true,
                Target::Api(path) => {
                    !STARTS_TASKS.contains(&path.as_str())
                        && api::runs_arguments_now(&path)
                        && self.given_waits(id, call, seen)
                }
                Target::Library(path) => {
                    api::library_runs_arguments_now(&path) && self.given_waits(id, call, seen)
                }
                _ => false,
            })
    }

    fn given_waits(&self, id: Id, call: &Call, seen: &mut HashSet<Id>) -> bool {
        call.given()
            .flat_map(|(_, given)| self.resolve(id.0, &given.meaning))
            .any(|target| matches!(target, Target::Function(to) if self.waits(to, seen)))
    }

    fn hooks_in(&self, given: &Given, names: &[&str]) -> Vec<Id> {
        let Meaning::Table(fields) = &given.meaning else {
            return Vec::new();
        };

        fields
            .iter()
            .filter(|(name, _)| names.contains(&name.as_str()))
            .flat_map(|(_, meaning)| self.resolve(0, meaning))
            .filter_map(|target| match target {
                Target::Function(id) if id.0 == 0 => Some(id),
                _ => None,
            })
            .collect()
    }

    fn holding_hooks(&self) -> HashSet<Id> {
        let mut hooks = HashSet::new();

        for (body, function) in self.units[0].functions.iter().enumerate() {
            for call in &function.calls {
                for target in self.callees((0, body), call) {
                    let names = HOLDING_HOOKS
                        .iter()
                        .find(|(path, _)| matches!(&target, Target::Api(called) if called == path));

                    if let Some(((_, names), given)) = names.zip(call.arguments.first()) {
                        hooks.extend(self.hooks_in(given, names));
                    }
                }
            }
        }

        hooks
    }
}

/// The `fn` of every hook that keeps a message or request waiting while it works.
pub fn waiting_hooks(source: &str, modules: Modules) -> Vec<Span> {
    let is_possible = HOLDING_HOOKS.iter().any(|(path, _)| {
        path.rsplit('.')
            .next()
            .is_some_and(|name| source.contains(name))
    });

    if !is_possible {
        return Vec::new();
    }

    let program = Program::load(source, modules);
    let hooks = program.holding_hooks();

    program.units[0]
        .spots
        .iter()
        .filter_map(|(span, meaning)| match meaning {
            Meaning::Function(body)
                if hooks.contains(&(0, *body))
                    && program.waits((0, *body), &mut HashSet::new()) =>
            {
                Some(*span)
            }
            _ => None,
        })
        .collect()
}
