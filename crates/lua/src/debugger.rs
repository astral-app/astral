use core::ffi::c_int;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::api::{self as lua, Flow, FrameInfo, HookMask, Mode};
use super::handle::{CallFrame, Lua};

const IDLE_RESUME: Duration = Duration::from_secs(300);
const REPLY_WAIT: Duration = Duration::from_secs(5);
const CONDITION_LIMIT: Duration = Duration::from_millis(50);
const EVALUATE_LIMIT: Duration = Duration::from_secs(1);
const INSTRUCTIONS_BETWEEN_CHECKS: u32 = 1000;
const MAX_CHILDREN: usize = 200;
const MAX_TEXT: usize = 200;
const MAX_STEPS: usize = 1 << 19;
const MAX_PREVIEWED: usize = 8;
const MAX_FRAMES: c_int = 64;
const OWN_CHUNK: &str = "astral";
const TEMPORARY: u8 = b'(';
pub(crate) const HIDDEN: &str = "hidden";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Run,
    Pause,
    Into,
    Over(usize),
    Out(usize),
}

#[derive(Clone)]
enum Key {
    Integer(i64),
    Text(Vec<u8>),
}

#[derive(Clone)]
enum Holder {
    Locals(c_int),
    Upvalues(c_int),
    Local(c_int, c_int),
    Upvalue(c_int, c_int),
    Stored(c_int),
    Field(usize, Key),
}

/// What a hit count such as `5`, `>= 5` or `% 5` asks for.
#[derive(Clone, Copy)]
struct Hits {
    operator: &'static str,
    wanted: u64,
}

impl Hits {
    const OPERATORS: [&'static str; 7] = [">=", "<=", "==", ">", "<", "=", "%"];

    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let operator = Self::OPERATORS
            .into_iter()
            .find(|operator| text.starts_with(operator));
        let number = text[operator.map_or(0, str::len)..].trim();

        Some(Self {
            operator: operator.unwrap_or("=="),
            wanted: number.parse().ok().filter(|wanted| *wanted > 0)?,
        })
    }

    fn fit(self, count: u64) -> bool {
        match self.operator {
            ">=" => count >= self.wanted,
            "<=" => count <= self.wanted,
            ">" => count > self.wanted,
            "<" => count < self.wanted,
            "%" => count.is_multiple_of(self.wanted),
            _ => count == self.wanted,
        }
    }
}

#[derive(Clone, Default)]
struct Breakpoint {
    condition: Option<String>,
    hits: Option<Hits>,
    message: Option<String>,
    count: u64,
}

/// Which errors pause the addons.
#[derive(Clone, Copy, Default, PartialEq)]
enum Errors {
    #[default]
    None,
    Uncaught,
    All,
}

impl Errors {
    fn parse(filters: &Value) -> Self {
        let has = |name: &str| {
            filters
                .as_array()
                .is_some_and(|filters| filters.iter().any(|filter| filter == name))
        };

        if has("all") {
            Self::All
        } else if has("uncaught") {
            Self::Uncaught
        } else {
            Self::None
        }
    }
}

struct Paused {
    number: u64,
    chunk: String,
    line: c_int,
    depth: usize,
    reason: &'static str,
    problem: Option<String>,
    universe: usize,
}

struct Shared {
    breakpoints: HashMap<String, BTreeMap<c_int, Breakpoint>>,
    errors: Errors,
    step: Step,
    paused: Option<Paused>,
    request: Option<Value>,
    reply: Option<Value>,
    resume: bool,
    holders: Vec<Holder>,
    pauses: u64,
    stepping: usize,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(|| {
    Mutex::new(Shared {
        breakpoints: HashMap::new(),
        errors: Errors::None,
        step: Step::Run,
        paused: None,
        request: None,
        reply: None,
        resume: false,
        holders: Vec::new(),
        pauses: 0,
        stepping: 0,
    })
});

struct Recorder {
    chunk: String,
    steps: Vec<[u32; STEP_FIELDS]>,
    runs: Vec<(u64, String)>,
    starts: Vec<bool>,
    last_entered: u64,
    storage: Vec<Value>,
    changes: Option<u64>,
    settings: Vec<(String, Value)>,
    texts: Interned<String>,
    frames: Interned<Vec<[u32; 2]>>,
    locals: Interned<Vec<[u32; 2]>>,
}

const STEP_FIELDS: usize = 5;

struct Interned<T> {
    order: Vec<T>,
    index: HashMap<T, u32>,
}

impl<T: Clone + Eq + core::hash::Hash> Default for Interned<T> {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<T: Clone + Eq + core::hash::Hash> Interned<T> {
    fn id(&mut self, value: T) -> u32 {
        if let Some(id) = self.index.get(&value) {
            return *id;
        }

        let id = u32::try_from(self.order.len()).unwrap_or(u32::MAX);
        self.order.push(value.clone());
        self.index.insert(value, id);

        id
    }
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

static WAKE: Condvar = Condvar::new();

fn shared() -> MutexGuard<'static, Shared> {
    SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub(crate) fn chunk_of(source: &[u8]) -> Option<String> {
    source
        .strip_prefix(b"=")
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
}

pub(crate) fn stack_depth(lua: &mut Lua) -> usize {
    let mut depth = 0;

    while lua.frame(depth).is_some() {
        depth += 1;
    }

    depth as usize
}

fn step_reason(
    shared: &Shared,
    universe: usize,
    mut depth: impl FnMut() -> usize,
) -> Option<&'static str> {
    if matches!(shared.step, Step::Into | Step::Over(_) | Step::Out(_))
        && shared.stepping != universe
    {
        return None;
    }

