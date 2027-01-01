use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Plugin, started};
use crate::handle::Lua;

const MAX_ENTRIES: usize = 1000;
const MAX_ARGUMENT_TEXT: usize = 16 << 10;
const ENUM_LOOKUP: &str = "enum";
const MAX_ASKERS: usize = 64;

struct Entry {
    id: u64,
    run: u64,
    from: u64,
    plugin: String,
    at: Duration,
    kind: &'static str,
    facts: Value,
}

struct Open {
    run: u64,
    entered: u64,
    stage: String,
    started: Instant,
}

struct Activity {
    began: Instant,
    last_id: u64,
    last_run: u64,
    last_entered: u64,
    revision: u64,
    entries: VecDeque<Entry>,
    open: Vec<Open>,
    askers: Vec<Asker>,
    redraws_asked: u64,
}

/// What asked for the next redraw: a call, or the run it was made from.
#[derive(PartialEq, Eq)]
struct Asker {
    plugin: String,
    from: u64,
}

static RECORDING: AtomicBool = AtomicBool::new(false);
static ACTIVITY: Mutex<Option<Activity>> = Mutex::new(None);

fn locked() -> MutexGuard<'static, Option<Activity>> {
    ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

pub fn record(on: bool) {
    let mut activity = locked();

    if on && activity.is_none() {
        *activity = Some(Activity {
            began: Instant::now(),
            last_id: 0,
            last_run: 0,
            last_entered: 0,
            revision: 0,
            entries: VecDeque::new(),
            open: Vec::new(),
            askers: Vec::new(),
            redraws_asked: 0,
        });
    } else if !on {
        *activity = None;
    }

    RECORDING.store(on, Ordering::Relaxed);
}

/// What the running code did last, for work that it starts and that answers later.
pub(crate) fn cause() -> Option<u64> {
    if !recording() {
        return None;
    }

    locked().as_ref()?.cause()
}

/// Notes that astral's parts of the screen are to be drawn again, and what asked for it.
pub(crate) fn redraw_asked() {
    if !recording() {
        return;
    }

    let mut guard = locked();

    let Some(activity) = guard.as_mut() else {
        return;
    };

    activity.redraws_asked += 1;
    let asker = activity.cause().and_then(|from| {
        let entry = activity
            .entries
            .iter()
            .rev()
            .find(|entry| entry.id == from)?;

        Some(Asker {
            plugin: entry.plugin.clone(),
            from,
        })
    });

    if let Some(asker) = asker
        && activity.askers.len() < MAX_ASKERS
        && !activity.askers.contains(&asker)
    {
        activity.askers.push(asker);
    }
}

/// Notes one redraw: how many parts astral worked out again, whether that was all of them, and the nodes that changed.
pub fn redrew(parts: usize, whole: bool, nodes: &[i32]) {
    if !recording() {
        return;
    }

    if let Some(activity) = locked().as_mut() {
        let askers = std::mem::take(&mut activity.askers);
        let asked = std::mem::take(&mut activity.redraws_asked);
        let by: Vec<Value> = askers
            .iter()
            .map(|asker| json!({ "plugin": asker.plugin, "from": asker.from }))
            .collect();
        let first = askers.first();
        let from = first.map_or(0, |asker| asker.from);
        let plugin = first.map_or("", |asker| asker.plugin.as_str());
        activity.add(
            plugin,
            "redraw",
            json!({ "parts": parts, "whole": whole, "nodes": nodes, "asked": asked, "by": by }),
        );

        if let Some(entry) = activity.entries.back_mut() {
            entry.from = from;
        }
    }
}

/// How long the recording runs, in milliseconds.
pub fn elapsed_ms() -> Option<f64> {
    locked()
        .as_ref()
        .map(|activity| activity.began.elapsed().as_secs_f64() * 1000.0)
}

