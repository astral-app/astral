use core::ffi::{CStr, c_char, c_int, c_void};
use std::ffi::CString;

use crate::api::{self as lua, LuaDebug, LuaState};
use crate::debugger::DebugRecord;
use crate::error_trace::{HotLines, describe};
use crate::handle::Lua;
use crate::host::freeze::{held, thread_cpu_time};
use crate::host::install::prelude;
use crate::support::bridge::{AstralRustString, bytes};

fn hash_seed(address: usize) -> core::ffi::c_uint {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0);

    nanos ^ (address as u64 ^ (address as u64 >> 32)) as core::ffi::c_uint
}

const BUDGET_MESSAGE: &CStr = c"astral: plugin exceeded its instruction budget";
const TASK_SLICE: std::time::Duration = std::time::Duration::from_millis(8);
/// How long a callback may hold up a frame that Discord is drawing.
const DRAW_SLICE: std::time::Duration = std::time::Duration::from_millis(2);
/// Callbacks that draw look at the clock this many times as often, since a few calls into
/// native code already fill their time.
const DRAW_CHECKS: c_int = 10;
const TASK_RESERVE_DIVISOR: c_int = 4;

#[repr(C)]
pub struct Sandbox {
    state: *mut LuaState,
    used: usize,
    memory_limit: usize,
    budget_slices: c_int,
    slice_instructions: c_int,
    remaining: c_int,
    call_started: std::time::Instant,
    cpu_started: Option<std::time::Duration>,
    is_drawing: bool,
    hot_lines: HotLines,
    trace: Option<String>,
}

unsafe extern "C" fn allocate(
    user: *mut c_void,
    pointer: *mut c_void,
    old: usize,
    size: usize,
) -> *mut c_void {
    let sandbox = unsafe { &mut *user.cast::<Sandbox>() };
    let previous = if pointer.is_null() { 0 } else { old };

    if size == 0 {
        sandbox.used -= previous;
        unsafe { libc::free(pointer) };
        return core::ptr::null_mut();
    }

    if sandbox.used - previous + size > sandbox.memory_limit {
        return core::ptr::null_mut();
    }

    let grown = unsafe { libc::realloc(pointer, size) };

    if !grown.is_null() {
        sandbox.used = sandbox.used - previous + size;
    }

    grown
}

unsafe extern "C" fn sandbox_hook(state: *mut LuaState, debug: *mut LuaDebug) {
    let mut lua = unsafe { Lua::from_raw(state) };

    if let Some(record) = unsafe { DebugRecord::from_hook(debug) }
        && record.event() == lua::HOOKLINE
    {
        crate::instrument::on_line(&mut lua, record);

        if crate::live_values::watching() {
            crate::live_values::on_line(&mut lua, record);
        }

        if crate::debugger::active() {
            crate::debugger::on_line(&mut lua, record);
        }

        return;
    }

    if crate::instrument::measuring() {
        let heap_bytes = unsafe { lua.allocator_data().cast::<Sandbox>().as_ref() }
            .map_or(0, Sandbox::heap_bytes);
        crate::instrument::on_count(&mut lua, heap_bytes, instrument_clock_ms());
    }

    spend_budget(&mut lua);
}

