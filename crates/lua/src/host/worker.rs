use core::ffi::{CStr, c_int, c_void};
use std::collections::BTreeMap;
#[cfg(not(target_os = "wasi"))]
use std::sync::LazyLock;
use std::sync::Mutex;
#[cfg(not(target_os = "wasi"))]
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::{Value, json};

use super::api::Outcome;
use super::lock;
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::sandbox::{
    Sandbox, astral_lua_sandbox_free, astral_lua_sandbox_new, astral_lua_sandbox_state,
};

#[cfg(not(target_os = "wasi"))]
const THREADS: usize = 2;
const MAX_PENDING: usize = 16;
const MAX_FUNCTION_BYTES: usize = 256 << 10;
const MEMORY: usize = 64 << 20;
const BUDGET_SLICES: c_int = 1_000;
const SLICE_INSTRUCTIONS: c_int = 1_000_000;
const TOP_LEVEL: i32 = 0;
const ENVIRONMENT: &CStr = c"_ENV";
const BINARY_MODE: &[u8] = b"b\0";

struct Job {
    request: u64,
    owner: String,
    function: Vec<u8>,
    arguments: Value,
}

#[cfg(not(target_os = "wasi"))]
static QUEUE: LazyLock<Mutex<Sender<Job>>> = LazyLock::new(start_pool);
static PENDING: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
static PAUSED: Mutex<bool> = Mutex::new(false);
static RESUMED: std::sync::Condvar = std::sync::Condvar::new();

pub fn set_paused(paused: bool) {
    *PAUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = paused;

    if !paused {
        RESUMED.notify_all();
    }
}

pub fn paused() -> bool {
    *PAUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(not(target_os = "wasi"))]
fn wait_while_paused() {
    let mut paused = PAUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    while *paused {
        paused = RESUMED
            .wait(paused)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
    }
}

#[cfg(not(target_os = "wasi"))]
fn start_pool() -> Mutex<Sender<Job>> {
    let (sender, receiver) = channel::<Job>();
    let receiver = std::sync::Arc::new(Mutex::new(receiver));

    for index in 0..THREADS {
        let receiver = receiver.clone();
        let _ = astral_base::thread_priority::spawn(
            &format!("astral-worker-{index}"),
            astral_base::thread_priority::Priority::Utility,
            move || serve(&receiver),
        );
    }

    Mutex::new(sender)
}

#[cfg(not(target_os = "wasi"))]
fn serve(receiver: &Mutex<Receiver<Job>>) {
    loop {
        let job = {
            let receiver = receiver
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            receiver.recv()
        };
        let Ok(job) = job else {
            return;
        };
        wait_while_paused();
        complete(&job);
    }
}

fn complete(job: &Job) {
    let result = run_job(&job.owner, &job.function, &job.arguments);
    finish(job.request, &job.owner, result);
}

#[cfg(not(target_os = "wasi"))]
fn submit(job: Job) -> bool {
    QUEUE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .send(job)
        .is_ok()
}

#[cfg(target_os = "wasi")]
fn submit(job: Job) -> bool {
    crate::support::executor::spawn(move || complete(&job));
    true
}

fn pending() -> std::sync::MutexGuard<'static, BTreeMap<String, usize>> {
    PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn reserve(owner: &str) -> bool {
    let mut pending = pending();
    let count = pending.entry(owner.to_owned()).or_default();

    if *count >= MAX_PENDING {
        return false;
    }

    *count += 1;
    true
}

fn release(owner: &str) {
    let mut pending = pending();

    if let Some(count) = pending.get_mut(owner) {
        *count = count.saturating_sub(1);

        if *count == 0 {
            pending.remove(owner);
        }
    }
}

unsafe extern "C" fn collect(
    _: *mut LuaState,
    data: *const c_void,
    size: usize,
    into: *mut c_void,
) -> c_int {
    let into = unsafe { &mut *into.cast::<Vec<u8>>() };

    if into.len() + size > MAX_FUNCTION_BYTES {
        return 1;
    }

    if size > 0 {
        into.extend_from_slice(unsafe { core::slice::from_raw_parts(data.cast::<u8>(), size) });
    }

    0
}

fn captured_local(lua: &Lua, index: c_int) -> Option<String> {
    (1..)
        .map_while(|number| {
            let name = unsafe { lua::lua_getupvalue(lua.as_ptr(), index, number) };

            if name.is_null() {
                return None;
            }

            unsafe { lua::lua_settop(lua.as_ptr(), -2) };
            Some(unsafe { CStr::from_ptr(name) }.to_owned())
        })
        .find(|name| name.as_c_str() != ENVIRONMENT)
        .map(|name| name.to_string_lossy().into_owned())
}

