//! Explains why one of a plugin's callbacks did nothing when something happened on the phone, by
//! doing it again on a phone nobody looks at and following the plugin's code.

use std::collections::{BTreeMap, BTreeSet};

use astral_core::lua::branches::{self, BranchKind, Handed, Passed, Site};
use astral_core::lua::host::{self, activity};
use astral_lint::suggest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::hunt::{press, restart};
use crate::input::Input;
use crate::journal::{Cause, Journal};
use crate::routes::Touch;
use crate::session::{hearing, identified_by};
use crate::simulator::{ObjectChange, Simulator};
use crate::together::{general, link_in, message_like};

const PATCH: &str = "astral.ui.patch";
const INSERT: &str = "astral.ui.insert";
const EVENT: &str = "astral.events.on";
const CAPTURED: &str = "capture ";
const MOST_TICKS: usize = 8;
const TICK_MS: f64 = 50.0;
const MOST_COMPARED: usize = 4;
const MOST_STOPS: usize = 5;
const MOST_CALLS: usize = 8;
const SHORTEST_LIKENESS: usize = 3;

/// Something that happened on a phone, told so that another phone can do it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Again {
    Press {
        identifier: String,
        after: usize,
        hold: bool,
    },
    PressNamed {
        label: String,
        hold: bool,
    },
    Type {
        label: String,
        text: String,
    },
    Submit {
        label: String,
    },
    Back,
    Open {
        route: String,
    },
    Gateway {
        event: Value,
    },
    Person {
        command: Value,
    },
    Edit {
        change: ObjectChange,
    },
    UndoEdit,
    System {
        event: String,
    },
    Slide {
        identifier: String,
        value: f64,
    },
    Row {
        identifier: String,
        twice: bool,
    },
    Link {
        identifier: String,
        link: String,
        text: String,
    },
    Dismiss,
    Reply {
        message: String,
    },
    Condition {
        input: Input,
    },
}

/// What led up to a moment. `ends_there` is false when the moment was not something done, such as
/// the phone starting, so everything the plugin did until then belongs to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    pub deeds: Vec<Again>,
    pub ends_there: bool,
    #[serde(default)]
    pub missed: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Question {
    pub plugin: String,
    pub at: usize,
    pub call: String,
    #[serde(flatten)]
    pub replay: Replay,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Compared {
    pub text: String,
    pub left: String,
    pub right: String,
}

/// Where a run ended: the last condition it checked, and the `return` it reached.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stop {
    pub times: usize,
    pub line: Option<usize>,
    pub text: String,
    pub side: bool,
    pub compared: Vec<Compared>,
    pub returned: Option<usize>,
}