    match shared.step {
        Step::Run => None,
        Step::Pause => Some("pause"),
        Step::Into => Some("step"),
        Step::Over(at) => (depth() <= at).then_some("step"),
        Step::Out(at) => (depth() < at).then_some("step"),
    }
}

/// Whether a breakpoint stops here, and what went wrong with its condition.
struct Stop {
    problem: Option<String>,
}

fn reach(lua: &mut Lua, chunk: &str, line: c_int) -> Option<Stop> {
    let breakpoint = shared().breakpoints.get(chunk)?.get(&line)?.clone();

    if let Some(condition) = &breakpoint.condition {
        match holds(lua, condition) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(problem) => {
                return Some(Stop {
                    problem: Some(problem),
                });
            }
        }
    }

    if let Some(hits) = breakpoint.hits
        && !hits.fit(count_hit(chunk, line))
    {
        return None;
    }

    if let Some(message) = &breakpoint.message {
        let text = filled(lua, message);
        crate::support::log::log(crate::support::log::INFO, "debugger", &text);
        crate::host::developer_log(&text);
        return None;
    }

    Some(Stop { problem: None })
}

fn count_hit(chunk: &str, line: c_int) -> u64 {
    shared()
        .breakpoints
        .get_mut(chunk)
        .and_then(|lines| lines.get_mut(&line))
        .map_or(0, |breakpoint| {
            breakpoint.count += 1;
            breakpoint.count
        })
}

fn holds(lua: &mut Lua, condition: &str) -> Result<bool, String> {
    let top = lua.top();
    let held = run_expression(lua, 0, condition, CONDITION_LIMIT).map(|()| lua.is_true(-1));
    lua.set_top(top);
    held
}

/// The message of a logpoint, with the value of each expression in braces.
fn filled(lua: &mut Lua, message: &str) -> String {
    let mut text = String::new();
    let mut rest = message;

    while let Some(open) = rest.find('{') {
        text.push_str(&rest[..open]);
        rest = &rest[open + 1..];

        let Some(close) = closing_brace(rest) else {
            text.push('{');
            break;
        };

        let top = lua.top();
        let value = run_expression(lua, 0, &rest[..close], CONDITION_LIMIT);
        text.push_str(&value.map_or_else(|error| format!("<{error}>"), |()| lua.display(-1)));
        lua.set_top(top);
        rest = &rest[close + 1..];
    }

    text.push_str(rest);
    text
}

fn closing_brace(text: &str) -> Option<usize> {
    let mut depth = 0;

    text.char_indices().find_map(|(at, letter)| {
        match letter {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }

        None
    })
}

pub fn on_line(lua: &mut Lua, info: &FrameInfo) {
    let Some(chunk) = chunk_of(&info.source) else {
        return;
    };

    let line = info.current_line;

    if record_line(lua, &chunk, line) {
        return;
    }

    let stop = reach(lua, &chunk, line);
    let universe = lua.address();
    let guard = shared();

    let reason = match stop {
        Some(_) if active() => Some("breakpoint"),
        _ => step_reason(&guard, universe, || stack_depth(lua)),
    };

    let Some(reason) = reason else {
        return;
    };

    let problem = stop.and_then(|stop| stop.problem);
    pause(lua, guard, (chunk, line), reason, problem);
}

fn pause(
    lua: &mut Lua,
    mut guard: MutexGuard<'static, Shared>,
    (chunk, line): (String, c_int),
    reason: &'static str,
    problem: Option<String>,
) {
    guard.pauses += 1;
    guard.paused = Some(Paused {
        number: guard.pauses,
        chunk,
        line,
        depth: stack_depth(lua),
        reason,
        problem,
        universe: lua.address(),
    });
    guard.step = Step::Run;
    guard.resume = false;
    WAKE.notify_all();
    wait_while_paused(lua, guard);
}

/// astral's own code catches the errors of the addons it runs, so those are not handled yet.
fn is_own(source: &[u8]) -> bool {
    chunk_of(source).is_some_and(|chunk| chunk == OWN_CHUNK)
}

/// The innermost function of an addon, and the line that it is at.
fn failing_place(lua: &mut Lua) -> Option<(String, c_int)> {
    (0..MAX_FRAMES).find_map(|level| {
        let frame = lua.frame(level)?;
        let info = lua.frame_info(frame)?;

        chunk_of(&info.source)
            .filter(|chunk| chunk != OWN_CHUNK)
            .map(|chunk| (chunk, info.current_line))
    })
}

/// Pauses where an error was raised, while its variables are still there.
pub fn on_error(lua: &mut Lua) {
    let errors = shared().errors;

    if !active() || errors == Errors::None || recorder().is_some() {
        return;
    }

    let top = lua.top();
    let caught_in = lua.push_failing().flatten();
    let message = lua.display(-1);
    lua.set_top(top);
    let is_caught = caught_in.is_some_and(|source| !is_own(&source));

    if is_caught && errors != Errors::All {
        return;
    }

    if let Some(place) = failing_place(lua) {
        pause(lua, shared(), place, "exception", Some(message));
    }
}

fn recorder() -> MutexGuard<'static, Option<Recorder>> {
    RECORDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A value on one line, at most `longest` characters, with what `hides` says of a key left out.
pub(crate) fn value_preview(
    lua: &mut Lua,
    index: c_int,
    longest: usize,
    hides: &dyn Fn(&str) -> bool,
) -> String {
    let text = if lua.is_table(index) {
        fields_preview(lua, index, hides)
    } else {
        describe(lua, index).0
    };

    cut(&text, longest)
}

fn table_preview(lua: &mut Lua, index: c_int) -> String {
    cut(&fields_preview(lua, index, &|_| false), MAX_TEXT)
}

fn fields_preview(lua: &mut Lua, index: c_int, hides: &dyn Fn(&str) -> bool) -> String {
    let table = lua.absolute(index);
    let mut parts = Vec::new();
    lua.push_nil();

    while lua.next(table) {
        if parts.len() == MAX_PREVIEWED {
            parts.push("…".to_owned());
            lua.pop(2);
            break;
        }

        let value = describe(lua, -1).0;
        parts.push(match lua.kind(-2) {
            lua::Type::Number => value,
            lua::Type::String => {
                let key = lua.text(-2).unwrap_or_default();
                let value = if hides(&key) { HIDDEN } else { &value };
                format!("{key} = {value}")
            }
            _ => format!("[{}] = {value}", describe(lua, -2).0),
        });
        lua.pop(1);
    }

    format!("{{ {} }}", parts.join(", "))
}

fn recorded_locals(lua: &mut Lua, texts: &mut Interned<String>) -> Vec<[u32; 2]> {
    let mut found = Vec::new();

    let Some(frame) = lua.frame(0) else {
        return found;
    };

    for slot in 1..=MAX_CHILDREN as c_int {
        let Some(name) = lua.get_local(frame, slot) else {
            break;
        };

        if !name.as_bytes().starts_with(&[TEMPORARY]) {
            let value = if lua.is_table(-1) {
                table_preview(lua, -1)
            } else {
                describe(lua, -1).0
            };

            found.push([texts.id(name), texts.id(value)]);
        }

        lua.pop(1);
    }

    found
}

fn recorded_frames(lua: &mut Lua, texts: &mut Interned<String>) -> Vec<[u32; 2]> {
    let mut frames = Vec::new();
    let mut level = 0;

    while level < MAX_FRAMES
        && let Some(frame) = lua.frame(level)
    {
        if let Some(info) = lua.frame_info(frame) {
            let line = u32::try_from(info.current_line).unwrap_or_default();
            frames.push([texts.id(frame_name(lua, frame, &info)), line]);
        }

        level += 1;
    }

    frames
}

impl Recorder {
    fn note_run(&mut self) -> usize {
        let run = crate::host::activity::current().unwrap_or_default();

        if self.runs.last() != Some(&run) {
            self.starts.push(run.0 > self.last_entered);
            self.last_entered = self.last_entered.max(run.0);
            self.runs.push(run);
        }

        self.runs.len() - 1
    }

