use core::ffi::{CStr, c_char, c_int, c_void};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use super::api::{self as lua, LuaDebug};
use super::handle::Lua;

const ID_SIZE: usize = 60;
const IDLE_RESUME: Duration = Duration::from_secs(300);
const REPLY_WAIT: Duration = Duration::from_secs(5);
const MAX_CHILDREN: usize = 200;
const MAX_TEXT: usize = 200;
const MAX_STEPS: usize = 1 << 19;
const MAX_PREVIEWED: usize = 8;
const MAX_FRAMES: c_int = 64;
const TFUNCTION: c_int = 6;
const NAMED_CHUNK: u8 = b'=';
const TEMPORARY: u8 = b'(';
pub(crate) const HIDDEN: &str = "hidden";

/// A `lua_Debug` record. Only [`Lua::frame`] and a debug hook hand one out, so `i_ci` always
/// points at a live call frame when [`Lua::frame_info`] or [`Lua::get_local`] reads it.
#[repr(C)]
pub struct DebugRecord {
    event: c_int,
    name: *const c_char,
    namewhat: *const c_char,
    what: *const c_char,
    source: *const c_char,
    srclen: usize,
    currentline: c_int,
    linedefined: c_int,
    lastlinedefined: c_int,
    nups: u8,
    nparams: u8,
    isvararg: c_char,
    extraargs: u8,
    istailcall: c_char,
    ftransfer: c_int,
    ntransfer: c_int,
    short_src: [c_char; ID_SIZE],
    i_ci: *mut c_void,
}

impl DebugRecord {
    /// # Safety
    ///
    /// The record has no call frame; pass it only to `lua_getstack`.
    pub(crate) unsafe fn empty() -> DebugRecord {
        unsafe { core::mem::zeroed() }
    }

    /// # Safety
    ///
    /// `debug` must be null or the record Lua passed to the running hook.
    pub unsafe fn from_hook<'a>(debug: *mut LuaDebug) -> Option<&'a mut DebugRecord> {
        unsafe { debug.cast::<DebugRecord>().as_mut() }
    }

    pub(crate) fn raw(&mut self) -> *mut LuaDebug {
        (self as *mut DebugRecord).cast()
    }

    pub(crate) fn as_raw(&self) -> *const LuaDebug {
        (self as *const DebugRecord).cast()
    }

    pub fn event(&self) -> c_int {
        self.event
    }

    pub(crate) fn source_pointer(&self) -> *const c_char {
        self.source
    }

    pub(crate) fn name_pointer(&self) -> *const c_char {
        self.name
    }

    pub(crate) fn line_defined(&self) -> c_int {
        self.linedefined
    }

    pub(crate) fn short_source(&self) -> String {
        text_of(self.short_src.as_ptr())
    }

    pub(crate) fn current_line(&self) -> c_int {
        self.currentline
    }

    pub(crate) fn last_line_defined(&self) -> c_int {
        self.lastlinedefined
    }
}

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

struct Paused {
    number: u64,
    chunk: String,
    line: c_int,
    depth: usize,
    reason: &'static str,
    universe: usize,
}

