use core::ffi::c_int;
use std::collections::{BTreeMap, VecDeque};

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

#[cfg(not(target_os = "wasi"))]
use std::sync::Once;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use astral_base::base64::{decode_base64, encode_base64};

use super::api::Outcome;
use super::lock;
use super::shared_data::SharedTable;
use crate::api::{self as lua, Mode};
use crate::handle::Lua;
use crate::sandbox::Sandbox;

#[cfg(not(target_os = "wasi"))]
const THREADS: usize = 3;

/// One addon never holds every thread, so a slow job leaves room for the others.
const THREADS_PER_OWNER: usize = 2;

const MAX_PENDING: usize = 16;
const MAX_FUNCTION_BYTES: usize = 256 << 10;
const MEMORY: usize = 64 << 20;
const BUDGET_SLICES: c_int = 1_000;
const SLICE_INSTRUCTIONS: c_int = 1_000_000;
const TOP_LEVEL: i32 = 0;
const ENVIRONMENT: &str = "_ENV";
const SHARED_GLOBAL: &str = "astral";

struct Job {
    request: u64,
    owner: String,
    function: Vec<u8>,
    arguments: Value,
}

/// A job another engine runs, with the shared tables it can read.
#[derive(Debug, Serialize, Deserialize)]
pub struct Order {
    pub request: u64,
    pub owner: String,
    pub function: String,
    pub arguments: Value,
    pub shared: Vec<SharedTable>,
}

/// Hands jobs to an engine elsewhere instead of running them here.
pub type Carrier = fn(Order);

static CARRIER: Mutex<Option<Carrier>> = Mutex::new(None);

/// Sends later jobs to `carrier`, or runs them here again, and returns who had them before.
pub fn carry_with(carrier: Option<Carrier>) -> Option<Carrier> {
    std::mem::replace(
        &mut *CARRIER.lock().unwrap_or_else(PoisonError::into_inner),
        carrier,
    )
}

fn order(job: Job) -> Order {
    let shared = if reads_shared_tables(&job.function) {
        super::shared_data::tables()
    } else {
        Vec::new()
    };

    Order {
        request: job.request,
        owner: job.owner,
        function: encode_base64(&job.function),
        arguments: job.arguments,
        shared,
    }
}

/// Whether a function names the one global through which a job reaches shared tables.
fn reads_shared_tables(function: &[u8]) -> bool {
    function
        .windows(SHARED_GLOBAL.len())
        .any(|bytes| bytes == SHARED_GLOBAL.as_bytes())
}

/// Runs a job another engine ordered.
pub fn fulfil(order: &Order) -> Result<Value, String> {
    let function = decode_base64(&order.function).ok_or("the job's function is damaged")?;
    super::shared_data::replace(&order.shared);

    run_job(&order.owner, &function, &order.arguments)
}

/// Hands a finished order's result to the addon that waits for it.
pub fn fulfilled(request: u64, owner: &str, result: Result<Value, String>) {
    finish(request, owner, result);
}

/// Jobs by the addon that asked for them, which take turns.
pub struct Turns<T> {
    waiting: VecDeque<(String, VecDeque<T>)>,
    running: BTreeMap<String, usize>,
}

impl<T> Turns<T> {
    pub const fn new() -> Self {
        Self {
            waiting: VecDeque::new(),
            running: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, owner: &str, job: T) {
        if let Some((_, jobs)) = self.waiting.iter_mut().find(|(name, _)| name == owner) {
            jobs.push_back(job);
        } else {
            self.waiting
                .push_back((owner.to_owned(), VecDeque::from([job])));
        }
    }

    /// The next job of the addon that waited longest and has fewer than `most` running.
    pub fn next(&mut self, most: usize) -> Option<T> {
        let index = self
            .waiting
            .iter()
            .position(|(owner, _)| self.running.get(owner).is_none_or(|count| *count < most))?;
        let (owner, mut jobs) = self.waiting.remove(index)?;
        let job = jobs.pop_front();
        *self.running.entry(owner.clone()).or_default() += 1;

        if !jobs.is_empty() {
            self.waiting.push_back((owner, jobs));
        }

        job
    }

    pub fn done(&mut self, owner: &str) {
        if let Some(count) = self.running.get_mut(owner) {
            *count -= 1;

            if *count == 0 {
                self.running.remove(owner);
            }
        }
    }
}

impl<T> Default for Turns<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "wasi"))]
static TURNS: Mutex<Turns<Job>> = Mutex::new(Turns::new());
#[cfg(not(target_os = "wasi"))]
static CHANGED: Condvar = Condvar::new();
#[cfg(not(target_os = "wasi"))]
static POOL: Once = Once::new();

static PENDING: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
static PAUSED: Mutex<bool> = Mutex::new(false);
static RESUMED: Condvar = Condvar::new();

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
fn turns() -> MutexGuard<'static, Turns<Job>> {
    TURNS.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(not(target_os = "wasi"))]
fn start_pool() {
    for index in 0..THREADS {
        let _ = astral_base::thread_priority::spawn(
            &format!("astral-worker-{index}"),
            astral_base::thread_priority::Priority::Utility,
            serve,
        );
    }
}

#[cfg(not(target_os = "wasi"))]
fn next_job() -> Job {
    let mut turns = turns();

    loop {
        if let Some(job) = turns.next(THREADS_PER_OWNER) {
            return job;
        }

        turns = CHANGED.wait(turns).unwrap_or_else(PoisonError::into_inner);
    }
}

#[cfg(not(target_os = "wasi"))]
fn serve() {
    loop {
        let job = next_job();
        wait_while_paused();
        complete(&job);
        turns().done(&job.owner);
        CHANGED.notify_one();
    }
}

fn complete(job: &Job) {
    let result = run_job(&job.owner, &job.function, &job.arguments);
    finish(job.request, &job.owner, result);
}

#[cfg(not(target_os = "wasi"))]
fn run_here(job: Job) {
    POOL.call_once(start_pool);
    let owner = job.owner.clone();
    turns().push(&owner, job);
    CHANGED.notify_one();
}

#[cfg(target_os = "wasi")]
fn run_here(job: Job) {
    crate::support::executor::spawn(move || complete(&job));
}

fn submit(job: Job) {
    let carrier = *CARRIER.lock().unwrap_or_else(PoisonError::into_inner);

    match carrier {
        Some(carry) => carry(order(job)),
        None => run_here(job),
    }
}

fn pending() -> MutexGuard<'static, BTreeMap<String, usize>> {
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
    crate::origins::ignore(sandbox.lua());
    crate::branches::ignore(sandbox.lua());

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
    lua.set_global(SHARED_GLOBAL);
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

    submit(job);
    lua.push_integer(request as i64);

    Ok(1)
}