    fn note_storage(&mut self) -> usize {
        let changes = crate::plugins::storage::changes();
        let settings = crate::host::settings_of(&self.chunk);

        if self.changes != Some(changes) || self.settings != settings {
            self.changes = Some(changes);
            self.settings = settings;
            let entry = |from: &str, key: &str, value: &Value| json!({ "from": from, "key": key, "value": shortened(&value.to_string()) });
            let state: Vec<Value> = crate::host::api::stored(&self.chunk)
                .iter()
                .map(|(key, value)| entry("storage", key, value))
                .chain(
                    self.settings
                        .iter()
                        .map(|(key, value)| entry("settings", key, value)),
                )
                .collect();
            self.storage.push(Value::Array(state));
        }

        self.storage.len()
    }
}

fn record_line(lua: &mut Lua, chunk: &str, line: c_int) -> bool {
    let mut guard = recorder();

    let Some(recorder) = guard.as_mut() else {
        return false;
    };

    if recorder.chunk != chunk || recorder.steps.len() == MAX_STEPS {
        return true;
    }

    let top = lua.top();
    let run = recorder.note_run();
    let storage = recorder.note_storage();
    let frames = recorded_frames(lua, &mut recorder.texts);
    let frames = recorder.frames.id(frames);
    let locals = recorded_locals(lua, &mut recorder.texts);
    let locals = recorder.locals.id(locals);
    lua.set_top(top);
    let line = u32::try_from(line).unwrap_or_default();
    let run = u32::try_from(run).unwrap_or(u32::MAX);
    let storage = u32::try_from(storage).unwrap_or(u32::MAX);
    recorder.steps.push([line, run, storage, frames, locals]);

    true
}

fn start_recording(request: &Value) -> Value {
    let Some(chunk) = request["chunk"].as_str().filter(|chunk| !chunk.is_empty()) else {
        return json!({ "error": "chunk is required" });
    };

    *recorder() = Some(Recorder {
        chunk: chunk.to_owned(),
        steps: Vec::new(),
        runs: Vec::new(),
        starts: Vec::new(),
        last_entered: 0,
        storage: Vec::new(),
        changes: None,
        settings: Vec::new(),
        texts: Interned::default(),
        frames: Interned::default(),
        locals: Interned::default(),
    });
    ACTIVE.store(true, Ordering::Relaxed);

    json!({})
}

fn recording() -> Value {
    match recorder().as_ref() {
        Some(recorder) => json!({
            "recording": true,
            "full": recorder.steps.len() == MAX_STEPS,
            "steps": recorder.steps,
            "texts": recorder.texts.order,
            "frames": recorder.frames.order,
            "locals": recorder.locals.order,
            "storage": recorder.storage,
            "runs": recorder.runs.iter().map(|(_, stage)| stage).collect::<Vec<_>>(),
            "starts": recorder.starts,
        }),
        None => json!({ "recording": false }),
    }
}

fn stop_recording() -> Value {
    let _held = crate::host::lock();

    if let Some(recorder) = recorder().as_mut() {
        recorder.note_storage();
    }

    let recorded = recording();
    *recorder() = None;
    ACTIVE.store(false, Ordering::Relaxed);

    recorded
}

fn wait_while_paused(lua: &mut Lua, mut guard: MutexGuard<'static, Shared>) {
    loop {
        let (next, waited) = WAKE
            .wait_timeout_while(guard, IDLE_RESUME, |shared| {
                shared.request.is_none() && !shared.resume
            })
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard = next;

        if waited.timed_out() {
            ACTIVE.store(false, Ordering::Relaxed);
            guard.breakpoints.clear();
            guard.errors = Errors::None;
            guard.step = Step::Run;
            guard.resume = true;
        }

        if guard.resume {
            release_stored(lua, &guard.holders);
            guard.holders.clear();
            guard.paused = None;
            guard.resume = false;
            WAKE.notify_all();
            return;
        }

        if let Some(request) = guard.request.take() {
            let reply = answer(lua, &mut guard, &request);
            guard.reply = Some(reply);
            WAKE.notify_all();
        }
    }
}

fn release_stored(lua: &mut Lua, holders: &[Holder]) {
    for holder in holders {
        if let Holder::Stored(reference) = holder {
            lua.release(*reference);
        }
    }
}

fn number(request: &Value, key: &str) -> c_int {
    request[key]
        .as_i64()
        .and_then(|value| c_int::try_from(value).ok())
        .unwrap_or(0)
}

fn answer(lua: &mut Lua, shared: &mut Shared, request: &Value) -> Value {
    let top = lua.top();

    let reply = match request["command"].as_str().unwrap_or_default() {
        "stack" => stack(lua),
        "scopes" => scopes(shared, number(request, "frame")),
        "variables" => {
            let reference = request["reference"].as_u64().unwrap_or(0) as usize;
            variables(lua, shared, reference)
        }
        "evaluate" => evaluate(
            lua,
            shared,
            number(request, "frame"),
            request["expression"].as_str().unwrap_or_default(),
        ),
        "set" => set_variable(lua, shared, request),
        other => json!({ "error": format!("unknown debugger command {other}") }),
    };

    lua.set_top(top);

    reply
}

fn frame_name(lua: &mut Lua, frame: CallFrame, info: &FrameInfo) -> String {
    if let Some(name) = lua.frame_name(frame).filter(|name| !name.is_empty()) {
        return name;
    }

    if info.is_main {
        return "main chunk".into();
    }

    format!("function at line {}", info.line_defined)
}

fn stack(lua: &mut Lua) -> Value {
    let mut frames = Vec::new();
    let mut level = 0;

    while level < MAX_FRAMES
        && let Some(frame) = lua.frame(level)
    {
        if let Some(info) = lua.frame_info(frame) {
            frames.push(json!({
                "id": level,
                "name": frame_name(lua, frame, &info),
                "chunk": chunk_of(&info.source),
                "line": info.current_line,
            }));
        }

        level += 1;
    }

    Value::Array(frames)
}

fn register(shared: &mut Shared, holder: Holder) -> usize {
    shared.holders.push(holder);

    shared.holders.len()
}

fn scopes(shared: &mut Shared, frame: c_int) -> Value {
    let locals = register(shared, Holder::Locals(frame));
    let upvalues = register(shared, Holder::Upvalues(frame));

    json!([
        { "name": "Locals", "reference": locals },
        { "name": "Upvalues", "reference": upvalues },
    ])
}

fn push_frame_function(lua: &mut Lua, level: c_int) -> bool {
    lua.frame(level)
        .is_some_and(|frame| lua.push_frame_function(frame))
}

fn push_holder(lua: &mut Lua, holders: &[Holder], index: usize) -> bool {
    match holders.get(index) {
        Some(Holder::Local(level, slot)) => lua
            .frame(*level)
            .is_some_and(|frame| lua.get_local(frame, *slot).is_some()),
        Some(Holder::Upvalue(level, slot)) => {
            if !push_frame_function(lua, *level) {
                return false;
            }

            let found = lua.get_upvalue(-1, *slot).is_some();

            if found {
                lua.remove(-2);
            } else {
                lua.pop(1);
            }

            found
        }
        Some(Holder::Stored(reference)) => {
            lua.push_reference(*reference);
            true
        }
        Some(Holder::Field(parent, key)) => {
            if !push_holder(lua, holders, *parent) {
                return false;
            }

            if !lua.is_table(-1) {
                lua.pop(1);
                return false;
            }

            match key {
                Key::Integer(value) => lua.push_integer(*value),
                Key::Text(text) => lua.push_bytes(text),
            }

            lua.raw_get(-2);
            lua.remove(-2);
            true
        }
        _ => false,
    }
}

fn shortened(text: &str) -> String {
    cut(text, MAX_TEXT)
}

fn cut(text: &str, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn describe(lua: &mut Lua, index: c_int) -> (String, &'static str) {
    let index = lua.absolute(index);

    match lua.kind(index) {
        lua::Type::Nil => ("nil".into(), "nil"),
        lua::Type::Boolean => (lua.to_bool(index).to_string(), "boolean"),
        lua::Type::Number if lua.is_integer(index) => (lua.to_integer(index).to_string(), "number"),
        lua::Type::Number => (lua.to_number(index).to_string(), "number"),
        lua::Type::String => {
            let text = lua.text(index).unwrap_or_default();
            (quoted(&shortened(&text)), "string")
        }
        lua::Type::Table => {
            let length = lua.raw_len(index);
            (
                if length > 0 {
                    format!("table [{length}]")
                } else {
                    "table".into()
                },
                "table",
            )
        }
        lua::Type::Function => ("function".into(), "function"),
        _ => (shortened(&lua.display(index)), "userdata"),
    }
}

/// A value as the debugger shows it, on one line.
pub(crate) fn described(lua: &mut Lua, index: c_int) -> String {
    describe(lua, index).0
}

/// The chunk and line where the Lua function at `index` was written.
pub(crate) fn defined_at(lua: &Lua, index: c_int) -> Option<(String, usize)> {
    let (source, line) = lua.defined_at(index)?;

    Some((chunk_of(&source)?, usize::try_from(line).ok()?))
}

fn variable(lua: &mut Lua, shared: &mut Shared, name: &str, holder: Option<Holder>) -> Value {
    let (value, kind) = describe(lua, -1);

    let reference = match holder {
        Some(holder) if kind == "table" => register(shared, holder),
        _ => 0,
    };

    json!({ "name": name, "value": value, "type": kind, "reference": reference })
}

fn scope_variables(lua: &mut Lua, shared: &mut Shared, level: c_int, upvalues: bool) -> Vec<Value> {
    let mut found = Vec::new();

    let Some(frame) = lua.frame(level) else {
        return found;
    };

    if upvalues && !push_frame_function(lua, level) {
        return found;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            lua.get_upvalue(-1, slot)
        } else {
            lua.get_local(frame, slot)
        };

        let Some(name) = name else {
            break;
        };

        if !name.as_bytes().starts_with(&[TEMPORARY]) {
            let holder = if upvalues {
                Holder::Upvalue(level, slot)
            } else {
                Holder::Local(level, slot)
            };

            found.push(variable(lua, shared, &name, Some(holder)));
        }

        lua.pop(1);
    }

    found
}

fn table_variables(lua: &mut Lua, shared: &mut Shared, parent: usize) -> Vec<Value> {
    let mut found = Vec::new();

    if !push_holder(lua, &shared.holders.clone(), parent) || !lua.is_table(-1) {
        return found;
    }

    let table = lua.top();
    lua.push_nil();

    while found.len() < MAX_CHILDREN && lua.next(table) {
        let key = match lua.kind(-2) {
            lua::Type::Number if lua.is_integer(-2) => Some(Key::Integer(lua.to_integer(-2))),
            lua::Type::String => lua.bytes(-2).map(|bytes| Key::Text(bytes.to_vec())),
            _ => None,
        };

        let name = match &key {
            Some(Key::Integer(value)) => format!("[{value}]"),
            Some(Key::Text(text)) => String::from_utf8_lossy(text).into_owned(),
            None => format!("[{}]", describe(lua, -2).0),
        };

        let holder = key.map(|key| Holder::Field(parent, key));
        found.push(variable(lua, shared, &name, holder));
        lua.pop(1);
    }

    found
}

fn variables(lua: &mut Lua, shared: &mut Shared, reference: usize) -> Value {
    let Some(holder) = reference
        .checked_sub(1)
        .and_then(|index| shared.holders.get(index))
        .cloned()
    else {
        return json!({ "error": format!("no variables under reference {reference}") });
    };

    let found = match holder {
        Holder::Locals(level) => scope_variables(lua, shared, level, false),
        Holder::Upvalues(level) => scope_variables(lua, shared, level, true),
        _ => table_variables(lua, shared, reference - 1),
    };

    Value::Array(found)
}

fn copy_scope(lua: &mut Lua, environment: c_int, level: c_int, upvalues: bool) {
    let Some(frame) = lua.frame(level) else {
        return;
    };

    if upvalues && !push_frame_function(lua, level) {
        return;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            lua.get_upvalue(-1, slot)
        } else {
            lua.get_local(frame, slot)
        };

        let Some(name) = name else {
            break;
        };

        if name.as_bytes().starts_with(&[TEMPORARY]) || name == "_ENV" {
            lua.pop(1);
        } else {
            lua.set_field(environment, &name);
        }
    }

