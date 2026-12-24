use core::ffi::c_int;
use std::collections::BTreeMap;

#[cfg(not(target_os = "wasi"))]
use std::sync::LazyLock;

use std::sync::Mutex;

#[cfg(not(target_os = "wasi"))]
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::{Value, json};

use super::api::Outcome;
use super::lock;
use crate::api::{self as lua, Mode};
use crate::handle::Lua;
use crate::sandbox::Sandbox;

#[cfg(not(target_os = "wasi"))]
const THREADS: usize = 2;

const MAX_PENDING: usize = 16;
const MAX_FUNCTION_BYTES: usize = 256 << 10;
const MEMORY: usize = 64 << 20;
const BUDGET_SLICES: c_int = 1_000;
const SLICE_INSTRUCTIONS: c_int = 1_000_000;
const TOP_LEVEL: i32 = 0;
const ENVIRONMENT: &str = "_ENV";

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

fn captured_local(lua: &mut Lua, index: c_int) -> Option<String> {
    let mut slot = 1;

    while let Some(name) = lua.get_upvalue(index, slot) {
        lua.pop(1);

        if name != ENVIRONMENT {
            return Some(name);
        }

        slot += 1;
    }

    None
}

fn dumped(lua: &mut Lua, index: c_int) -> Result<Vec<u8>, String> {
    if let Some(name) = captured_local(lua, index) {
        return Err(format!(
            "astral.worker.run: the function uses the outer local '{name}'; pass it in the arguments"
        ));
    }

    lua.push_value(index);
    let bytes = lua.dump(false);
    lua.pop(1);

    bytes
        .filter(|bytes| !bytes.is_empty() && bytes.len() <= MAX_FUNCTION_BYTES)
        .ok_or_else(|| {
            format!(
                "astral.worker.run: the function is over {} KB or can't be copied",
                MAX_FUNCTION_BYTES >> 10
            )
        })
}

fn error_text(error: &[u8]) -> String {
    String::from_utf8_lossy(error).into_owned()
}

fn run_in(sandbox: &mut Sandbox, function: &[u8], arguments: &Value) -> Result<Value, String> {
    if let Some(error) = sandbox.load(function, b"worker", Mode::Bytecode) {
        return Err(error_text(&error));
    }

    sandbox.lua().push_json(arguments, TOP_LEVEL);

    if let Some(error) = sandbox.call(1, 1) {
        return Err(error_text(&error));
    }

    let lua = sandbox.lua();

    let result = if lua.kind(-1) == lua::Type::Nil {
        Some(Value::Null)
    } else {
        lua.to_json(-1, TOP_LEVEL)
    };

    lua.pop(1);

    result.ok_or_else(|| "the worker returned a value that isn't plain data".to_owned())
}

pub fn run_job(owner: &str, function: &[u8], arguments: &Value) -> Result<Value, String> {
    let mut sandbox = Sandbox::new(MEMORY, BUDGET_SLICES, SLICE_INSTRUCTIONS);
    install_shared_data(&mut sandbox, owner);

    run_in(&mut sandbox, function, arguments)
}

fn install_shared_data(sandbox: &mut Sandbox, owner: &str) {
    let lua = sandbox.lua();
    lua.create_table(0, 1);
    lua.create_table(0, 2);
    lua.push_str(owner);
    lua.push_closure(super::shared_data::worker_get, 1);
    lua.set_field(-2, "get");
    lua.push_closure(super::shared_data::copy, 0);
    lua.set_field(-2, "copy");
    lua.set_field(-2, "data");
    lua.set_global("astral");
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
    lua.check_type(1, lua::Type::Function)?;
    lua.check_type(3, lua::Type::Function)?;

    let arguments = if lua.kind(2) == lua::Type::Nil {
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