impl Stop {
    fn is_like(&self, other: &Stop) -> bool {
        (self.line, &self.text, self.side, self.returned)
            == (other.line, &other.text, other.side, other.returned)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Silence {
    Failed {
        message: String,
    },
    Unregistered {
        function: Option<usize>,
        stop: Option<Stop>,
    },
    Unheard {
        event: String,
        types: BTreeSet<String>,
        heard: BTreeSet<String>,
        before: usize,
    },
    Unmatched {
        prefix: String,
        wanted: String,
        found: BTreeSet<String>,
        nearest: Option<String>,
    },
    Idle {
        before: usize,
    },
    Ran {
        times: usize,
        stops: Vec<Stop>,
        calls: BTreeMap<String, usize>,
        error: Option<String>,
    },
}

fn again(cause: &Cause, field: &mut String) -> Option<Result<Again, String>> {
    let pressed = |label: &str, control: &Option<crate::journal::Control>, hold| match control {
        Some(control) => Again::Press {
            identifier: control.identifier.clone(),
            after: control.after,
            hold,
        },
        None => Again::PressNamed {
            label: label.to_owned(),
            hold,
        },
    };

    Some(Ok(match cause {
        Cause::Start | Cause::Addon { .. } | Cause::Phone => return None,
        Cause::Tap { label, control } => pressed(label, control, false),
        Cause::Hold { label, control } => pressed(label, control, true),
        Cause::Type { label, text } => {
            field.clone_from(label);

            Again::Type {
                label: label.clone(),
                text: text.clone(),
            }
        }
        Cause::Submit if !field.is_empty() => Again::Submit {
            label: field.clone(),
        },
        Cause::Open { route } if !route.starts_with(CAPTURED) => Again::Open {
            route: route.clone(),
        },
        Cause::Back { .. } => Again::Back,
        Cause::Gateway { event, data } => Again::Gateway {
            event: json!({ "op": 0, "t": event, "d": data }),
        },
        Cause::Person { command, .. } if command.is_object() => Again::Person {
            command: command.clone(),
        },
        Cause::Condition { name } if !name.contains(' ') => Again::System {
            event: name.clone(),
        },
        Cause::Open { route } => return Some(Err(format!("open the {route}"))),
        Cause::Person { name, deed, .. } => return Some(Err(format!("{deed} by {name}"))),
        Cause::Condition { name } => return Some(Err(name.clone())),
        Cause::Slide { label, .. } => return Some(Err(format!("slide {label}"))),
        Cause::Submit => return Some(Err("press Return".to_owned())),
        Cause::Dismiss => return Some(Err("close a sheet".to_owned())),
        Cause::Reply => return Some(Err("swipe to reply".to_owned())),
    }))
}

/// Everything another phone has to do to get to `moment`, or what it can't do there.
pub fn leading_to(journal: &Journal, moment: u64) -> Result<Replay, String> {
    let mut replay = Replay::default();
    let mut field = String::new();

    for past in journal.moments().filter(|past| past.id <= moment) {
        let is_last = past.id == moment;

        match again(&past.cause, &mut field) {
            None => {}
            Some(Ok(deed)) => {
                replay.deeds.push(deed);
                replay.ends_there = is_last;
            }
            Some(Err(deed)) if is_last => return Err(deed),
            Some(Err(deed)) => replay.missed.push(deed),
        }
    }

    Ok(replay)
}

fn node_of(simulator: &mut Simulator, identifier: &str, after: usize) -> Option<i32> {
    let wanted = general(identifier);

    identified_by(&simulator.phone().tree()?, after, |own| {
        general(own) == wanted
    })
}

fn field_of(simulator: &mut Simulator, identifier: &str, event: &str) -> Option<i32> {
    let wanted = general(identifier);

    hearing(&simulator.phone().tree()?, event, |own| {
        general(own) == wanted
    })
}

/// Does `deed`, or answers false when the phone does not show what it needs.
pub(crate) fn act(simulator: &mut Simulator, deed: &Again) -> bool {
    match deed {
        Again::Press {
            identifier,
            after,
            hold,
        } => {
            let touch = if *hold { Touch::Hold } else { Touch::Tap };

            let Some(node) = node_of(simulator, identifier, *after) else {
                return false;
            };

            simulator.touch(&[node], touch);
        }
        Again::PressNamed { label, hold } => return press(simulator, label, 0, *hold),
        Again::Type { label, text } => {
            let Some(node) = field_of(simulator, label, "changeText") else {
                return false;
            };

            simulator.type_into(node, text);
        }
        Again::Submit { label } => {
            let Some(node) = field_of(simulator, label, "changeText") else {
                return false;
            };

            simulator.submit(node);
        }
        Again::Slide { identifier, value } => {
            let Some(node) = field_of(simulator, identifier, "change") else {
                return false;
            };

            simulator.slide(node, *value);
        }
        Again::Row { identifier, twice } => {
            let Some(node) = node_of(simulator, identifier, 0) else {
                return false;
            };

            simulator.press_row(&[node], *twice);
        }
        Again::Link {
            identifier,
            link,
            text,
        } => {
            let Some(node) = link_in(simulator, identifier, text) else {
                return false;
            };

            simulator.tap_link(node, link, text);
        }
        Again::Dismiss | Again::Back => return simulator.back(),
        Again::Reply { message } => {
            let Some(message) = message_like(simulator, message) else {
                return false;
            };

            simulator.reply_to(&message);
        }
        Again::Condition { input } => return simulator.happen(input.clone()),
        Again::Open { route } => return simulator.visit(route),
        Again::Gateway { event } => simulator.gateway(event.clone()),
        Again::Person { command } => {
            return simulator.act_as(command).is_ok();
        }
        Again::Edit { change } => return simulator.edit_object(change).is_ok(),
        Again::UndoEdit => return simulator.undo_object(),
        Again::System { event } => simulator.announce(event),
    }

    true
}

struct Clock(f64);

impl Clock {
    fn settle(&mut self, simulator: &mut Simulator) {
        for _ in 0..MOST_TICKS {
            self.0 += TICK_MS;
            let tick = simulator.tick(self.0);

            if tick.frames.is_empty() && tick.next.is_none_or(|next| next > TICK_MS) {
                break;
            }
        }
    }
}

/// The conditions of `function` in each of its runs, and what they compared.
fn runs(sites: &[Site], trail: &[Passed], function: usize) -> Vec<Stop> {
    let is_mine = |site: usize| {
        sites
            .get(site)
            .is_some_and(|site| site.function == Some(function))
    };

    let mut runs: Vec<Stop> = Vec::new();
    let mut compared: Vec<Compared> = Vec::new();

    for passed in trail {
        if *passed == Passed::Entered(function) {
            compared.clear();
            runs.push(Stop {
                times: 1,
                ..Stop::default()
            });
            continue;
        }

        let Some(run) = runs.last_mut().filter(|run| run.returned.is_none()) else {
            continue;
        };

        match passed {
            Passed::Compared(site, left, right) => compared.push(Compared {
                text: sites[*site].text.clone(),
                left: left.clone(),
                right: right.clone(),
            }),
            Passed::Went(site, side) if is_mine(*site) => {
                run.line = Some(sites[*site].line);
                run.text.clone_from(&sites[*site].text);
                run.side = *side;
                run.compared = compared.iter().take(MOST_COMPARED).cloned().collect();

                if !matches!(sites[*site].kind, BranchKind::And | BranchKind::Or) {
                    compared.clear();
                }
            }
            Passed::Returned(site) if is_mine(*site) => run.returned = Some(sites[*site].line),
            _ => {}
        }
    }

    runs
}

fn grouped(runs: Vec<Stop>) -> Vec<Stop> {
    let mut stops: Vec<Stop> = Vec::new();

    for run in runs {
        match stops.iter_mut().find(|stop| stop.is_like(&run)) {
            Some(stop) => stop.times += 1,
            None => stops.push(run),
        }
    }

    stops.sort_by_key(|stop| core::cmp::Reverse(stop.times));
    stops.truncate(MOST_STOPS);

    stops
}

fn turned_away(sites: &[Site], trail: &[Passed], guard: (usize, bool)) -> Option<Stop> {
    let (condition, wanted) = guard;
    let site = sites.get(condition)?;
    let at = trail
        .iter()
        .rposition(|passed| *passed == Passed::Went(condition, !wanted))?;
    let compared = trail[..at]
        .iter()
        .rev()
        .map_while(|passed| match passed {
            Passed::Compared(site, left, right) => Some(Compared {
                text: sites[*site].text.clone(),
                left: left.clone(),
                right: right.clone(),
            }),
            _ => None,
        })
        .take(MOST_COMPARED)
        .collect();

    Some(Stop {
        times: 1,
        line: Some(site.line),
        text: site.text.clone(),
        side: !wanted,
        compared,
        returned: None,
    })
}

fn unregistered(sites: &[Site], trail: &[Passed], callback: &Site) -> Silence {
    let Some(function) = callback.function else {
        return Silence::Unregistered {
            function: None,
            stop: None,
        };
    };

    let around = runs(sites, trail, function);

    if around.is_empty() {
        return Silence::Unregistered {
            function: Some(sites[function].line),
            stop: None,
        };
    }

    Silence::Unregistered {
        function: None,
        stop: callback
            .guard
            .and_then(|guard| turned_away(sites, trail, guard))
            .or_else(|| around.last().cloned()),
    }
}

/// What a callback waits for, as the plugin registered it.
enum Wait {
    Event(String, BTreeSet<String>),
    Node(String, String),
}

fn waits_for(plugin: &str, call: &str, handed: &Handed) -> Option<Wait> {
    let _held = host::lock();
    let plugin = unsafe { &*host::find(plugin)? };

    match call {
        EVENT => plugin
            .event_callbacks
            .range(handed.last_event + 1..)
            .next()
            .map(|(_, callback)| {
                Wait::Event(callback.event.value().to_owned(), callback.types.clone())
            }),
        PATCH => plugin
            .node_patches
            .get(handed.patches)
            .map(|patch| Wait::Node(patch.prefix.clone(), patch.kind.clone())),
        INSERT => plugin
            .node_inserts
            .get(handed.inserts)
            .map(|insert| Wait::Node(insert.prefix.clone(), insert.kind.clone())),
        _ => None,
    }
}

fn shown(node: &Value, found: &mut Vec<(String, String)>) {
    if let (Some(identifier), Some(kind)) = (
        node["props"]["accessibilityId"].as_str(),
        node["kind"].as_str(),
    ) && !identifier.is_empty()
    {
        found.push((identifier.to_owned(), kind.to_owned()));
    }

    for child in node["children"].as_array().into_iter().flatten() {
        shown(child, found);
    }
}

fn likeness(left: &str, right: &str) -> usize {
    left.chars()
        .zip(right.chars())
        .take_while(|(left, right)| left.eq_ignore_ascii_case(right))
        .count()
}

/// The name on screen that `wanted` was probably meant to be.
fn nearest(wanted: &str, names: &[(String, String)]) -> Option<String> {
    let starts: BTreeSet<&str> = names
        .iter()
        .map(|(name, _)| &name[..name.floor_char_boundary(wanted.len())])
        .collect();

    if let Some(close) = suggest::closest(wanted, starts) {
        return names
            .iter()
            .find(|(name, _)| name.starts_with(close))
            .map(|(name, _)| name.clone());
    }

    names
        .iter()
        .map(|(name, _)| (likeness(wanted, name), name))
        .filter(|(alike, _)| *alike >= SHORTEST_LIKENESS)
        .max_by_key(|(alike, name)| (*alike, core::cmp::Reverse(name.len())))
        .map(|(_, name)| name.clone())
}

fn unmatched(simulator: &mut Simulator, prefix: &str, wanted: &str) -> Option<Silence> {
    let mut names = Vec::new();
    shown(&simulator.phone().tree()?, &mut names);
    let found: BTreeSet<String> = names
        .iter()
        .filter(|(name, _)| name.starts_with(prefix))
        .map(|(_, kind)| kind.clone())
        .collect();
    let any_kind = wanted.is_empty() || host::is_node_path(wanted);

    if !found.is_empty() && (any_kind || found.contains(wanted)) {
        return None;
    }

    Some(Silence::Unmatched {
        prefix: prefix.to_owned(),
        wanted: wanted.to_owned(),
        nearest: if found.is_empty() {
            nearest(prefix, &names)
        } else {
            None
        },
        found,
    })
}

pub(crate) fn what_it_did(plugin: &str) -> (BTreeMap<String, usize>, Option<String>) {
    let report = activity::handle(&json!({}));
    let mut calls = BTreeMap::new();
    let mut error = None;

    for entry in report["entries"].as_array().into_iter().flatten() {
        if entry["plugin"] != plugin {
            continue;
        }

        if let Some(path) = entry["path"].as_str()
            && (calls.contains_key(path) || calls.len() < MOST_CALLS)
        {
            *calls.entry(path.to_owned()).or_default() += 1;
        }

        error = error.or_else(|| entry["error"].as_str().map(str::to_owned));
    }

    (calls, error)
}

pub(crate) fn why_not_running(plugin: &str) -> Option<String> {
    let _held = host::lock();
    let found = unsafe { &*host::find(plugin)? };

    (!found.running() && !found.last_error.is_empty()).then(|| found.last_error.clone())
}

fn function_of(sites: &[Site], callback: &Site, handed: &Handed) -> Option<usize> {
    let functions = || {
        sites
            .iter()
            .enumerate()
            .filter(|(_, site)| site.kind == BranchKind::Function)
    };

    functions()
        .find(|(_, site)| site.chunk == callback.chunk && site.at == callback.at)
        .or_else(|| {
            functions().find(|(_, site)| {
                site.function.is_some() && site.chunk == handed.chunk && site.line == handed.line
            })
        })
        .map(|(id, _)| id)
}

fn answer(
    simulator: &mut Simulator,
    question: &Question,
    until: &[Passed],
    since: &[Passed],
) -> Result<Silence, String> {
    let sites = branches::sites();
    let everything: Vec<Passed> = until.iter().chain(since).cloned().collect();
    let failed = why_not_running(&question.plugin);

    let Some((id, callback)) = sites.iter().enumerate().find(|(_, site)| {
        site.kind == BranchKind::Callback && site.chunk == question.plugin && site.at == question.at
    }) else {
        return failed
            .map(|message| Silence::Failed { message })
            .ok_or_else(|| "The addon's code has changed; choose the callback again".to_owned());
    };

    let handed = branches::handed()
        .into_iter()
        .rev()
        .find(|handed| handed.site == id);

    let Some(handed) = handed else {
        return Ok(failed.map_or_else(
            || unregistered(&sites, &everything, callback),
            |message| Silence::Failed { message },
        ));
    };

    let Some(function) = function_of(&sites, callback, &handed) else {
        return Err("The studio could not find that function's code".to_owned());
    };

    let ran = runs(&sites, since, function);

    if !ran.is_empty() {
        let (calls, error) = what_it_did(&question.plugin);

        return Ok(Silence::Ran {
            times: ran.len(),
            stops: grouped(ran),
            calls,
            error,
        });
    }

    if let Some(message) = failed {
        return Ok(Silence::Failed { message });
    }

    let before = runs(&sites, until, function).len();

    Ok(match waits_for(&question.plugin, &question.call, &handed) {
        Some(Wait::Event(event, types)) => Silence::Unheard {
            event,
            types,
            heard: simulator.heard(),
            before,
        },
        Some(Wait::Node(prefix, kind)) => {
            unmatched(simulator, &prefix, &kind).unwrap_or(Silence::Idle { before })
        }
        None => Silence::Idle { before },
    })
}

/// Does what led to a moment again and tells how far the asked callback got at its end.
pub fn explain(simulator: &mut Simulator, question: &Question) -> Result<Silence, String> {
    let mut until = Vec::new();
    follow(simulator, &question.plugin, &question.replay, || {
        until = branches::trail();
    })?;
    let since = branches::trail();
    let explained = answer(simulator, question, &until, &since);
    branches::set_following(false);
    restart(&question.plugin);

    explained
}

/// Does what led to a moment again while following the plugin, and calls `at_last` just before its last deed.
pub(crate) fn follow(
    simulator: &mut Simulator,
    plugin: &str,
    replay: &Replay,
    at_last: impl FnOnce(),
) -> Result<(), String> {
    {
        let _held = host::lock();
        let found = host::find(plugin).ok_or_else(|| format!("{plugin} is not installed"))?;

        if unsafe { (*found).signed } {
            return Err(format!(
                "{plugin} is a released copy; open its source first"
            ));
        }
    }

    let Replay {
        deeds, ends_there, ..
    } = replay;
    let mut clock = Clock(simulator.now_ms());

    let (leading, last) = match deeds.split_last() {
        Some((last, leading)) if *ends_there => (leading, Some(last)),
        _ => (deeds.as_slice(), None),
    };

    branches::set_following(true);
    activity::record(true);
    activity::clear();
    simulator.heard();
    restart(plugin);
    clock.settle(simulator);

    for deed in leading {
        act(simulator, deed);
        clock.settle(simulator);
    }

    if let Some(last) = last {
        at_last();
        activity::clear();
        simulator.heard();
        act(simulator, last);
        clock.settle(simulator);
    }

    Ok(())
}
