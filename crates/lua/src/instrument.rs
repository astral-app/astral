use std::collections::{BTreeMap, HashMap};
use std::ffi::{CStr, c_int};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use crate::debugger::DebugRecord;
use crate::handle::Lua;
use crate::live_values;

const DEEPEST_STACK: c_int = 64;
const MOST_STACKS: usize = 20_000;
const MOST_MEMORY_SAMPLES: usize = 20_000;
const MEMORY_EVERY_MS: f64 = 50.0;
const NAMED_CHUNK: u8 = b'=';
const UNKNOWN_FUNCTION: &str = "(anonymous)";
const MAIN_CHUNK: &str = "main chunk";

static MEASURING: AtomicBool = AtomicBool::new(false);
static FOUND: Mutex<Option<Found>> = Mutex::new(None);

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Place {
    name: String,
    chunk: String,
    line: c_int,
}

#[derive(Default)]
struct Found {
    samples: u64,
    stacks: HashMap<Vec<Place>, u64>,
    lines: HashMap<(String, c_int), u64>,
    coverage: BTreeMap<String, BTreeMap<c_int, u64>>,
    memory: Vec<(f64, String, usize)>,
    last_memory: HashMap<String, f64>,
}

fn found() -> MutexGuard<'static, Option<Found>> {
    FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn measuring() -> bool {
    MEASURING.load(Ordering::Relaxed)
}

fn text(pointer: *const std::ffi::c_char) -> Option<String> {
    (!pointer.is_null()).then(|| {
        unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned()
    })
}

fn chunk_of(record: &DebugRecord) -> Option<String> {
    let source = text(record.source_pointer())?;
    let rest = source.strip_prefix(char::from(NAMED_CHUNK))?;

    Some(rest.to_owned())
}

fn place_of(lua: &mut Lua, level: c_int) -> Option<(Place, c_int)> {
    let mut record = lua.frame(level)?;

    if !lua.frame_info(&mut record, c"Sln") {
        return None;
    }

    let chunk = chunk_of(&record)?;
    let name = text(record.name_pointer()).unwrap_or_else(|| {
        if record.line_defined() == 0 {
            MAIN_CHUNK.to_owned()
        } else {
            UNKNOWN_FUNCTION.to_owned()
        }
    });

    Some((
        Place {
            name,
            chunk,
            line: record.line_defined(),
        },
        record.current_line(),
    ))
}

fn plugin_of(chunk: &str) -> String {
    chunk.split('/').next().unwrap_or(chunk).to_owned()
}

pub fn on_count(lua: &mut Lua, heap_bytes: usize, now_ms: f64) {
    if !measuring() {
        return;
    }

    let depth = (0..DEEPEST_STACK)
        .take_while(|level| lua.frame(*level).is_some())
        .count() as c_int;
    let frames: Vec<(Place, c_int)> = (0..depth)
        .filter_map(|level| place_of(lua, level))
        .collect();

    let Some((top, top_line)) = frames.first().cloned() else {
        return;
    };

    let stack: Vec<Place> = frames.into_iter().rev().map(|(place, _)| place).collect();
    let mut guard = found();
    let Some(found) = guard.as_mut() else {
        return;
    };

    found.samples += 1;

    if found.stacks.len() < MOST_STACKS || found.stacks.contains_key(&stack) {
        *found.stacks.entry(stack).or_default() += 1;
    }

    *found
        .lines
        .entry((top.chunk.clone(), top_line))
        .or_default() += 1;

    let plugin = plugin_of(&top.chunk);
    let due = found
        .last_memory
        .get(&plugin)
        .is_none_or(|last| now_ms - last >= MEMORY_EVERY_MS);

    if due && found.memory.len() < MOST_MEMORY_SAMPLES {
        found.last_memory.insert(plugin.clone(), now_ms);
        found.memory.push((now_ms, plugin, heap_bytes));
    }
}

pub fn on_line(lua: &mut Lua, record: &mut DebugRecord) {
    if !measuring() || !lua.frame_info(record, c"S") {
        return;
    }

    let Some(chunk) = chunk_of(record) else {
        return;
    };

    if let Some(found) = found().as_mut() {
        *found
            .coverage
            .entry(chunk)
            .or_default()
            .entry(record.current_line())
            .or_default() += 1;
    }
}

fn functions(found: &Found) -> Vec<Value> {
    let mut counts: HashMap<&Place, (u64, u64)> = HashMap::new();

    for (stack, count) in &found.stacks {
        let mut seen: Vec<&Place> = Vec::new();

        for place in stack {
            if !seen.contains(&place) {
                counts.entry(place).or_default().1 += count;
                seen.push(place);
            }
        }

        if let Some(leaf) = stack.last() {
            counts.entry(leaf).or_default().0 += count;
        }
    }

    let mut rows: Vec<(&Place, (u64, u64))> = counts.into_iter().collect();
    rows.sort_by(|left, right| {
        right
            .1
            .0
            .cmp(&left.1.0)
            .then(right.1.1.cmp(&left.1.1))
            .then(left.0.cmp(right.0))
    });

    rows.into_iter()
        .map(|(place, (own, total))| {
            json!({ "name": place.name, "chunk": place.chunk, "line": place.line, "self": own, "total": total })
        })
        .collect()
}

fn report(found: &Found) -> Value {
    let mut lines: Vec<(&(String, c_int), &u64)> = found.lines.iter().collect();
    lines.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));

    json!({
        "samples": found.samples,
        "functions": functions(found),
        "lines": lines.into_iter().map(|((chunk, line), samples)| json!({ "chunk": chunk, "line": line, "samples": samples })).collect::<Vec<_>>(),
        "coverage": found.coverage.iter().map(|(chunk, lines)| {
            (chunk.clone(), Value::Object(lines.iter().map(|(line, runs)| (line.to_string(), json!(runs))).collect()))
        }).collect::<serde_json::Map<_, _>>(),
        "memory": found.memory.iter().map(|(at, plugin, bytes)| json!({ "at": at, "plugin": plugin, "bytes": bytes })).collect::<Vec<_>>(),
    })
}

pub fn handle(request: &Value) -> Value {
    match request["command"].as_str().unwrap_or_default() {
        "start" => {
            *found() = Some(Found::default());
            MEASURING.store(true, Ordering::Relaxed);

            json!({})
        }
        "stop" => {
            MEASURING.store(false, Ordering::Relaxed);
            found().take().map_or_else(
                || json!({ "error": "nothing was being measured" }),
                |found| report(&found),
            )
        }
        "watch" => {
            live_values::start(request["plugin"].as_str().unwrap_or_default());

            json!({})
        }
        "unwatch" => {
            live_values::stop();

            json!({})
        }
        "values" => live_values::changed(request["seen"].as_u64().unwrap_or_default()),
        "earlier" => live_values::earlier(
            request["chunk"].as_str().unwrap_or_default(),
            request["line"]
                .as_u64()
                .and_then(|line| usize::try_from(line).ok())
                .unwrap_or_default(),
        ),
        "heap" => crate::host::heap::snapshot(request["plugin"].as_str().unwrap_or_default()),
        other => json!({ "error": format!("unknown instrument command '{other}'") }),
    }
}