    if upvalues {
        lua.pop(1);
    }
}

fn load_expression(lua: &mut Lua, expression: &str) -> Result<(), String> {
    for code in [format!("return {expression}"), expression.to_owned()] {
        if lua.load(code.as_bytes(), "=debugger", Mode::Text) {
            return Ok(());
        }

        lua.pop(1);
    }

    Err(format!("Failed to compile {expression}"))
}

/// Leaves the value of `expression`, read with the variables of `frame`, on top of the stack.
fn run_expression(
    lua: &mut Lua,
    frame: c_int,
    expression: &str,
    limit: Duration,
) -> Result<(), String> {
    load_expression(lua, expression)?;

    let function = lua.top();
    lua.new_table();
    let environment = lua.top();

    copy_scope(lua, environment, frame, true);
    copy_scope(lua, environment, frame, false);
    lua.new_table();
    lua.raw_get_index(lua::REGISTRYINDEX, lua::GLOBALS);
    lua.set_field(-2, "__index");
    lua.set_metatable(environment);
    lua.set_upvalue(function, 1);

    let started = Instant::now();

    let hook = lua.hook(move |_, _| {
        if started.elapsed() < limit {
            Ok(Flow::Continue)
        } else {
            Err(format!("stopped after {} ms", limit.as_millis()))
        }
    });

    let mask = HookMask {
        count: INSTRUCTIONS_BETWEEN_CHECKS,
        lines: false,
    };

    if lua.under_hook(&hook, mask, |lua| lua.pcall(0, 1)) {
        Ok(())
    } else {
        Err(lua.text(-1).unwrap_or_default())
    }
}

