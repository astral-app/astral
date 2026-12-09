use core::ffi::{CStr, c_char, c_int, c_void};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use super::api::{self as lua, LuaDebug, LuaState};

const ID_SIZE: usize = 60;
const IDLE_RESUME: Duration = Duration::from_secs(300);
const REPLY_WAIT: Duration = Duration::from_secs(5);
const MAX_CHILDREN: usize = 200;
const MAX_TEXT: usize = 200;
const MAX_FRAMES: c_int = 64;
const TFUNCTION: c_int = 6;
const NAMED_CHUNK: u8 = b'=';
const TEMPORARY: u8 = b'(';

#[repr(C)]
struct Record {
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

impl Record {
    fn empty() -> Record {
        unsafe { core::mem::zeroed() }
    }

    fn raw(&mut self) -> *mut LuaDebug {
        (self as *mut Record).cast()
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
    })
});

static WAKE: Condvar = Condvar::new();

fn shared() -> MutexGuard<'static, Shared> {
    SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn text_of(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }

    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

fn chunk_of(record: &Record) -> Option<String> {
    if record.source.is_null() {
        return None;
    }

    let source = unsafe { CStr::from_ptr(record.source) }.to_bytes();
    let (first, rest) = source.split_first()?;

    (*first == NAMED_CHUNK).then(|| String::from_utf8_lossy(rest).into_owned())
}

unsafe fn stack_depth(state: *mut LuaState) -> usize {
    let mut record = Record::empty();
    let mut depth = 0;

    while unsafe { lua::lua_getstack(state, depth, record.raw()) } != 0 {
        depth += 1;
    }

    depth as usize
}

fn pause_reason(
    shared: &Shared,
    chunk: &str,
    line: c_int,
    depth: impl Fn() -> usize,
) -> Option<&'static str> {
    if shared
        .breakpoints
        .get(chunk)
        .is_some_and(|lines| lines.contains(&line))
    {
        return Some("breakpoint");
    }

    match shared.step {
        Step::Run => None,
        Step::Pause => Some("pause"),
        Step::Into => Some("step"),
        Step::Over(at) => (depth() <= at).then_some("step"),
        Step::Out(at) => (depth() < at).then_some("step"),
    }
}

pub unsafe fn on_line(state: *mut LuaState, debug: *mut LuaDebug) {
    let record = unsafe { &mut *debug.cast::<Record>() };

    if unsafe { lua::lua_getinfo(state, c"Sl".as_ptr(), record.raw()) } == 0 {
        return;
    }

    let Some(chunk) = chunk_of(record) else {
        return;
    };

    let line = record.currentline;
    let mut guard = shared();

    let Some(reason) = pause_reason(&guard, &chunk, line, || unsafe { stack_depth(state) }) else {
        return;
    };

    let depth = unsafe { stack_depth(state) };
    guard.pauses += 1;
    guard.paused = Some(Paused {
        number: guard.pauses,
        chunk,
        line,
        depth,
        reason,
    });
    guard.step = Step::Run;
    guard.resume = false;
    WAKE.notify_all();
    unsafe { wait_while_paused(state, guard) };
}

unsafe fn wait_while_paused(state: *mut LuaState, mut guard: MutexGuard<'static, Shared>) {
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
            unsafe { release_stored(state, &guard.holders) };
            guard.holders.clear();
            guard.paused = None;
            guard.resume = false;
            WAKE.notify_all();
            return;
        }

        if let Some(request) = guard.request.take() {
            let reply = unsafe { answer(state, &mut guard, &request) };
            guard.reply = Some(reply);
            WAKE.notify_all();
        }
    }
}

unsafe fn release_stored(state: *mut LuaState, holders: &[Holder]) {
    for holder in holders {
        if let Holder::Stored(reference) = holder {
            unsafe { lua::release(state, *reference) };
        }
    }
}

fn number(request: &Value, key: &str) -> c_int {
    request[key]
        .as_i64()
        .and_then(|value| c_int::try_from(value).ok())
        .unwrap_or(0)
}

unsafe fn answer(state: *mut LuaState, shared: &mut Shared, request: &Value) -> Value {
    let top = unsafe { lua::lua_gettop(state) };

    let reply = match request["command"].as_str().unwrap_or_default() {
        "stack" => unsafe { stack(state) },
        "scopes" => scopes(shared, number(request, "frame")),
        "variables" => {
            let reference = request["reference"].as_u64().unwrap_or(0) as usize;
            unsafe { variables(state, shared, reference) }
        }
        "evaluate" => unsafe {
            evaluate(
                state,
                shared,
                number(request, "frame"),
                request["expression"].as_str().unwrap_or_default(),
            )
        },
        other => json!({ "error": format!("unknown debugger command {other}") }),
    };

    unsafe { lua::lua_settop(state, top) };

    reply
}

fn frame_name(record: &Record) -> String {
    let name = text_of(record.name);

    if !name.is_empty() {
        return name;
    }

    if text_of(record.what) == "main" {
        return "main chunk".into();
    }

    format!("function at line {}", record.linedefined)
}