fn dumped(lua: &mut Lua, index: c_int) -> Result<Vec<u8>, String> {
    if let Some(name) = captured_local(lua, index) {
        return Err(format!(
            "astral.worker.run: the function uses the outer local '{name}'; pass it in the arguments"
        ));
    }

    let mut bytes = Vec::new();
    lua.push_value(index);
    let status = unsafe { lua::lua_dump(lua.as_ptr(), collect, (&raw mut bytes).cast(), 0) };
    lua.pop(1);

    if status != 0 || bytes.is_empty() {
        return Err(format!(
            "astral.worker.run: the function is over {} KB or can't be copied",
            MAX_FUNCTION_BYTES >> 10
        ));
    }

    Ok(bytes)
}

fn error_text(error: &[u8]) -> String {
    String::from_utf8_lossy(error).into_owned()
}

fn run_in(sandbox: &mut Sandbox, function: &[u8], arguments: &Value) -> Result<Value, String> {
    if let Some(error) = unsafe { sandbox.load(function, b"worker", BINARY_MODE) } {
        return Err(error_text(&error));
    }

    let mut lua = unsafe { Lua::from_raw(astral_lua_sandbox_state(sandbox)) };
    lua.push_json(arguments, TOP_LEVEL);

    if let Some(error) = unsafe { sandbox.call(1, 1) } {
        return Err(error_text(&error));
    }

    let result = if lua.kind(-1) == lua::TNIL {
        Some(Value::Null)
    } else {
        lua.to_json(-1, TOP_LEVEL)
    };
    lua.pop(1);

    result.ok_or_else(|| "the worker returned a value that isn't plain data".to_owned())
}

pub fn run_job(owner: &str, function: &[u8], arguments: &Value) -> Result<Value, String> {
    let sandbox = astral_lua_sandbox_new(MEMORY, BUDGET_SLICES, SLICE_INSTRUCTIONS);
    let result = match unsafe { sandbox.as_mut() } {
        Some(sandbox) if !unsafe { astral_lua_sandbox_state(sandbox) }.is_null() => {
            install_shared_data(sandbox, owner);
            run_in(sandbox, function, arguments)
        }
        _ => Err("out of memory".to_owned()),
    };
    unsafe { astral_lua_sandbox_free(sandbox) };

    result
}

unsafe extern "C" fn worker_data_get(state: *mut LuaState) -> c_int {
    unsafe { super::api::guarded(state, super::shared_data::worker_get) }
}

unsafe extern "C" fn worker_data_copy(state: *mut LuaState) -> c_int {
    unsafe { super::api::guarded(state, super::shared_data::copy) }
}

fn install_shared_data(sandbox: &mut Sandbox, owner: &str) {
    let mut lua = unsafe { Lua::from_raw(astral_lua_sandbox_state(sandbox)) };
    lua.create_table(0, 1);
    lua.create_table(0, 2);
    lua.push_str(owner);
    lua.push_closure(worker_data_get, 1);
    lua.set_field(-2, "get");
    lua.push_closure(worker_data_copy, 0);
    lua.set_field(-2, "copy");
    lua.set_field(-2, "data");
    lua.set_global(c"astral");
}

fn finish(request: u64, owner: &str, result: Result<Value, String>) {
    release(owner);
    let _held = lock();
    let Some((plugin, callback)) =
        super::take_callback(|plugin| plugin.network_requests.remove(&request))
    else {
        return;
    };
    let Some(mut lua) = super::running_callback(plugin, callback.reference, true) else {
        return;
    };
    let delivered = match result {
        Ok(value) => json!([value, Value::Null]),
        Err(error) => json!([Value::Null, error]),
    };

    for value in delivered.as_array().into_iter().flatten() {
        if value.is_null() {
            lua.push_nil();
        } else if !lua.push_json_protected(value, 0) {
            lua.pop(lua.top());
            return;
        }
    }

    callback.call_or_stop(plugin, 2, 0, "worker callback");
}

pub fn run(lua: &mut Lua) -> Outcome {
    lua.check_type(1, lua::TFUNCTION)?;
    lua.check_type(3, lua::TFUNCTION)?;
    let arguments = if lua.kind(2) == lua::TNIL {
        Value::Null
    } else {
        lua.to_json(2, TOP_LEVEL).ok_or(
            "astral.worker.run: arguments must be plain data (tables, strings, numbers, booleans)",
        )?
    };
    let function = dumped(lua, 1)?;
    let owner = super::identifier_of(lua);

    if !reserve(&owner) {
        return Err(format!(
            "astral.worker.run: at most {MAX_PENDING} jobs can wait at once"
        ));
    }

    let request = super::start_callback(lua, 3);
    let job = Job {
        request,
        owner: owner.clone(),
        function,
        arguments,
    };

    if !submit(job) {
        release(&owner);
        super::release_callback(lua, request);
        return Err("astral.worker.run: the worker pool is unavailable".to_owned());
    }

    lua.push_integer(request as i64);

    Ok(1)
}