fn evaluate(lua: &mut Lua, shared: &mut Shared, frame: c_int, expression: &str) -> Value {
    if let Err(error) = run_expression(lua, frame, expression, EVALUATE_LIMIT) {
        return json!({ "error": error });
    }

    let (value, kind) = describe(lua, -1);

    let reference = if kind == "table" {
        let stored = lua.reference_at(-1);
        register(shared, Holder::Stored(stored))
    } else {
        0
    };

    json!({ "value": value, "type": kind, "reference": reference })
}

/// The frame whose variables a holder leads to.
fn frame_of(holders: &[Holder], index: usize) -> c_int {
    match holders.get(index) {
        Some(
            Holder::Locals(level)
            | Holder::Upvalues(level)
            | Holder::Local(level, _)
            | Holder::Upvalue(level, _),
        ) => *level,
        Some(Holder::Field(parent, _)) => frame_of(holders, *parent),
        _ => 0,
    }
}

/// The place that `name` stands for among the variables under a holder.
fn place_named(lua: &mut Lua, shared: &mut Shared, holder: usize, name: &str) -> Option<Holder> {
    let known = shared.holders.len();

    let (level, upvalues) = match shared.holders.get(holder)? {
        Holder::Locals(level) => (*level, false),
        Holder::Upvalues(level) => (*level, true),
        _ => {
            let key = field_key(lua, shared, holder, name);
            shared.holders.truncate(known);
            return key.map(|key| Holder::Field(holder, key));
        }
    };

    let frame = lua.frame(level)?;

    if upvalues && !push_frame_function(lua, level) {
        return None;
    }

    let function = lua.top();
    let mut found = None;

    for slot in 1..=MAX_CHILDREN as c_int {
        let held = if upvalues {
            lua.get_upvalue(function, slot)
        } else {
            lua.get_local(frame, slot)
        };

        let Some(held) = held else {
            break;
        };

        lua.pop(1);

        if held == name {
            found = Some(slot);
        }
    }

    found.map(|slot| {
        if upvalues {
            Holder::Upvalue(level, slot)
        } else {
            Holder::Local(level, slot)
        }
    })
}