unsafe fn stack(state: *mut LuaState) -> Value {
    let mut frames = Vec::new();
    let mut record = Record::empty();
    let mut level = 0;

    while level < MAX_FRAMES && unsafe { lua::lua_getstack(state, level, record.raw()) } != 0 {
        if unsafe { lua::lua_getinfo(state, c"Snl".as_ptr(), record.raw()) } != 0 {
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

unsafe fn frame_record(state: *mut LuaState, level: c_int) -> Option<Record> {
    let mut record = Record::empty();

    (unsafe { lua::lua_getstack(state, level, record.raw()) } != 0).then_some(record)
}

unsafe fn push_frame_function(state: *mut LuaState, level: c_int) -> bool {
    let Some(mut record) = (unsafe { frame_record(state, level) }) else {
        return false;
    };

    unsafe { lua::lua_getinfo(state, c"f".as_ptr(), record.raw()) != 0 }
}

unsafe fn push_holder(state: *mut LuaState, holders: &[Holder], index: usize) -> bool {
    match holders.get(index) {
        Some(Holder::Local(level, slot)) => unsafe {
            frame_record(state, *level).is_some_and(|record| {
                !lua::lua_getlocal(state, (&raw const record).cast(), *slot).is_null()
            })
        },
        Some(Holder::Upvalue(level, slot)) => unsafe {
            if !push_frame_function(state, *level) {
                return false;
            }

            let found = !lua::lua_getupvalue(state, -1, *slot).is_null();

            if found {
                lua::remove(state, -2);
            } else {
                lua::pop(state, 1);
            }

            found
        },
        Some(Holder::Stored(reference)) => unsafe {
            lua::push_reference(state, *reference);
            true
        },
        Some(Holder::Field(parent, key)) => unsafe {
            if !push_holder(state, holders, *parent) {
                return false;
            }

            if !lua::is_table(state, -1) {
                lua::pop(state, 1);
                return false;
            }

            match key {
                Key::Integer(value) => lua::lua_pushinteger(state, *value),
                Key::Text(text) => lua::push_bytes(state, text),
            }

            lua::lua_rawget(state, -2);
            lua::remove(state, -2);
            true
        },
        _ => false,
    }
}

fn shortened(text: &str) -> String {
    if text.chars().count() <= MAX_TEXT {
        return text.to_owned();
    }

    format!("{}…", text.chars().take(MAX_TEXT).collect::<String>())
}

unsafe fn describe(state: *mut LuaState, index: c_int) -> (String, &'static str) {
    let index = unsafe { lua::lua_absindex(state, index) };

    match unsafe { lua::lua_type(state, index) } {
        lua::TNIL => ("nil".into(), "nil"),
        lua::TBOOLEAN => (
            (unsafe { lua::lua_toboolean(state, index) } != 0).to_string(),
            "boolean",
        ),
        lua::TNUMBER if unsafe { lua::lua_isinteger(state, index) } != 0 => (
            unsafe { lua::to_integer(state, index) }.to_string(),
            "number",
        ),
        lua::TNUMBER => (
            unsafe { lua::to_number(state, index) }.to_string(),
            "number",
        ),
        lua::TSTRING => {
            let bytes = unsafe { lua::to_bytes(state, index) }.unwrap_or_default();
            (
                format!("{:?}", shortened(&String::from_utf8_lossy(bytes))),
                "string",
            )
        }
        lua::TTABLE => {
            let length = unsafe { lua::lua_rawlen(state, index) };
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
        _ => {
            let mut length = 0;
            let pointer = unsafe { lua::luaL_tolstring(state, index, &mut length) };

            let shown = if pointer.is_null() {
                String::new()
            } else {
                String::from_utf8_lossy(unsafe {
                    core::slice::from_raw_parts(pointer.cast::<u8>(), length)
                })
                .into_owned()
            };

            unsafe { lua::pop(state, 1) };
            (shortened(&shown), "userdata")
        }
    }
}

unsafe fn variable(
    state: *mut LuaState,
    shared: &mut Shared,
    name: &str,
    holder: Option<Holder>,
) -> Value {
    let (value, kind) = unsafe { describe(state, -1) };

    let reference = match holder {
        Some(holder) if kind == "table" => register(shared, holder),
        _ => 0,
    };

    json!({ "name": name, "value": value, "type": kind, "reference": reference })
}

unsafe fn scope_variables(
    state: *mut LuaState,
    shared: &mut Shared,
    level: c_int,
    upvalues: bool,
) -> Vec<Value> {
    let mut found = Vec::new();

    let Some(record) = (unsafe { frame_record(state, level) }) else {
        return found;
    };

    if upvalues && !unsafe { push_frame_function(state, level) } {
        return found;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            unsafe { lua::lua_getupvalue(state, -1, slot) }
        } else {
            unsafe { lua::lua_getlocal(state, (&raw const record).cast(), slot) }
        };

        if name.is_null() {
            break;
        }

        let name = text_of(name);

        if !name.as_bytes().starts_with(&[TEMPORARY]) {
            let holder = if upvalues {
                Holder::Upvalue(level, slot)
            } else {
                Holder::Local(level, slot)
            };

            found.push(unsafe { variable(state, shared, &name, Some(holder)) });
        }

        unsafe { lua::pop(state, 1) };
    }

    found
}

unsafe fn table_variables(state: *mut LuaState, shared: &mut Shared, parent: usize) -> Vec<Value> {
    let mut found = Vec::new();

    if !unsafe { push_holder(state, &shared.holders.clone(), parent) }
        || !unsafe { lua::is_table(state, -1) }
    {
        return found;
    }

    let table = unsafe { lua::lua_gettop(state) };
    unsafe { lua::lua_pushnil(state) };

    while found.len() < MAX_CHILDREN && unsafe { lua::lua_next(state, table) } != 0 {
        let key = match unsafe { lua::lua_type(state, -2) } {
            lua::TNUMBER if unsafe { lua::lua_isinteger(state, -2) } != 0 => {
                Some(Key::Integer(unsafe { lua::to_integer(state, -2) }))
            }
            lua::TSTRING => {
                unsafe { lua::to_bytes(state, -2) }.map(|bytes| Key::Text(bytes.to_vec()))
            }
            _ => None,
        };

        let name = match &key {
            Some(Key::Integer(value)) => format!("[{value}]"),
            Some(Key::Text(text)) => String::from_utf8_lossy(text).into_owned(),
            None => format!("[{}]", unsafe { describe(state, -2) }.0),
        };

        let holder = key.map(|key| Holder::Field(parent, key));
        found.push(unsafe { variable(state, shared, &name, holder) });
        unsafe { lua::pop(state, 1) };
    }

    found
}

unsafe fn variables(state: *mut LuaState, shared: &mut Shared, reference: usize) -> Value {
    let Some(holder) = reference
        .checked_sub(1)
        .and_then(|index| shared.holders.get(index))
        .cloned()
    else {
        return json!({ "error": format!("no variables under reference {reference}") });
    };

    let found = match holder {
        Holder::Locals(level) => unsafe { scope_variables(state, shared, level, false) },
        Holder::Upvalues(level) => unsafe { scope_variables(state, shared, level, true) },
        _ => unsafe { table_variables(state, shared, reference - 1) },
    };

    Value::Array(found)
}

unsafe fn copy_scope(state: *mut LuaState, environment: c_int, level: c_int, upvalues: bool) {
    let Some(record) = (unsafe { frame_record(state, level) }) else {
        return;
    };

    if upvalues && !unsafe { push_frame_function(state, level) } {
        return;
    }

    for slot in 1..=MAX_CHILDREN as c_int {
        let name = if upvalues {
            unsafe { lua::lua_getupvalue(state, -1, slot) }
        } else {
            unsafe { lua::lua_getlocal(state, (&raw const record).cast(), slot) }
        };

        if name.is_null() {
            break;
        }

        let name = text_of(name);

        if name.as_bytes().starts_with(&[TEMPORARY]) || name == "_ENV" {
            unsafe { lua::pop(state, 1) };
        } else {
            unsafe { lua::set_field(state, environment, &name) };
        }
    }

    if upvalues {
        unsafe { lua::pop(state, 1) };
    }
}

unsafe fn load_expression(state: *mut LuaState, expression: &str) -> Result<(), String> {
    for code in [format!("return {expression}"), expression.to_owned()] {
        let loaded = unsafe {
            lua::luaL_loadbufferx(
                state,
                code.as_ptr().cast(),
                code.len(),
                c"=debugger".as_ptr(),
                c"t".as_ptr(),
            )
        };

        if loaded == lua::OK {
            return Ok(());
        }

        unsafe { lua::pop(state, 1) };
    }

    Err(format!("Failed to compile {expression}"))
}

unsafe fn evaluate(
    state: *mut LuaState,
    shared: &mut Shared,
    frame: c_int,
    expression: &str,
) -> Value {
    if let Err(error) = unsafe { load_expression(state, expression) } {
        return json!({ "error": error });
    }

    let function = unsafe { lua::lua_gettop(state) };
    unsafe { lua::new_table(state) };
    let environment = unsafe { lua::lua_gettop(state) };

    unsafe {
        copy_scope(state, environment, frame, true);
        copy_scope(state, environment, frame, false);
        lua::new_table(state);
        lua::lua_rawgeti(state, lua::REGISTRYINDEX, lua::RIDX_GLOBALS);
        lua::set_field(state, -2, "__index");
        lua::lua_setmetatable(state, environment);
        lua::lua_setupvalue(state, function, 1);
    }

    if unsafe { lua::pcall(state, 0, 1) } != lua::OK {
        let message =
            String::from_utf8_lossy(unsafe { lua::to_bytes(state, -1) }.unwrap_or_default())
                .into_owned();
        return json!({ "error": message });
    }

    let (value, kind) = unsafe { describe(state, -1) };

    let reference = if kind == "table" {
        unsafe { lua::lua_pushvalue(state, -1) };
        let stored = unsafe { lua::reference(state) };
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

    let Some(depth) = guard.paused.as_ref().map(|paused| paused.depth) else {
        return json!({ "error": "the plugins are not paused" });
    };

    guard.step = step(depth);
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
