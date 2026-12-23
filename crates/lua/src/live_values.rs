//! Keeps the last values the studio shows beside each line of a plugin while it runs.

use core::ffi::c_int;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_lint::syntax::concrete::{TokenKind, tokens};
use serde_json::{Value, json};

use crate::debugger::{DebugRecord, HIDDEN, chunk_of, stack_depth, value_preview};
use crate::handle::Lua;

const MOST_LOCALS: c_int = 200;
const MOST_EARLIER: usize = 20;
const LONGEST_VALUE: usize = 80;
const TEMPORARY: char = '(';
const PRIVATE: [&str; 6] = [
    "token",
    "password",
    "secret",
    "authorization",
    "cookie",
    "api_key",
];

type Shown = Vec<(String, String)>;

#[derive(Default)]
struct Line {
    runs: u64,
    changed: u64,
    values: Shown,
    earlier: VecDeque<(u64, Shown)>,
}

#[derive(Default)]
struct Code {
    names: BTreeMap<usize, BTreeSet<String>>,
    returns: BTreeSet<usize>,
    lines: BTreeMap<usize, Line>,
}

struct Frame {
    depth: usize,
    function: c_int,
    chunk: String,
    line: usize,
}

struct Watch {
    plugin: String,
    revision: u64,
    began: u64,
    code: BTreeMap<String, Code>,
    frames: Vec<Frame>,
}

static WATCHING: AtomicBool = AtomicBool::new(false);
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

fn watch() -> MutexGuard<'static, Option<Watch>> {
    WATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn watching() -> bool {
    WATCHING.load(Ordering::Relaxed)
}

/// Whether a value under this name is not for a screen others may see.
pub(crate) fn is_private(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    PRIVATE.iter().any(|private| name.contains(private))
}

impl Code {
    fn read(source: &str) -> Self {
        let mut code = Self::default();
        let mut is_field = false;
        let mut line = 1;
        let mut from = 0;

        for token in tokens(source) {
            line += source[from..token.start].matches('\n').count();
            from = token.start;
            let text = &source[token.start..token.end];

            if text == "return" {
                code.returns.insert(line);
            } else if token.kind == TokenKind::Name && !is_field {
                code.names.entry(line).or_default().insert(text.to_owned());
            }

            is_field = matches!(text, "." | ":" | "?.");
        }

        code
    }

    fn note(&mut self, line: usize, values: Shown, revision: u64) {
        let line = self.lines.entry(line).or_default();
        let mut added = Vec::new();
        line.changed = revision;

        for (name, value) in values {
            match line.values.iter_mut().find(|(known, _)| *known == name) {
                Some(known) => known.1 = value,
                None => added.push((name, value)),
            }
        }

        line.values.splice(..0, added);
    }
}