fn field_key(lua: &mut Lua, shared: &Shared, holder: usize, name: &str) -> Option<Key> {
    if !push_holder(lua, &shared.holders, holder) || !lua.is_table(-1) {
        return None;
    }

    let number = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .and_then(|name| name.parse().ok());
    lua.push_bytes(name.as_bytes());
    let has_text = lua.raw_get(-2) != lua::Type::Nil;

    Some(match number {
        Some(number) if !has_text => Key::Integer(number),
        _ => Key::Text(name.as_bytes().to_vec()),
    })
}

/// Puts the value on top of the stack where a holder leads.
fn store(lua: &mut Lua, holders: &[Holder], place: &Holder) -> bool {
    let value = lua.top();

    match place {
        Holder::Local(level, slot) => lua
            .frame(*level)
            .is_some_and(|frame| lua.set_local(frame, *slot)),
        Holder::Upvalue(level, slot) => {
            if !push_frame_function(lua, *level) {
                return false;
            }

            lua.push_value(value);
            lua.set_upvalue(value + 1, *slot)
        }
        Holder::Field(parent, key) => {
            if !push_holder(lua, holders, *parent) {
                return false;
            }

            match key {
                Key::Integer(number) => lua.push_integer(*number),
                Key::Text(text) => lua.push_bytes(text),
            }

            lua.push_value(value);
            lua.raw_set(value + 1);
            true
        }
        _ => false,
    }
}

