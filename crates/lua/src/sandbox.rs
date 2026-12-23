use core::ffi::{CStr, c_char, c_int, c_void};
use std::ffi::CString;

use crate::api::{self as lua, LuaDebug, LuaState};
use crate::debugger::DebugRecord;
use crate::handle::Lua;
use crate::support::bridge::{AstralRustString, bytes};

fn hash_seed(address: usize) -> core::ffi::c_uint {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0);

    nanos ^ (address as u64 ^ (address as u64 >> 32)) as core::ffi::c_uint
}

const BUDGET_MESSAGE: &CStr = c"astral: plugin exceeded its instruction budget";
#[cfg(not(feature = "rust-vm"))]
const TASK_MARK: usize = 1;
const TASK_SLICE: std::time::Duration = std::time::Duration::from_millis(8);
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

#[cfg(not(feature = "rust-vm"))]
/// # Safety
///
/// `state` must be a live Lua state. Returns the sandbox charged with `bytes` of memory the
/// allocator never sees, or `None` when the state is not a sandbox's or the bytes don't fit.
pub(crate) unsafe fn charge_external(state: *mut LuaState, bytes: usize) -> Option<*mut Sandbox> {
    let mut user = core::ptr::null_mut();
    let allocator = unsafe { lua::lua_getallocf(state, &raw mut user) };

    if !core::ptr::fn_addr_eq(allocator, allocate as lua::Alloc) || user.is_null() {
        return None;
    }

    let sandbox = user.cast::<Sandbox>();
    let charged = unsafe { &mut *sandbox };

    if charged.used + bytes > charged.memory_limit {
        return None;
    }

    charged.used += bytes;
    Some(sandbox)
}

#[cfg(not(feature = "rust-vm"))]
/// # Safety
///
/// `sandbox` must have been returned by `charge_external` for these `bytes` and still be alive.
pub(crate) unsafe fn refund_external(sandbox: *mut Sandbox, bytes: usize) {
    let charged = unsafe { &mut *sandbox };
    charged.used = charged.used.saturating_sub(bytes);
}

unsafe extern "C" fn sandbox_hook(state: *mut LuaState, debug: *mut LuaDebug) {
    let mut lua = unsafe { Lua::from_raw(state) };

    if let Some(record) = unsafe { DebugRecord::from_hook(debug) }
        && record.event() == lua::HOOKLINE
    {
        crate::instrument::on_line(&mut lua, record);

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

#[cfg(not(feature = "rust-vm"))]
pub(crate) fn mark_task(lua: &mut Lua, index: c_int) {
    let thread = unsafe { lua::lua_tothread(lua.as_ptr(), index) };

    if !thread.is_null() {
        unsafe { *lua::extra_space(thread) = TASK_MARK };
    }
}

#[cfg(not(feature = "rust-vm"))]
fn is_task(state: *mut LuaState) -> bool {
    unsafe { lua::lua_isyieldable(state) != 0 && *lua::extra_space(state) == TASK_MARK }
}

#[cfg(feature = "rust-vm")]
pub(crate) fn mark_task(lua: &mut Lua, index: c_int) {
    unsafe { astral_pluto_capi::mark_task(lua.as_ptr().cast(), index) };
}

#[cfg(feature = "rust-vm")]
fn is_task(state: *mut LuaState) -> bool {
    unsafe { astral_pluto_capi::can_preempt(state.cast()) }
}

#[cfg(feature = "rust-vm")]
fn limit_memory(state: *mut LuaState, bytes: usize) {
    unsafe { astral_pluto_capi::set_memory_limit(state.cast(), bytes) };
}

#[cfg(not(feature = "rust-vm"))]
fn limit_memory(_: *mut LuaState, _: usize) {}

#[cfg(feature = "rust-vm")]
fn measure_libraries(state: *mut LuaState) {
    unsafe { lua::lua_gc(state, lua::GCCOLLECT) };
}

#[cfg(not(feature = "rust-vm"))]
fn measure_libraries(_: *mut LuaState) {}

impl Sandbox {
    #[cfg(feature = "rust-vm")]
    fn heap_bytes(&self) -> usize {
        self.used + unsafe { astral_pluto_capi::memory(self.state.cast()) }
    }

    #[cfg(not(feature = "rust-vm"))]
    fn heap_bytes(&self) -> usize {
        self.used
    }
}

fn slice_spent(sandbox: &Sandbox) -> bool {
    sandbox.remaining <= sandbox.budget_slices / TASK_RESERVE_DIVISOR
        || sandbox.call_started.elapsed() >= TASK_SLICE
}

fn spend_budget(lua: &mut Lua) {
    let Some(sandbox) = (unsafe { lua.allocator_data().cast::<Sandbox>().as_mut() }) else {
        return;
    };

    sandbox.remaining -= 1;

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

impl Sandbox {
    /// About how many instructions the last call ran, counted in slices.
    pub fn spent(&self) -> i64 {
        i64::from(self.budget_slices - self.remaining) * i64::from(self.slice_instructions)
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
    /// The sandbox's state must not be in use elsewhere for the duration of the call, and
    /// `bytecode` must come from astral's own compiler, never from a plugin.
    pub unsafe fn load_trusted(&mut self, bytecode: &[u8], chunk: &CStr) -> Option<Vec<u8>> {
        if self.state.is_null() {
            return Some(b"out of memory".to_vec());
        }

        let mut lua = unsafe { Lua::from_raw(self.state) };

        if lua.load_trusted_bytecode(bytecode, chunk) != lua::OK {
            return Some(pop_error(&mut lua));
        }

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
        if self.state.is_null() {
            return Some(b"out of memory".to_vec());
        }

        let mut lua = unsafe { Lua::from_raw(self.state) };
        self.remaining = self.budget_slices;
        self.call_started = std::time::Instant::now();

        let mask = lua::MASKCOUNT
            | if crate::debugger::active() || crate::instrument::measuring() {
                lua::MASKLINE
            } else {
                0
            };
        lua.set_hook(Some(sandbox_hook), mask, self.slice_instructions);
        let status = lua.pcall(arguments, results);
        lua.set_hook(None, 0, 0);

        (status != lua::OK).then(|| pop_error(&mut lua))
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

#[unsafe(no_mangle)]
pub extern "C" fn astral_lua_sandbox_new(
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
    }));

    unsafe {
        let state = lua::lua_newstate(allocate, sandbox.cast(), hash_seed(sandbox as usize));
        (*sandbox).state = state;

        if !state.is_null() {
            *lua::extra_space(state) = 0;
            limit_memory(state, memory);
            lua::lua_gc(state, lua::GCGEN);
            open_safe_libraries(&mut Lua::from_raw(state));
            crate::table_metatable::pin(state);
            measure_libraries(state);
        }
    }

    sandbox
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_sandbox_free(sandbox: *mut Sandbox) {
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

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_sandbox_state(sandbox: *const Sandbox) -> *mut LuaState {
    unsafe { sandbox.as_ref() }.map_or(core::ptr::null_mut(), |sandbox| sandbox.state)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_sandbox_memory(sandbox: *const Sandbox) -> usize {
    unsafe { sandbox.as_ref() }.map_or(0, Sandbox::heap_bytes)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_sandbox_load(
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

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_sandbox_call(
    sandbox: *mut Sandbox,
    arguments: c_int,
    results: c_int,
) -> AstralRustString {
    let Some(sandbox) = (unsafe { sandbox.as_mut() }) else {
        return outcome(Some(b"out of memory".to_vec()));
    };

    outcome(unsafe { sandbox.call(arguments, results) })
}