/// Everything recorded, oldest first. `from` names the call or run that started an entry, or is 0.
pub fn entries() -> Vec<Value> {
    locked().as_ref().map(Activity::listed).unwrap_or_default()
}

pub fn latest() -> u64 {
    locked().as_ref().map_or(0, |activity| activity.last_id)
}

pub fn clear() {
    if let Some(activity) = locked().as_mut() {
        activity.began = Instant::now();
        activity.revision += 1;
        activity.entries.clear();
    }
}

impl Activity {
    fn run(&self) -> u64 {
        self.open.last().map_or(0, |open| open.run)
    }

    fn cause(&self) -> Option<u64> {
        let run = self.run();
        let call = self
            .entries
            .iter()
            .rev()
            .take_while(|entry| entry.id > run)
            .find(|entry| entry.kind == "call" && entry.run == run)
            .map(|entry| entry.id);

        call.or((run > 0).then_some(run))
    }

    fn add(&mut self, plugin: &str, kind: &'static str, facts: Value) -> u64 {
        self.last_id += 1;
        self.revision += 1;

        if self.entries.len() == MAX_ENTRIES {
            self.entries.pop_front();
        }

        self.entries.push_back(Entry {
            id: self.last_id,
            run: self.run(),
            from: 0,
            plugin: plugin.to_owned(),
            at: self.began.elapsed(),
            kind,
            facts,
        });

        self.last_id
    }

    fn listed(&self) -> Vec<Value> {
        self.entries
            .iter()
            .map(|entry| {
                let mut facts = entry.facts.clone();
                facts["id"] = json!(entry.id);
                facts["run"] = json!(entry.run);
                facts["from"] = json!(entry.from);
                facts["plugin"] = json!(entry.plugin);
                facts["kind"] = json!(entry.kind);
                facts["at"] = json!(entry.at.as_secs_f64() * 1000.0);
                facts
            })
            .collect()
    }

    fn repeats(&self, plugin: &str, stage: &str, from: u64) -> Option<u64> {
        let last = self.entries.back()?;

        (last.kind == "run"
            && last.plugin == plugin
            && last.run == self.run()
            && last.from == from
            && last.facts["stage"] == stage
            && last.facts["error"].is_null())
        .then_some(last.id)
    }
}

pub(crate) fn enter(plugin: &str, stage: &str, from: Option<u64>) {
    if !recording() {
        return;
    }

    if let Some(activity) = locked().as_mut() {
        let from = from.unwrap_or_default();
        let run = activity.repeats(plugin, stage, from).unwrap_or_else(|| {
            let run = activity.add(
                plugin,
                "run",
                json!({ "stage": stage, "times": 0, "ms": 0.0, "instructions": 0 }),
            );

            if let Some(entry) = activity.entries.back_mut() {
                entry.from = from;
            }

            run
        });
        activity.last_entered += 1;
        activity.open.push(Open {
            run,
            entered: activity.last_entered,
            stage: stage.to_owned(),
            started: Instant::now(),
        });
    }
}

pub(crate) fn leave(instructions: i64, error: Option<&str>) {
    if !recording() {
        return;
    }

    let mut guard = locked();

    let Some(activity) = guard.as_mut() else {
        return;
    };

    let Some(open) = activity.open.pop() else {
        return;
    };

    activity.revision += 1;
    activity.last_run = open.run;

    let Some(entry) = activity
        .entries
        .iter_mut()
        .rev()
        .find(|entry| entry.id == open.run)
    else {
        return;
    };

    let facts = &mut entry.facts;
    facts["times"] = json!(facts["times"].as_u64().unwrap_or_default() + 1);
    facts["instructions"] =
        json!(facts["instructions"].as_i64().unwrap_or_default() + instructions);
    facts["ms"] = json!(
        facts["ms"].as_f64().unwrap_or_default() + open.started.elapsed().as_secs_f64() * 1000.0
    );

    if let Some(error) = error {
        facts["error"] = json!(error);
    }
}