struct Shared {
    breakpoints: HashMap<String, BTreeSet<c_int>>,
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
    storage: Vec<Value>,
    changes: Option<u64>,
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

pub(crate) fn text_of(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }

    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn chunk_of(record: &DebugRecord) -> Option<String> {
    if record.source.is_null() {
        return None;
    }

    let source = unsafe { CStr::from_ptr(record.source) }.to_bytes();
    let (first, rest) = source.split_first()?;

    (*first == NAMED_CHUNK).then(|| String::from_utf8_lossy(rest).into_owned())
}

pub(crate) fn stack_depth(lua: &Lua) -> usize {
    let mut depth = 0;

    while lua.frame(depth).is_some() {
        depth += 1;
    }

    depth as usize
}

fn universe_of(lua: &Lua) -> usize {
    let mut user: *mut c_void = core::ptr::null_mut();
    unsafe { lua::lua_getallocf(lua.as_ptr(), &mut user) };

    user as usize
}

fn pause_reason(
    shared: &Shared,
    chunk: &str,
    line: c_int,
    universe: usize,
    depth: impl Fn() -> usize,
) -> Option<&'static str> {
    if shared
        .breakpoints
        .get(chunk)
        .is_some_and(|lines| lines.contains(&line))
    {
        return Some("breakpoint");
    }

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

pub fn on_line(lua: &mut Lua, record: &mut DebugRecord) {
    if !lua.frame_info(record, c"Sl") {
        return;
    }

    let Some(chunk) = chunk_of(record) else {
        return;
    };

    let line = record.currentline;

    if record_line(lua, &chunk, line) {
        return;
    }

    let mut guard = shared();

    let universe = universe_of(lua);

    let Some(reason) = pause_reason(&guard, &chunk, line, universe, || stack_depth(lua)) else {
        return;
    };

    let depth = stack_depth(lua);
    guard.pauses += 1;
    guard.paused = Some(Paused {
        number: guard.pauses,
        chunk,
        line,
        depth,
        reason,
        universe,
    });
    guard.step = Step::Run;
    guard.resume = false;
    WAKE.notify_all();
    wait_while_paused(lua, guard);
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
            lua::TNUMBER => value,
            lua::TSTRING => {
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

    let Some(record) = lua.frame(0) else {
        return found;
    };

    for slot in 1..=MAX_CHILDREN as c_int {
        let Some(name) = lua.get_local(&record, slot) else {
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
        && let Some(mut record) = lua.frame(level)
    {
        if lua.frame_info(&mut record, c"Snl") {
            let line = u32::try_from(record.currentline).unwrap_or_default();
            frames.push([texts.id(frame_name(&record)), line]);
        }

        level += 1;
    }

    frames
}

impl Recorder {
    fn note_run(&mut self) -> usize {
        let run = crate::host::activity::current().unwrap_or_default();

        if self.runs.last() != Some(&run) {
            self.runs.push(run);
        }

        self.runs.len() - 1
    }

    fn note_storage(&mut self) -> usize {
        let changes = crate::plugins::storage::changes();

        if self.changes != Some(changes) {
            self.changes = Some(changes);
            let state: Vec<Value> = crate::host::api::stored(&self.chunk)
                .into_iter()
                .map(|(key, value)| json!({ "key": key, "value": shortened(&value.to_string()) }))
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
        storage: Vec::new(),
        changes: None,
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
        }),
        None => json!({ "recording": false }),
    }
}

fn stop_recording() -> Value {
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
        other => json!({ "error": format!("unknown debugger command {other}") }),
    };

    lua.set_top(top);

    reply
}

fn frame_name(record: &DebugRecord) -> String {
    let name = text_of(record.name);

    if !name.is_empty() {
        return name;
    }

    if text_of(record.what) == "main" {
        return "main chunk".into();
    }

    format!("function at line {}", record.linedefined)
}

fn stack(lua: &mut Lua) -> Value {
    let mut frames = Vec::new();
    let mut level = 0;

    while level < MAX_FRAMES
        && let Some(mut record) = lua.frame(level)
    {
        if lua.frame_info(&mut record, c"Snl") {
            frames.push(json!({
                "id": level,
                "name": frame_name(&record),
                "chunk": chunk_of(&record),
                "line": record.currentline,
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
    let Some(mut record) = lua.frame(level) else {
        return false;
    };

    lua.frame_info(&mut record, c"f")
}

fn push_holder(lua: &mut Lua, holders: &[Holder], index: usize) -> bool {
    match holders.get(index) {
        Some(Holder::Local(level, slot)) => lua
            .frame(*level)
            .is_some_and(|record| lua.get_local(&record, *slot).is_some()),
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
        lua::TNIL => ("nil".into(), "nil"),
        lua::TBOOLEAN => (lua.to_bool(index).to_string(), "boolean"),
        lua::TNUMBER if lua.is_integer(index) => (lua.to_integer(index).to_string(), "number"),
        lua::TNUMBER => (lua.to_number(index).to_string(), "number"),
        lua::TSTRING => {
            let text = lua.text(index).unwrap_or_default();
            (quoted(&shortened(&text)), "string")
        }
        lua::TTABLE => {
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
        TFUNCTION => ("function".into(), "function"),
        _ => (shortened(&lua.display(index)), "userdata"),
    }
}

/// A value as the debugger shows it, on one line.
pub(crate) fn described(lua: &mut Lua, index: c_int) -> String {
    describe(lua, index).0
}

/// The chunk and line where the Lua function at `index` was written.
pub(crate) fn defined_at(lua: &mut Lua, index: c_int) -> Option<(String, usize)> {
    if !lua.is_function(index) {
        return None;
    }

    let mut record = unsafe { DebugRecord::empty() };
    lua.push_value(index);
    let known = unsafe { lua::lua_getinfo(lua.as_ptr(), c">S".as_ptr(), record.raw()) != 0 };
    let line = usize::try_from(record.linedefined).ok()?;

    known
        .then(|| chunk_of(&record))
        .flatten()
        .map(|chunk| (chunk, line))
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

    let Some(record) = lua.frame(level) else {
        return found;
    };

    if upvalues && !push_frame_function(lua, level) {
        return found;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            lua.get_upvalue(-1, slot)
        } else {
            lua.get_local(&record, slot)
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
            lua::TNUMBER if lua.is_integer(-2) => Some(Key::Integer(lua.to_integer(-2))),
            lua::TSTRING => lua.bytes(-2).map(|bytes| Key::Text(bytes.to_vec())),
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
    let Some(record) = lua.frame(level) else {
        return;
    };

    if upvalues && !push_frame_function(lua, level) {
        return;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            lua.get_upvalue(-1, slot)
        } else {
            lua.get_local(&record, slot)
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
        if lua.load(code.as_bytes(), c"=debugger", c"t") == lua::OK {
            return Ok(());
        }

        lua.pop(1);
    }

    Err(format!("Failed to compile {expression}"))
}

fn evaluate(lua: &mut Lua, shared: &mut Shared, frame: c_int, expression: &str) -> Value {
    if let Err(error) = load_expression(lua, expression) {
        return json!({ "error": error });
    }

    let function = lua.top();
    lua.new_table();
    let environment = lua.top();

    copy_scope(lua, environment, frame, true);
    copy_scope(lua, environment, frame, false);
    lua.new_table();
    lua.raw_get_index(lua::REGISTRYINDEX, lua::RIDX_GLOBALS);
    lua.set_field(-2, "__index");
    lua.set_metatable(environment);
    lua.set_upvalue(function, 1);

    if lua.pcall(0, 1) != lua::OK {
        let message = lua.text(-1).unwrap_or_default();
        return json!({ "error": message });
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

    let lines: BTreeSet<c_int> = request["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .filter_map(|line| c_int::try_from(line).ok())
        .collect();
    let reply = json!({ "lines": lines.iter().collect::<Vec<_>>() });
    let mut guard = shared();

    if lines.is_empty() {
        guard.breakpoints.remove(chunk);
    } else {
        guard.breakpoints.insert(chunk.to_owned(), lines);
    }

    reply
}

fn state() -> Value {
    match &shared().paused {
        Some(paused) => json!({
            "paused": true,
            "pause": paused.number,
            "chunk": paused.chunk,
            "line": paused.line,
            "reason": paused.reason,
        }),
        None => json!({ "paused": false, "attached": active() }),
    }
}

fn detach() -> Value {
    ACTIVE.store(false, Ordering::Relaxed);
    let mut guard = shared();
    guard.breakpoints.clear();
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
        "state" => state(),
        "pause" => {
            shared().step = Step::Pause;
            json!({})
        }
        "continue" => resume(|_| Step::Run),
        "next" => resume(Step::Over),
        "stepIn" => resume(|_| Step::Into),
        "stepOut" => resume(Step::Out),
        "stack" | "scopes" | "variables" | "evaluate" => forward(request),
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
