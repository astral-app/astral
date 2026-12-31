use core::cell::{Cell, RefCell};
use core::ffi::c_int;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::api::{self as lua, Flow, HookEvent, HookMask, HostFunction, Mode, Outcome, State};
use crate::error_trace::{HotLines, describe};
use crate::handle::{Called, Hook, Lua, OwnedLua};
use crate::host::freeze::{held, thread_cpu_time};
use crate::host::install::prelude;
use crate::libraries;

const BUDGET_MESSAGE: &str = "astral: plugin exceeded its instruction budget";
const TASK_SLICE: Duration = Duration::from_millis(8);

/// How long a callback may hold up a frame that Discord is drawing.
const DRAW_SLICE: Duration = Duration::from_millis(2);

/// Callbacks that draw look at the clock this many times as often, since a few calls into
/// native code already fill their time.
const DRAW_CHECKS: c_int = 10;

const TASK_RESERVE_DIVISOR: c_int = 4;

pub struct Sandbox {
    lua: OwnedLua,
    hook: Hook,
    budget: Rc<Budget>,
    trace: Option<String>,
}

struct Budget {
    instructions: c_int,
    slice_instructions: c_int,
    remaining: Cell<c_int>,
    call_started: Cell<Instant>,
    cpu_started: Cell<Option<Duration>>,
    is_drawing: Cell<bool>,
    hot_lines: RefCell<HotLines>,
}

impl Budget {
    fn new(slices: c_int, slice_instructions: c_int) -> Self {
        Self {
            instructions: slices.saturating_mul(slice_instructions),
            slice_instructions,
            remaining: Cell::new(0),
            call_started: Cell::new(Instant::now()),
            cpu_started: Cell::new(None),
            is_drawing: Cell::new(false),
            hot_lines: RefCell::default(),
        }
    }

    fn start(&self) {
        self.call_started.set(Instant::now());
        self.hot_lines.borrow_mut().clear();
    }

    fn instructions_between_checks(&self) -> c_int {
        if self.is_drawing.get() {
            (self.slice_instructions / DRAW_CHECKS).max(1)
        } else {
            self.slice_instructions
        }
    }

    /// Leaves out the time the system gave to other threads.
    fn has_run_for(&self, limit: Duration) -> bool {
        let elapsed = self.call_started.get().elapsed();

        elapsed >= limit && held(elapsed, self.cpu_started.get(), thread_cpu_time()) >= limit
    }

    fn slice_spent(&self) -> bool {
        if self.is_drawing.get() {
            return self.remaining.get() > 0 && self.has_run_for(DRAW_SLICE);
        }

        self.remaining.get() <= self.instructions / TASK_RESERVE_DIVISOR
            || self.call_started.get().elapsed() >= TASK_SLICE
    }

    fn spend(&self, lua: &mut Lua) -> Result<Flow, String> {
        self.remaining
            .set(self.remaining.get() - self.instructions_between_checks());

        if let Some(place) = lua.running_place() {
            self.hot_lines.borrow_mut().count(place);
        }

        if self.slice_spent() && lua.can_preempt() {
            return Ok(Flow::Preempt);
        }

        if self.remaining.get() <= 0 {
            return Err(lua.located(BUDGET_MESSAGE));
        }

        Ok(Flow::Continue)
    }
}

fn watch_line(lua: &mut Lua) {
    let Some(frame) = lua.frame(0) else {
        return;
    };

    let Some(info) = lua.frame_info(frame) else {
        return;
    };

    crate::instrument::on_line(&info);

    if crate::live_values::watching() {
        crate::live_values::on_line(lua, frame, &info);
    }

    if crate::pins::waiting() {
        crate::pins::on_line(lua, frame, &info);
    }

    if crate::debugger::active() {
        crate::debugger::on_line(lua, &info);
    }
}

fn budget_hook(lua: &Lua, budget: Rc<Budget>) -> Hook {
    lua.hook(move |lua, event| {
        if let HookEvent::Line(_) = event {
            watch_line(lua);

            return Ok(Flow::Continue);
        }

        if event == HookEvent::Error {
            crate::debugger::on_error(lua);

            return Ok(Flow::Continue);
        }

        if crate::instrument::measuring() {
            let heap_bytes = lua.memory();
            crate::instrument::on_count(lua, heap_bytes, instrument_clock_ms());
        }

        budget.spend(lua)
    })
}