/// Gives a variable the value of an expression, which may name the variables beside it.
fn set_variable(lua: &mut Lua, shared: &mut Shared, request: &Value) -> Value {
    let name = request["name"].as_str().unwrap_or_default();
    let refused = || json!({ "error": format!("{name} can't be changed here") });

    let Some(holder) = request["reference"]
        .as_u64()
        .and_then(|reference| usize::try_from(reference).ok()?.checked_sub(1))
    else {
        return refused();
    };

    let Some(place) = place_named(lua, shared, holder, name) else {
        return refused();
    };

    let expression = request["value"].as_str().unwrap_or_default();
    let frame = frame_of(&shared.holders, holder);

    if let Err(error) = run_expression(lua, frame, expression, EVALUATE_LIMIT) {
        return json!({ "error": error });
    }

    let value = lua.top();
    lua.push_value(value);

    if !store(lua, &shared.holders, &place) {
        return refused();
    }

    lua.set_top(value);

    variable(lua, shared, name, Some(place))
}

fn forward(request: &Value) -> Value {
    let mut guard = shared();

    if guard.paused.is_none() {
        return json!({ "error": "the plugins are not paused" });
    }

    guard = WAKE
        .wait_timeout_while(guard, REPLY_WAIT, |shared| shared.request.is_some())
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .0;
    guard.reply = None;
    guard.request = Some(request.clone());
    WAKE.notify_all();
    let (mut guard, waited) = WAKE
        .wait_timeout_while(guard, REPLY_WAIT, |shared| {
            shared.reply.is_none() && shared.paused.is_some()
        })
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if waited.timed_out() {
        guard.request = None;
        return json!({ "error": "the paused plugin did not answer" });
    }

    guard
        .reply
        .take()
        .unwrap_or_else(|| json!({ "error": "the plugins resumed" }))
}