pub(crate) fn note(plugin: &str, kind: &'static str, facts: Value) {
    if !recording() {
        return;
    }

    if let Some(activity) = locked().as_mut() {
        activity.add(plugin, kind, facts);
    }
}

/// Notes what became of an event a plugin's handler just answered.
pub(crate) fn answered(plugin: &str, kind: &str, outcome: &str) {
    if !recording() {
        return;
    }

    if let Some(activity) = locked().as_mut() {
        activity.add(
            plugin,
            "gateway",
            json!({ "type": kind, "outcome": outcome }),
        );
        let run = activity.last_run;

        if let Some(entry) = activity.entries.back_mut() {
            entry.run = run;
        }
    }
}

pub(crate) fn logged(plugin: &str, line: &str) {
    note(plugin, "log", json!({ "text": line }));
}

/// Which of the plugins' runs is under way, counted from 1, with the name of the part it entered.
pub fn current() -> Option<(u64, String)> {
    locked()
        .as_ref()?
        .open
        .last()
        .map(|open| (open.entered, open.stage.clone()))
}

fn argument(lua: &mut Lua, index: core::ffi::c_int) -> Value {
    let value = lua.loose_json(index);

    if crate::json::encoded_length(&value) > MAX_ARGUMENT_TEXT {
        json!("<large value>")
    } else {
        value
    }
}

pub(crate) fn called(lua: &mut Lua) {
    if !recording() {
        return;
    }

    let Some(plugin) = lua.plugin().map(|plugin| plugin.identifier().to_owned()) else {
        return;
    };

    let path = lua.text(1).unwrap_or_default();

    if path == ENUM_LOOKUP {
        return;
    }

    let arguments: Vec<Value> = (2..=lua.top()).map(|index| argument(lua, index)).collect();

    note(
        &plugin,
        "call",
        json!({ "path": path, "arguments": arguments, "line": started::running_line(lua) }),
    );
}

fn timers(plugin: &Plugin) -> Vec<Value> {
    plugin
        .timers
        .iter()
        .map(|(id, timer)| {
            json!({ "id": id, "plugin": plugin.identifier(), "interval": timer.interval, "delay": timer.delay })
        })
        .collect()
}

fn subscriptions(plugin: &Plugin) -> Vec<Value> {
    let mut counted: BTreeMap<(&str, Vec<&String>), usize> = BTreeMap::new();

    for callback in plugin.event_callbacks.values() {
        *counted
            .entry((callback.event.value(), callback.types.iter().collect()))
            .or_default() += 1;
    }

    counted
        .into_iter()
        .map(|((event, types), handlers)| {
            json!({ "plugin": plugin.identifier(), "event": event, "types": types, "handlers": handlers })
        })
        .collect()
}

fn unsigned_plugins() -> (Vec<Value>, Vec<Value>) {
    let _held = super::lock();

    super::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| !plugin.signed && plugin.running())
        .fold((Vec::new(), Vec::new()), |(mut due, mut heard), plugin| {
            due.extend(timers(plugin));
            heard.extend(subscriptions(plugin));
            (due, heard)
        })
}

fn report(seen: Option<u64>) -> Value {
    let (timers, events) = unsigned_plugins();
    let guard = locked();

    let Some(activity) = guard.as_ref() else {
        return json!({ "recording": false, "timers": timers, "events": events });
    };

    let mut answer = json!({
        "recording": true,
        "revision": activity.revision,
        "timers": timers,
        "events": events,
    });

    if seen != Some(activity.revision) {
        answer["entries"] = activity.listed().into();
    }

    answer
}

pub fn handle(request: &Value) -> Value {
    if let Some(on) = request["record"].as_bool() {
        record(on);
    }

    if request["clear"] == true {
        clear();
    }

    if let Some(timer) = request["fire"].as_u64() {
        super::timers::fire(timer);
    }

    report(request["seen"].as_u64())
}