fn instrument_clock_ms() -> f64 {
    static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

    STARTED.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

pub const PLUTO_LIBRARIES: [(&str, HostFunction); 10] = [
    ("base64", crate::codecs::open_base64),
    ("base32", crate::codecs::open_base32),
    ("base58", crate::codecs::open_base58),
    ("crypto", crate::codecs::crypto::open_crypto),
    ("url", crate::codecs::url::open_url),
    ("xml", crate::codecs::xml::open_xml),
    ("bigint", crate::codecs::bigint::open_bigint),
    ("buffer", crate::codecs::buffer::open_buffer),
    ("canvas", crate::codecs::canvas::open_canvas),
    ("debug", libraries::open_debug),
];

pub fn is_pluto_library(name: &str) -> bool {
    PLUTO_LIBRARIES.iter().any(|(library, _)| *library == name)
}

fn open_pluto_library_on_use(lua: &mut Lua) -> Outcome {
    let library = lua
        .bytes(2)
        .and_then(|wanted| {
            PLUTO_LIBRARIES
                .iter()
                .find(|(library, _)| library.as_bytes() == wanted)
        })
        .copied();

    match library {
        Some((name, open)) => lua.require_library(name, open),
        None => lua.push_nil(),
    }

    Ok(1)
}

/// Opens each Pluto library the first time a plugin reads its global, so plugins that never use one skip its cost.
fn open_pluto_libraries_on_use(lua: &mut Lua) {
    lua.raw_get_index(lua::REGISTRYINDEX, lua::GLOBALS);
    lua.new_table();
    lua.push_function(open_pluto_library_on_use);
    lua.set_field(-2, "__index");
    lua.set_metatable(-2);
    lua.pop(1);
}

fn open_safe_libraries(lua: &mut Lua) {
    lua.open_libraries(&libraries::STANDARD);
    open_pluto_libraries_on_use(lua);

    for name in ["dofile", "loadfile", "load", "require", "collectgarbage"] {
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

fn chunk_name(chunk: &[u8]) -> String {
    format!("={}", String::from_utf8_lossy(chunk))
}

fn watches_lines() -> bool {
    crate::debugger::active()
        || crate::instrument::measuring()
        || crate::live_values::watching()
        || crate::pins::waiting()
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
    pub fn new(memory: usize, budget_slices: c_int, slice_instructions: c_int) -> Sandbox {
        let mut lua = prelude().map_or_else(OwnedLua::new, OwnedLua::sharing);
        lua.limit_memory(memory);
        open_safe_libraries(&mut lua);
        lua.collect_garbage();
        let budget = Rc::new(Budget::new(budget_slices, slice_instructions));

        Sandbox {
            hook: budget_hook(&lua, budget.clone()),
            lua,
            budget,
            trace: None,
        }
    }

    pub fn lua(&mut self) -> &mut Lua {
        &mut self.lua
    }

    pub(crate) fn state(&self) -> *mut State {
        self.lua.as_ptr()
    }

    pub fn memory(&self) -> usize {
        self.lua.memory()
    }

    /// About how many instructions the last call ran, counted in slices.
    pub fn spent(&self) -> i64 {
        i64::from(self.budget.instructions - self.budget.remaining.get())
    }

    fn failure(&mut self, succeeded: bool) -> Option<Vec<u8>> {
        (!succeeded).then(|| pop_error(&mut self.lua))
    }

    pub fn load(&mut self, source: &[u8], chunk: &[u8], mode: Mode) -> Option<Vec<u8>> {
        let loaded = self.lua.load(source, &chunk_name(chunk), mode);

        self.failure(loaded)
    }

    pub fn load_prelude(&mut self) -> Option<Vec<u8>> {
        let Some(prelude) = prelude() else {
            return Some(b"the prelude does not compile".to_vec());
        };

        self.lua.load_shared(prelude);

        None
    }

    pub fn load_source(&mut self, source: &[u8], chunk: &[u8]) -> Option<Vec<u8>> {
        let name = chunk_name(chunk);
        let loaded = crate::plugins::bytecode_cache::load_source(&mut self.lua, source, &name);

        self.failure(loaded)
    }

    pub fn call(&mut self, arguments: c_int, results: c_int) -> Option<Vec<u8>> {
        self.budget.remaining.set(self.budget.instructions);
        self.run(|lua| {
            if lua.pcall(arguments, results) {
                Called::Finished
            } else {
                Called::Failed
            }
        })
        .error()
    }

    /// Calls a function while Discord draws, which pauses once it has held up the frame too long.
    pub fn draw(&mut self, arguments: c_int, results: c_int) -> Ran {
        self.budget.remaining.set(self.budget.instructions);
        self.run_drawing(|lua| lua.call_pausable(arguments, results))
    }

    /// Goes on with a paused call, for as long as `draw` lets one run. `remaining` is what the
    /// call had left of its budget.
    pub fn resume(&mut self, results: c_int, remaining: c_int) -> Ran {
        self.budget.remaining.set(remaining);
        self.run_drawing(|lua| lua.resume_paused(results))
    }

    /// What the last call left of its budget.
    pub fn remaining(&self) -> c_int {
        self.budget.remaining.get()
    }

    fn run_drawing(&mut self, work: impl FnOnce(&mut Lua) -> Called) -> Ran {
        self.budget.is_drawing.set(true);
        self.budget.cpu_started.set(thread_cpu_time());
        let ran = self.run(work);
        self.budget.is_drawing.set(false);

        ran
    }

    fn run(&mut self, work: impl FnOnce(&mut Lua) -> Called) -> Ran {
        self.budget.start();
        self.trace = None;

        let mask = HookMask {
            count: self.budget.instructions_between_checks().unsigned_abs(),
            lines: watches_lines(),
        };

        self.lua.set_hook(&self.hook, mask);
        let called = work(&mut self.lua);
        self.lua.clear_hook();

        match called {
            Called::Finished => return Ran::Finished,
            Called::Paused => return Ran::Paused,
            Called::Failed => {}
        }

        let trace = self.lua.take_trace();
        let message = pop_error(&mut self.lua);
        let hot_lines = self.budget.hot_lines.borrow();
        let ran_out = message.ends_with(BUDGET_MESSAGE.as_bytes());
        self.trace = trace.map(|trace| describe(&trace, ran_out.then_some(&*hot_lines)));

        Ran::Failed(message)
    }

    /// Where the last call failed and with what variables, without their values.
    pub fn take_trace(&mut self) -> Option<String> {
        self.trace.take()
    }
}