fn resume(step: impl FnOnce(usize) -> Step) -> Value {
    let mut guard = shared();

    let Some((depth, universe)) = guard
        .paused
        .as_ref()
        .map(|paused| (paused.depth, paused.universe))
    else {
        return json!({ "error": "the plugins are not paused" });
    };

    guard.step = step(depth);
    guard.stepping = universe;
    guard.resume = true;
    guard.paused = None;
    WAKE.notify_all();

    json!({})
}

fn set_breakpoints(request: &Value) -> Value {
    let Some(chunk) = request["chunk"].as_str().filter(|chunk| !chunk.is_empty()) else {
        return json!({ "error": "chunk is required" });
    };

    let mut lines = BTreeMap::new();
    let mut problems = Vec::new();

    for wanted in request["breakpoints"].as_array().into_iter().flatten() {
        let line = number(wanted, "line");

        match breakpoint(wanted) {
            Ok(breakpoint) => {
                lines.insert(line, breakpoint);
            }
            Err(error) => problems.push(json!({ "line": line, "error": error })),
        }
    }

    for line in request["lines"].as_array().into_iter().flatten() {
        let is_refused = problems
            .iter()
            .any(|problem: &Value| problem["line"] == *line);

        if let Some(line) = line
            .as_i64()
            .and_then(|line| c_int::try_from(line).ok())
            .filter(|_| !is_refused)
        {
            lines.entry(line).or_insert_with(Breakpoint::default);
        }
    }

    let reply = json!({ "lines": lines.keys().collect::<Vec<_>>(), "problems": problems });
    let mut guard = shared();

    if lines.is_empty() {
        guard.breakpoints.remove(chunk);
    } else {
        guard.breakpoints.insert(chunk.to_owned(), lines);
    }

    reply
}

fn breakpoint(wanted: &Value) -> Result<Breakpoint, String> {
    let text = |key: &str| {
        wanted[key]
            .as_str()
            .filter(|text| !text.trim().is_empty())
            .map(str::to_owned)
    };

    let hits = match text("hitCondition") {
        Some(hits) => Some(
            Hits::parse(&hits)
                .ok_or("write a hit count as a number, or as one after >=, >, < or %")?,
        ),
        None => None,
    };

    Ok(Breakpoint {
        condition: text("condition"),
        hits,
        message: text("logMessage"),
        count: 0,
    })
}

fn state() -> Value {
    match &shared().paused {
        Some(paused) => json!({
            "paused": true,
            "pause": paused.number,
            "chunk": paused.chunk,
            "line": paused.line,
            "reason": paused.reason,
            "problem": paused.problem,
        }),
        None => json!({ "paused": false, "attached": active() }),
    }
}

fn detach() -> Value {
    ACTIVE.store(false, Ordering::Relaxed);
    let mut guard = shared();
    guard.breakpoints.clear();
    guard.errors = Errors::None;
    guard.step = Step::Run;

    if guard.paused.take().is_some() {
        guard.resume = true;
    }

    WAKE.notify_all();

    json!({})
}

pub fn handle(request: &Value) -> Value {
    match request["command"].as_str().unwrap_or_default() {
        "attach" => {
            ACTIVE.store(true, Ordering::Relaxed);
            json!({})
        }
        "detach" => detach(),
        "record" => start_recording(request),
        "recording" => recording(),
        "stopRecording" => stop_recording(),
        "breakpoints" => set_breakpoints(request),
        "exceptions" => {
            shared().errors = Errors::parse(&request["filters"]);
            json!({})
        }
        "state" => state(),
        "pause" => {
            shared().step = Step::Pause;
            json!({})
        }
        "continue" => resume(|_| Step::Run),
        "next" => resume(Step::Over),
        "stepIn" => resume(|_| Step::Into),
        "stepOut" => resume(Step::Out),
        "stack" | "scopes" | "variables" | "evaluate" | "set" => forward(request),
        other => json!({ "error": format!("unknown debugger command {other}") }),
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');

    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(control)))
            }
            other => out.push(other),
        }
    }

    out.push('"');
    out
}