impl Watch {
    fn follows(&self, chunk: &str) -> bool {
        chunk
            .strip_prefix(&self.plugin)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

/// Learns which names stand on each line of a file that is about to run.
pub(crate) fn loads(chunk: &str, source: &[u8]) {
    if !watching() {
        return;
    }

    let mut guard = watch();
    let Some(watch) = guard.as_mut().filter(|watch| watch.follows(chunk)) else {
        return;
    };

    if chunk == watch.plugin {
        watch.code.clear();
        watch.frames.clear();
        watch.began = watch.revision + 1;
    }

    if let Ok(source) = core::str::from_utf8(source) {
        watch.code.insert(chunk.to_owned(), Code::read(source));
    }
}

fn locals(lua: &mut Lua, record: &mut DebugRecord, names: &BTreeSet<String>) -> Shown {
    let mut found: Shown = Vec::new();

    for slot in 1..=MOST_LOCALS {
        let Some(name) = lua.get_local(record, slot) else {
            break;
        };

        if !name.starts_with(TEMPORARY) && names.contains(&name) && !lua.is_function(-1) {
            let value = preview(lua, &name);
            found.retain(|(known, _)| *known != name);
            found.insert(0, (name, value));
        }

        lua.pop(1);
    }

    outer_locals(lua, record, names, &mut found);

    found
}

fn preview(lua: &mut Lua, name: &str) -> String {
    if is_private(name) {
        return HIDDEN.to_owned();
    }

    value_preview(lua, -1, LONGEST_VALUE, &is_private)
}

/// Adds the locals of the functions around this one, but not tables, which are mostly modules.
fn outer_locals(
    lua: &mut Lua,
    record: &mut DebugRecord,
    names: &BTreeSet<String>,
    found: &mut Shown,
) {
    if !lua.frame_info(record, c"f") {
        return;
    }

    let function = lua.top();

    for slot in 1..=MOST_LOCALS {
        let Some(name) = lua.get_upvalue(function, slot) else {
            break;
        };
        let is_shown = names.contains(&name)
            && !lua.is_function(-1)
            && !lua.is_table(-1)
            && found.iter().all(|(known, _)| *known != name);

        if is_shown {
            let value = preview(lua, &name);
            found.push((name, value));
        }

        lua.pop(1);
    }

    lua.pop(1);
}

/// Remembers the locals a watched plugin's line names, before it runs and after.
pub fn on_line(lua: &mut Lua, record: &mut DebugRecord) {
    if !lua.frame_info(record, c"S") {
        return;
    }

    let Some(chunk) = chunk_of(record) else {
        return;
    };
    let mut guard = watch();
    let Some(watch) = guard.as_mut().filter(|watch| watch.follows(&chunk)) else {
        return;
    };

    let line = usize::try_from(record.current_line()).unwrap_or_default();
    let function = record.line_defined();
    let depth = stack_depth(lua);
    let is_same =
        |frame: &Frame| frame.depth == depth && frame.function == function && frame.chunk == chunk;

    while watch
        .frames
        .last()
        .is_some_and(|frame| frame.depth >= depth && !is_same(frame))
    {
        watch.frames.pop();
    }

    let before = watch
        .frames
        .last()
        .filter(|frame| is_same(frame))
        .map(|frame| frame.line);

    watch.revision += 1;
    let revision = watch.revision;
    let Some(code) = watch.code.get_mut(&chunk) else {
        return;
    };
    let top = lua.top();
    let named = |line: usize| code.names.get(&line);

    let after = before
        .and_then(|before| Some((before, named(before)?)))
        .map(|(before, names)| (before, locals(lua, record, names)));
    let now = named(line).map_or_else(Vec::new, |names| locals(lua, record, names));
    lua.set_top(top);

    if let Some((before, values)) = after {
        code.note(before, values, revision);
    }

    let entry = code.lines.entry(line).or_default();

    if entry.runs > 0
        && entry
            .earlier
            .back()
            .is_none_or(|(_, values)| *values != entry.values)
    {
        if entry.earlier.len() == MOST_EARLIER {
            entry.earlier.pop_front();
        }

        let values = core::mem::take(&mut entry.values);
        entry.earlier.push_back((entry.runs, values));
    }

    entry.runs += 1;
    code.note(line, now, revision);
    let ends =
        code.returns.contains(&line) || c_int::try_from(line) == Ok(record.last_line_defined());

    if ends {
        watch.frames.retain(|frame| frame.depth < depth);
    } else if let Some(frame) = watch.frames.last_mut().filter(|frame| is_same(frame)) {
        frame.line = line;
    } else {
        watch.frames.push(Frame {
            depth,
            function,
            chunk,
            line,
        });
    }
}

fn shown(values: &Shown) -> Value {
    values
        .iter()
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect()
}

/// Follows a plugin from its next start on.
pub fn start(plugin: &str) {
    *watch() = Some(Watch {
        plugin: plugin.to_owned(),
        revision: 0,
        began: 0,
        code: BTreeMap::new(),
        frames: Vec::new(),
    });
    WATCHING.store(true, Ordering::Relaxed);
}

pub fn stop() {
    WATCHING.store(false, Ordering::Relaxed);
    *watch() = None;
}

/// The lines whose values changed after revision `seen`, all of them when the plugin started since.
pub fn changed(seen: u64) -> Value {
    let guard = watch();
    let Some(watch) = guard.as_ref() else {
        return json!({ "watching": false });
    };
    let restarted = seen < watch.began;
    let lines: Vec<Value> = watch
        .code
        .iter()
        .flat_map(|(chunk, code)| code.lines.iter().map(move |(at, line)| (chunk, at, line)))
        .filter(|(_, _, line)| restarted || line.changed > seen)
        .map(|(chunk, at, line)| {
            json!({ "chunk": chunk, "line": at, "runs": line.runs, "values": shown(&line.values) })
        })
        .collect();

    json!({
        "watching": true, "revision": watch.revision, "restarted": restarted, "lines": lines,
    })
}

/// The values a line had in its earlier runs, newest first.
pub fn earlier(chunk: &str, line: usize) -> Value {
    watch()
        .as_ref()
        .and_then(|watch| watch.code.get(chunk)?.lines.get(&line))
        .map_or_else(
            || json!([]),
            |line| {
                line.earlier
                    .iter()
                    .rev()
                    .map(|(run, values)| json!({ "run": run, "values": shown(values) }))
                    .collect()
            },
        )
}