fn instrument_clock_ms() -> f64 {
    static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

    STARTED
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

pub(crate) fn mark_task(lua: &mut Lua, index: c_int) {
    unsafe { astral_pluto_capi::mark_task(lua.as_ptr().cast(), index) };
}

fn is_task(state: *mut LuaState) -> bool {
    unsafe { astral_pluto_capi::can_preempt(state.cast()) }
}

fn limit_memory(state: *mut LuaState, bytes: usize) {
    unsafe { astral_pluto_capi::set_memory_limit(state.cast(), bytes) };
}

fn measure_libraries(state: *mut LuaState) {
    unsafe { lua::lua_gc(state, lua::GCCOLLECT) };
}

impl Sandbox {
    fn heap_bytes(&self) -> usize {
        self.used + unsafe { astral_pluto_capi::memory(self.state.cast()) }
    }
}

fn slice_spent(sandbox: &Sandbox) -> bool {
    if sandbox.is_drawing {
        return sandbox.remaining > 0 && has_run_for(sandbox, DRAW_SLICE);
    }

    sandbox.remaining <= sandbox.budget() / TASK_RESERVE_DIVISOR
        || sandbox.call_started.elapsed() >= TASK_SLICE
}

/// Leaves out the time the system gave to other threads.
fn has_run_for(sandbox: &Sandbox, limit: std::time::Duration) -> bool {
    let elapsed = sandbox.call_started.elapsed();

    elapsed >= limit && held(elapsed, sandbox.cpu_started, thread_cpu_time()) >= limit
}

fn spend_budget(lua: &mut Lua) {
    let Some(sandbox) = (unsafe { lua.allocator_data().cast::<Sandbox>().as_mut() }) else {
        return;
    };

    sandbox.remaining -= sandbox.instructions_between_checks();

    if let Some(place) = unsafe { astral_pluto_capi::running_place(lua.as_ptr().cast()) } {
        sandbox.hot_lines.count(place);
    }

    if slice_spent(sandbox) && is_task(lua.as_ptr()) {
        unsafe { lua::lua_yieldk(lua.as_ptr(), 0, 0, core::ptr::null()) };
        return;
    }

    if sandbox.remaining <= 0 {
        unsafe { lua::luaL_error(lua.as_ptr(), BUDGET_MESSAGE.as_ptr()) };
    }
}

pub const PLUTO_LIBRARIES: [(&str, lua::CFunction); 10] = [
    ("base64", crate::codecs::open_base64),
    ("base32", crate::codecs::open_base32),
    ("base58", crate::codecs::open_base58),
    ("crypto", crate::codecs::crypto::open_crypto),
    ("url", crate::codecs::url::open_url),
    ("xml", crate::codecs::xml::open_xml),
    ("bigint", crate::codecs::bigint::open_bigint),
    ("buffer", crate::codecs::buffer::open_buffer),
    ("canvas", crate::codecs::canvas::open_canvas),
    ("debug", lua::luaopen_debug),
];

pub fn is_pluto_library(name: &str) -> bool {
    PLUTO_LIBRARIES.iter().any(|(library, _)| *library == name)
}

unsafe extern "C" fn open_pluto_library_on_use(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    let wanted = lua
        .bytes(2)
        .and_then(|name| core::str::from_utf8(name).ok());
    let library =
        wanted.and_then(|name| PLUTO_LIBRARIES.iter().find(|(library, _)| *library == name));

    match library {
        Some((name, open)) => {
            let name = std::ffi::CString::new(*name).unwrap_or_default();
            lua.require_library(&name, *open);
        }
        None => lua.push_nil(),
    }

    1
}

/// Opens each Pluto library the first time a plugin reads its global, so plugins that never use one skip its cost.
fn open_pluto_libraries_on_use(lua: &mut Lua) {
    lua.raw_get_index(lua::REGISTRYINDEX, lua::RIDX_GLOBALS);
    lua.new_table();
    lua.push_function(open_pluto_library_on_use);
    lua.set_field(-2, "__index");
    lua.set_metatable(-2);
    lua.pop(1);
}

fn open_safe_libraries(lua: &mut Lua) {
    let libraries: [(&str, lua::CFunction); 6] = [
        ("_G", lua::luaopen_base),
        ("table", lua::luaopen_table),
        ("string", lua::luaopen_string),
        ("math", lua::luaopen_math),
        ("utf8", lua::luaopen_utf8),
        ("coroutine", lua::luaopen_coroutine),
    ];

    for (name, open) in libraries {
        let name = std::ffi::CString::new(name).unwrap_or_default();

        lua.require_library(&name, open);
        lua.pop(1);
    }

    open_pluto_libraries_on_use(lua);

    for name in [
        c"dofile",
        c"loadfile",
        c"load",
        c"require",
        c"collectgarbage",
    ] {
        lua.push_nil();
        lua.set_global(name);
    }
}

fn pop_error(lua: &mut Lua) -> Vec<u8> {
    let message = lua
        .bytes(-1)
        .map_or_else(|| b"unknown error".to_vec(), <[u8]>::to_vec);
    lua.pop(1);

    message
}

/// How a call that may be paused went.
#[derive(Debug, PartialEq, Eq)]
pub enum Ran {
    Finished,
    /// The rest of the call is on top of the stack.
    Paused,
    Failed(Vec<u8>),
}

impl Ran {
    fn error(self) -> Option<Vec<u8>> {
        match self {
            Ran::Failed(message) => Some(message),
            Ran::Finished | Ran::Paused => None,
        }
    }
}

impl Sandbox {
    /// About how many instructions the last call ran, counted in slices.
    pub fn spent(&self) -> i64 {
        i64::from(self.budget() - self.remaining)
    }

    fn budget(&self) -> c_int {
        self.budget_slices.saturating_mul(self.slice_instructions)
    }

    fn instructions_between_checks(&self) -> c_int {
        if self.is_drawing {
            (self.slice_instructions / DRAW_CHECKS).max(1)
        } else {
            self.slice_instructions
        }
    }

    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call.
    pub unsafe fn load(&mut self, source: &[u8], chunk: &[u8], mode: &[u8]) -> Option<Vec<u8>> {
        if self.state.is_null() {
            return Some(b"out of memory".to_vec());
        }

        let mut lua = unsafe { Lua::from_raw(self.state) };
        let mut name = b"=".to_vec();
        name.extend_from_slice(chunk);
        let name = CString::new(name).unwrap_or_default();
        let mode = CStr::from_bytes_until_nul(mode).unwrap_or_default();

        if lua.load(source, &name, mode) != lua::OK {
            return Some(pop_error(&mut lua));
        }

        None
    }

    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call.
    pub unsafe fn load_prelude(&mut self) -> Option<Vec<u8>> {
        if self.state.is_null() {
            return Some(b"out of memory".to_vec());
        }

        let Some(prelude) = prelude() else {
            return Some(b"the prelude does not compile".to_vec());
        };

        unsafe { astral_pluto_capi::load_shared(self.state.cast(), prelude) };

        None
    }

    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call.
    pub unsafe fn load_source(&mut self, source: &[u8], chunk: &[u8]) -> Option<Vec<u8>> {
        if self.state.is_null() {
            return Some(b"out of memory".to_vec());
        }

        let mut lua = unsafe { Lua::from_raw(self.state) };
        let mut name = b"=".to_vec();
        name.extend_from_slice(chunk);
        let name = CString::new(name).unwrap_or_default();

        if crate::plugins::bytecode_cache::load_source(&mut lua, source, &name) != lua::OK {
            return Some(pop_error(&mut lua));
        }

        None
    }

    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call, and must
    /// hold a function and its `arguments` on the stack.
    pub unsafe fn call(&mut self, arguments: c_int, results: c_int) -> Option<Vec<u8>> {
        self.remaining = self.budget();
        self.run(|lua| lua.pcall(arguments, results)).error()
    }

    /// Calls a function while Discord draws, which pauses once it has held up the frame too long.
    ///
    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call, and must
    /// hold a function and its `arguments` on the stack.
    pub unsafe fn draw(&mut self, arguments: c_int, results: c_int) -> Ran {
        self.remaining = self.budget();
        self.run_drawing(|lua| unsafe {
            astral_pluto_capi::call_pausable(lua.as_ptr().cast(), arguments, results)
        })
    }

    /// Goes on with a paused call, for as long as `draw` lets one run. `remaining` is what the
    /// call had left of its budget.
    ///
    /// # Safety
    ///
    /// The sandbox's state must not be in use elsewhere for the duration of the call, and must
    /// hold the rest of a paused call on top of the stack.
    pub unsafe fn resume(&mut self, results: c_int, remaining: c_int) -> Ran {
        self.remaining = remaining;
        self.run_drawing(|lua| unsafe {
            astral_pluto_capi::resume_paused(lua.as_ptr().cast(), results)
        })
    }

    /// What the last call left of its budget.
    pub fn remaining(&self) -> c_int {
        self.remaining
    }

    fn run_drawing(&mut self, work: impl FnOnce(&mut Lua) -> c_int) -> Ran {
        self.is_drawing = true;
        self.cpu_started = thread_cpu_time();
        let ran = self.run(work);
        self.is_drawing = false;

        ran
    }

    fn run(&mut self, work: impl FnOnce(&mut Lua) -> c_int) -> Ran {
        if self.state.is_null() {
            return Ran::Failed(b"out of memory".to_vec());
        }

        let mut lua = unsafe { Lua::from_raw(self.state) };
        self.call_started = std::time::Instant::now();
        self.hot_lines.clear();
        self.trace = None;

        let mask = lua::MASKCOUNT
            | if crate::debugger::active()
                || crate::instrument::measuring()
                || crate::live_values::watching()
            {
                lua::MASKLINE
            } else {
                0
            };
        lua.set_hook(Some(sandbox_hook), mask, self.instructions_between_checks());
        let status = work(&mut lua);
        lua.set_hook(None, 0, 0);

        match status {
            lua::OK => return Ran::Finished,
            astral_pluto_capi::PAUSED => return Ran::Paused,
            _ => {}
        }

        let trace = unsafe { astral_pluto_capi::take_trace(lua.as_ptr().cast()) };
        let message = pop_error(&mut lua);
        let ran_out = message.ends_with(BUDGET_MESSAGE.to_bytes());
        self.trace = trace.map(|trace| describe(&trace, ran_out.then_some(&self.hot_lines)));

        Ran::Failed(message)
    }

    /// Where the last call failed and with what variables, without their values.
    pub fn take_trace(&mut self) -> Option<String> {
        self.trace.take()
    }
}

fn outcome(error: Option<Vec<u8>>) -> AstralRustString {
    error.map_or(
        AstralRustString {
            bytes: core::ptr::null_mut(),
            length: 0,
        },
        AstralRustString::new,
    )
}

unsafe fn new_state(sandbox: *mut Sandbox) -> *mut LuaState {
    match prelude() {
        Some(prelude) => {
            astral_pluto_capi::new_sharing_state(prelude, allocate, sandbox.cast()).cast()
        }
        None => unsafe { lua::lua_newstate(allocate, sandbox.cast(), hash_seed(sandbox as usize)) },
    }
}

pub fn astral_lua_sandbox_new(
    memory: usize,
    budget_slices: c_int,
    slice_instructions: c_int,
) -> *mut Sandbox {
    let sandbox = Box::into_raw(Box::new(Sandbox {
        state: core::ptr::null_mut(),
        used: 0,
        memory_limit: memory,
        budget_slices,
        slice_instructions,
        remaining: 0,
        call_started: std::time::Instant::now(),
        cpu_started: None,
        is_drawing: false,
        hot_lines: HotLines::default(),
        trace: None,
    }));

    unsafe {
        let state = new_state(sandbox);
        (*sandbox).state = state;

        if !state.is_null() {
            limit_memory(state, memory);
            lua::lua_gc(state, lua::GCGEN);
            open_safe_libraries(&mut Lua::from_raw(state));
            measure_libraries(state);
        }
    }

    sandbox
}

pub unsafe fn astral_lua_sandbox_free(sandbox: *mut Sandbox) {
    if sandbox.is_null() {
        return;
    }

    unsafe {
        if !(*sandbox).state.is_null() {
            lua::lua_close((*sandbox).state);
        }

        drop(Box::from_raw(sandbox));
    }
}

pub unsafe fn astral_lua_sandbox_state(sandbox: *const Sandbox) -> *mut LuaState {
    unsafe { sandbox.as_ref() }.map_or(core::ptr::null_mut(), |sandbox| sandbox.state)
}

pub unsafe fn astral_lua_sandbox_memory(sandbox: *const Sandbox) -> usize {
    unsafe { sandbox.as_ref() }.map_or(0, Sandbox::heap_bytes)
}

pub unsafe fn astral_lua_sandbox_load(
    sandbox: *mut Sandbox,
    source: *const c_char,
    length: usize,
    chunk: *const c_char,
    chunk_length: usize,
    bytecode: c_int,
) -> AstralRustString {
    let Some(sandbox) = (unsafe { sandbox.as_mut() }) else {
        return outcome(Some(b"out of memory".to_vec()));
    };

    let mode: &[u8] = if bytecode != 0 { b"b\0" } else { b"t\0" };

    outcome(unsafe { sandbox.load(bytes(source, length), bytes(chunk, chunk_length), mode) })
}

pub unsafe fn astral_lua_sandbox_call(
    sandbox: *mut Sandbox,
    arguments: c_int,
    results: c_int,
) -> AstralRustString {
    let Some(sandbox) = (unsafe { sandbox.as_mut() }) else {
        return outcome(Some(b"out of memory".to_vec()));
    };

    outcome(unsafe { sandbox.call(arguments, results) })
}
