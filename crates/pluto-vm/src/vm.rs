use crate::marks;
use crate::origins;
use crate::text::Str;
use crate::value::Kind;
use std::cell::RefCell;
use std::ffi::CStr;
use std::rc::Rc;

use crate::links::Tracked;
use crate::load::{PF_VATAB, Proto};
use crate::op::*;
use crate::shared::{Hint, ProtoRef};
use crate::stack::Stack;
use crate::table::Table;
use crate::trampoline::{CALL, PAIRS, Trampolines};
use astral_pluto::stack_room;

use crate::value::{
    CellRef, Closure, FALLBACK, Native, QuickFn, TableRef, Upvalue, Value, float_to_int,
    format_float, number_text,
};

pub(crate) const REGISTER_REACH: usize = 260;
const MAX_FRAMES: usize = 200_000;
const MAX_NATIVE_DEPTH: usize = 180;
const MAX_STACK: usize = 8_000_000;

pub enum Error {
    Runtime(Value),
    Native(String),
    Yield(Vec<Value>),
}

impl Error {
    pub fn message(text: impl Into<String>) -> Error {
        Error::Native(text.into())
    }

    pub fn value(&self) -> Value {
        match self {
            Error::Runtime(value) => value.clone(),
            Error::Native(text) => Value::str(text),
            Error::Yield(_) => Value::str("attempt to yield from outside a coroutine"),
        }
    }

    pub fn unlocated(self) -> Error {
        match self {
            Error::Native(text) => Error::Runtime(Value::str(&text)),
            other => other,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Suspended,
    Running,
    Normal,
    Dead,
}

#[derive(Default)]
struct ThreadState {
    stack: Vec<Value>,
    frames: Vec<Frame>,
    open: Vec<CellRef>,
    top: usize,
}

pub struct Coroutine {
    pub id: usize,
    pub status: Status,
    body: Option<Value>,
    failure: Option<Value>,
    state: ThreadState,
    pending: Option<Pending>,
    is_task: bool,
    preempted: bool,
}

impl Drop for Coroutine {
    fn drop(&mut self) {
        self.keep_captured();
    }
}

impl Coroutine {
    /// Hands the locals that closures still use over to them, before the stack goes away.
    fn keep_captured(&mut self) {
        for cell in std::mem::take(&mut self.state.open) {
            let Ok(mut cell) = cell.try_borrow_mut() else {
                continue;
            };

            if let Upvalue::Open(_, index) = *cell {
                let value = self.state.stack.get(index).cloned().unwrap_or_default();
                *cell = Upvalue::Closed(value);
            }
        }
    }

    pub(crate) fn visit_references(
        &self,
        value: &mut dyn FnMut(&Value),
        closure: &mut dyn FnMut(&Rc<Closure>),
        cell: &mut dyn FnMut(&CellRef),
    ) {
        self.body.iter().for_each(&mut *value);
        self.failure.iter().for_each(&mut *value);
        self.state.stack.iter().for_each(&mut *value);
        self.state.open.iter().for_each(&mut *cell);

        for frame in &self.state.frames {
            closure(&frame.closure);
            frame.varargs().iter().for_each(&mut *value);
        }
    }

    pub(crate) fn with_frames(&self, visit: &mut impl FnMut(&[Frame], &[Value])) {
        visit(&self.state.frames, &self.state.stack);
    }

    pub(crate) fn release(&mut self) {
        self.body = None;
        self.failure = None;
        self.state = ThreadState::default();
        self.status = Status::Dead;
    }
}

/// What resuming a coroutine has to do with the values it is given.
pub(crate) enum Pending {
    Results(usize, i32),
    Rest(Box<Rest>),
}

/// What is left of an instruction after the metamethod or handler it called returns.
#[derive(Clone)]
pub(crate) struct Rest {
    top: usize,
    step: Step,
}

#[derive(Clone)]
enum Step {
    /// The instruction uses the result. For `..` this many values on its left are still to join.
    Result(usize),
    /// Closing goes on, with the error that was being raised.
    Close(Option<Value>),
}

/// How a call that the host may pause went.
pub enum Pausable {
    Finished(Vec<Value>),
    /// The rest of the call, for `resume_paused`.
    Paused(Value),
}

enum Returned {
    Values(Vec<Value>),
    OnStack(usize),
}

impl Vm {
    pub fn create_coroutine(&mut self, body: Value) -> Value {
        let coroutine = self.threads.add(|id| {
            Rc::new(RefCell::new(Coroutine {
                id,
                status: Status::Suspended,
                body: Some(body),
                failure: None,
                state: ThreadState::default(),
                pending: None,
                is_task: false,
                preempted: false,
            }))
        });
        self.heap.allocated();
        Value::Thread(coroutine)
    }

    pub fn running(&self) -> (Value, bool) {
        match self.thread(self.current) {
            Some(thread) if self.current != 0 => (Value::Thread(thread), false),
            _ => (Value::Thread(self.main.clone()), true),
        }
    }

    pub fn is_yieldable(&self) -> bool {
        self.current != 0
    }

    /// Whether no native function on the stack keeps the running coroutine from pausing.
    pub(crate) fn can_yield(&self) -> bool {
        self.is_yieldable() && self.unwindable
    }

    /// Lets the host pause this coroutine between two instructions.
    pub fn mark_task(&mut self, coroutine: &Value) {
        if let Kind::Thread(thread) = coroutine.kind() {
            thread.borrow_mut().is_task = true;
        }
    }

    /// Whether the running code is a task with nothing but its own functions on the stack.
    pub fn can_preempt(&self) -> bool {
        self.unwindable
            && if self.current == 0 {
                self.pausable
            } else {
                self.thread(self.current)
                    .is_some_and(|thread| thread.borrow().is_task)
            }
    }

    /// Pauses the running task. A hook returns this, and resuming goes on where it stopped.
    pub fn preempt(&mut self) -> Error {
        if let Some(thread) = self.thread(self.current) {
            thread.borrow_mut().preempted = true;
        }

        Error::Yield(Vec::new())
    }

    /// Calls `function` so that a hook may pause it with `preempt`. A call from inside another one
    /// can't pause and runs to its end.
    pub fn call_pausable(
        &mut self,
        function: Value,
        arguments: Vec<Value>,
    ) -> Result<Pausable, Error> {
        if self.native_depth > 0 || !self.frames.is_empty() || self.current != 0 {
            return self.call(function, arguments).map(Pausable::Finished);
        }

        self.pausable = true;
        let outcome = self.call(function, arguments);
        self.pausable = false;

        match outcome {
            Ok(values) => Ok(Pausable::Finished(values)),
            Err(Error::Yield(_)) => Ok(Pausable::Paused(self.set_aside())),
            Err(error) => Err(error),
        }
    }

    /// Goes on with a call that was paused, which the host may pause again.
    pub fn resume_paused(&mut self, rest: &Value) -> Result<Pausable, Error> {
        let Kind::Thread(coroutine) = rest.kind() else {
            return Err(Error::message("nothing to resume"));
        };

        let is_outermost = self.native_depth == 0 && self.frames.is_empty();

        if is_outermost {
            self.heap.account.start();
        }

        let outcome = self.resume(&coroutine, Vec::new());

        if is_outermost {
            self.finalize_userdata();
            self.heap.account.stop();
        }

        let values = outcome.map_err(Error::unlocated)?;

        if coroutine.borrow().preempted {
            return Ok(Pausable::Paused(rest.clone()));
        }

        if matches!(coroutine.borrow().status, Status::Suspended) {
            self.close_coroutine(&coroutine)?;
            return Err(Error::Yield(Vec::new()));
        }

        Ok(Pausable::Finished(values))
    }

    /// Moves everything the main program is doing into a coroutine of its own.
    fn set_aside(&mut self) -> Value {
        let rest = self.create_coroutine(Value::Nil);

        if let Kind::Thread(coroutine) = rest.kind() {
            let id = coroutine.borrow().id;

            for cell in &self.open {
                if let Upvalue::Open(thread, _) = &mut *cell.borrow_mut() {
                    *thread = id;
                }
            }

            self.park(&coroutine, Status::Suspended);
            let mut coroutine = coroutine.borrow_mut();
            coroutine.body = None;
            coroutine.is_task = true;
            coroutine.preempted = true;
        }

        self.stack = Stack(Vec::with_capacity(1024));
        self.top = 0;
        rest
    }

    fn park(&mut self, thread: &Rc<RefCell<Coroutine>>, status: Status) {
        let mut thread = thread.borrow_mut();

        thread.state = ThreadState {
            stack: std::mem::take(&mut self.stack).0,
            frames: std::mem::take(&mut self.frames),
            open: std::mem::take(&mut self.open),
            top: self.top,
        };

        self.open_top = 0;

        thread.pending = self.pending.take();
        thread.status = status;
    }

    fn enter(&mut self, thread: &Rc<RefCell<Coroutine>>) {
        let mut thread = thread.borrow_mut();
        let state = std::mem::take(&mut thread.state);
        self.stack = Stack(state.stack);
        self.frames = state.frames;
        self.open = state.open;
        self.track_open_top();
        self.top = state.top;
        self.pending = thread.pending.take();
        self.current = thread.id;
        thread.status = Status::Running;
    }

    pub fn resume(
        &mut self,
        coroutine: &Rc<RefCell<Coroutine>>,
        arguments: Vec<Value>,
    ) -> Result<Vec<Value>, Error> {
        match coroutine.borrow().status {
            Status::Suspended => {}
            Status::Dead => return Err(Error::message("cannot resume dead coroutine")),
            _ => return Err(Error::message("cannot resume non-suspended coroutine")),
        }

        if self.is_too_deep(self.resumers.len()) {
            return Err(Error::message("C stack overflow"));
        }

        let resumer = self
            .thread(self.current)
            .unwrap_or_else(|| self.main.clone());
        self.park(&resumer, Status::Normal);
        self.enter(coroutine);
        self.resumers.push(resumer.clone());
        let body = coroutine.borrow_mut().body.take();
        let was_preempted = std::mem::take(&mut coroutine.borrow_mut().preempted);

        let outcome = match body.map(Value::into_lua) {
            None if was_preempted => self.execute(0, true),
            Some(Ok(closure)) => {
                let count = arguments.len();
                let pushed = self.ensure_stack(count + 1).and_then(|()| {
                    for (offset, argument) in arguments.into_iter().enumerate() {
                        self.stack[offset] = argument;
                    }

                    self.push_frame(closure, 0, count, 0, -1, Catch::None)
                });
                pushed.and_then(|()| self.execute(0, true))
            }
            Some(Err(other)) if self.may_pause(&other) => self
                .push_trampoline(other, arguments)
                .and_then(|()| self.execute(0, true)),
            Some(Err(other)) => self.call(other, arguments),
            None => match self.pending.take() {
                Some(Pending::Results(destination, wanted)) => self
                    .place_results(arguments, destination, wanted)
                    .and_then(|()| self.execute(0, true)),
                Some(Pending::Rest(rest)) => match self.finish(*rest, arguments) {
                    Err(Error::Yield(values)) => Err(Error::Yield(values)),
                    Err(error) => {
                        let error = self.placed(error).value();
                        self.unwind(0, error, true)
                            .and_then(|()| self.execute(0, true))
                    }
                    Ok(()) => self.execute(0, true),
                },
                None => Err(Error::message("cannot resume dead coroutine")),
            },
        };

        let status = match &outcome {
            Err(Error::Yield(_)) => Status::Suspended,
            _ => {
                self.close_upvalues(0);
                self.frames.clear();
                Status::Dead
            }
        };

        self.resumers.pop();
        self.park(coroutine, status);
        self.enter(&resumer);

        if matches!(status, Status::Dead) {
            let failure = outcome.as_ref().err().map(Error::value);
            bury(coroutine, failure);
        }

        match outcome {
            Err(Error::Yield(values)) => Ok(values),
            other => other,
        }
    }

    /// Runs what a suspended coroutine deferred and closes its variables, innermost function first.
    fn close_suspended(&mut self, coroutine: &Rc<RefCell<Coroutine>>) -> Result<(), Error> {
        let has_closers = coroutine
            .borrow()
            .state
            .frames
            .iter()
            .any(|frame| !frame.closing().is_empty());

        if !has_closers {
            return Ok(());
        }

        let resumer = self
            .thread(self.current)
            .unwrap_or_else(|| self.main.clone());
        self.park(&resumer, Status::Normal);
        self.enter(coroutine);
        self.resumers.push(resumer.clone());
        let mut outcome: Result<(), Error> = Ok(());

        while let Some(base) = self.frames.last().map(|frame| frame.base) {
            let pending = outcome.err().map(|error| error.value());
            outcome = self.close_variables(base, pending, false);
            self.frames.pop();
        }

        self.resumers.pop();
        self.park(coroutine, Status::Suspended);
        self.enter(&resumer);

        outcome
    }

    /// Closes a coroutine and returns what it, or closing its variables, failed with.
    pub fn close_coroutine(
        &mut self,
        coroutine: &Rc<RefCell<Coroutine>>,
    ) -> Result<Option<Value>, Error> {
        let status = coroutine.borrow().status;

        let failure = if matches!(status, Status::Suspended) {
            self.close_suspended(coroutine)
                .err()
                .map(|error| error.value())
        } else {
            None
        };

        match status {
            Status::Suspended | Status::Dead => {
                let mut thread = coroutine.borrow_mut();
                thread.keep_captured();
                thread.status = Status::Dead;
                thread.state = ThreadState::default();
                thread.body = None;
                Ok(failure.or(thread.failure.take()))
            }
            Status::Normal => Err(Error::message("cannot close a normal coroutine")),
            Status::Running if coroutine.borrow().id == 0 => {
                Err(Error::message("cannot close main coroutine"))
            }
            Status::Running => Err(Error::message("cannot close a running coroutine")),
        }
    }
}

/// Lets go of what a finished coroutine worked with. Its values are dropped once it is no longer
/// borrowed, as the last use of one may lead back to it.
fn bury(coroutine: &Rc<RefCell<Coroutine>>, failure: Option<Value>) {
    let mut thread = coroutine.borrow_mut();
    let worked_with = (std::mem::take(&mut thread.state), thread.pending.take());
    let failed_before = std::mem::replace(&mut thread.failure, failure);
    drop(thread);
    drop((worked_with, failed_before));
}

pub(crate) fn called_name(frames: &[Frame], called: usize) -> Option<(Str, &'static CStr)> {
    if frames.get(called)?.reports_success() {
        return None;
    }

    let caller = frames.get(called.checked_sub(1)?)?;
    let proto = &caller.closure.proto;
    let pc = caller.pc.checked_sub(1)?;
    let instruction = *proto.code.get(pc)?;

    if !matches!(opcode(instruction), OP_CALL | OP_TRYCALL) {
        return None;
    }

    let described = describe_register(proto, pc, arg_a(instruction))?;
    let (kind, name) = described.split_once(' ')?;
    let kind = NAME_KINDS
        .iter()
        .find(|known| known.to_bytes() == kind.as_bytes())?;

    let name = name.trim_matches('\'');

    (name != UNKNOWN_KEY).then(|| (Str::from(name.as_bytes()), *kind))
}

/// What a call after `try` leaves when it raised `error`.
fn tried(error: Value) -> Vec<Value> {
    let error = if error.is_nil() {
        Value::Str(Str::from(&b"<no error object>"[..]))
    } else {
        error
    };

    vec![Value::Nil, error]
}

#[derive(Clone, Default)]
enum Catch {
    #[default]
    None,
    Protected,
    Try,
    Handler(Value),
}

#[derive(Default)]
struct FrameExtra {
    varargs: Vec<Value>,
    catch: Catch,
    closing: Vec<usize>,
    rest: Option<Rest>,
}

pub(crate) struct Frame {
    pub(crate) closure: Rc<Closure>,
    pub(crate) base: usize,
    pub(crate) pc: usize,
    ret: usize,
    wanted: i32,
    extra: Option<Box<FrameExtra>>,
}

impl Frame {
    fn varargs(&self) -> &[Value] {
        self.extra.as_ref().map_or(&[], |extra| &extra.varargs)
    }

    fn closing(&self) -> &[usize] {
        self.extra.as_ref().map_or(&[], |extra| &extra.closing)
    }

    pub(crate) fn catches(&self) -> bool {
        self.extra
            .as_ref()
            .is_some_and(|extra| !matches!(extra.catch, Catch::None))
    }

    /// Whether `caller`'s own code called this function, and not a native function it called.
    pub(crate) fn answers(&self, caller: &Frame) -> bool {
        let called = caller
            .pc
            .checked_sub(1)
            .and_then(|pc| caller.closure.proto.code.get(pc));

        called.is_some_and(|instruction| caller.base + arg_a(*instruction) == self.ret)
    }

    fn reports_success(&self) -> bool {
        self.extra
            .as_ref()
            .is_some_and(|extra| matches!(extra.catch, Catch::Protected | Catch::Handler(_)))
    }

    fn catch(&self) -> Catch {
        self.extra
            .as_ref()
            .map_or(Catch::None, |extra| extra.catch.clone())
    }

    fn extra_mut(&mut self) -> &mut FrameExtra {
        self.extra.get_or_insert_with(Box::default)
    }

    fn with(
        closure: Rc<Closure>,
        base: usize,
        ret: usize,
        wanted: i32,
        extra: FrameExtra,
    ) -> Frame {
        let plain = extra.varargs.is_empty() && matches!(extra.catch, Catch::None);

        Frame {
            closure,
            base,
            pc: 0,
            ret,
            wanted,
            extra: (!plain).then(|| Box::new(extra)),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Event {
    Index,
    NewIndex,
    Len,
    Call,
    Eq,
    Add,
    Sub,
    Mul,
    Mod,
    Pow,
    Div,
    Idiv,
    Band,
    Bor,
    Bxor,
    Shl,
    Shr,
    Unm,
    Bnot,
    Lt,
    Le,
    Concat,
    Close,
}

impl Event {
    pub fn name(self) -> &'static str {
        match self {
            Event::Index => "__index",
            Event::NewIndex => "__newindex",
            Event::Len => "__len",
            Event::Call => "__call",
            Event::Eq => "__eq",
            Event::Add => "__add",
            Event::Sub => "__sub",
            Event::Mul => "__mul",
            Event::Mod => "__mod",
            Event::Pow => "__pow",
            Event::Div => "__div",
            Event::Idiv => "__idiv",
            Event::Band => "__band",
            Event::Bor => "__bor",
            Event::Bxor => "__bxor",
            Event::Shl => "__shl",
            Event::Shr => "__shr",
            Event::Unm => "__unm",
            Event::Bnot => "__bnot",
            Event::Lt => "__lt",
            Event::Le => "__le",
            Event::Concat => "__concat",
            Event::Close => "__close",
        }
    }

    fn from_tm(tm: u32) -> Option<Event> {
        Some(match tm {
            8 => Event::Add,
            9 => Event::Sub,
            10 => Event::Mul,
            11 => Event::Mod,
            12 => Event::Pow,
            13 => Event::Div,
            14 => Event::Idiv,
            15 => Event::Band,
            16 => Event::Bor,
            17 => Event::Bxor,
            18 => Event::Shl,
            19 => Event::Shr,
            20 => Event::Unm,
            21 => Event::Bnot,
            _ => return None,
        })
    }

    fn is_bitwise(self) -> bool {
        matches!(
            self,
            Event::Band | Event::Bor | Event::Bxor | Event::Shl | Event::Shr | Event::Bnot
        )
    }
}

pub type Output = Box<dyn FnMut(&[u8])>;

pub struct Vm {
    pub globals: TableRef,
    pub(crate) index_key: (Value, u64),
    newindex_key: (Value, u64),
    len_key: (Value, u64),
    method_key: (Value, u64),
    interner: crate::load::Interner,
    recycled: Vec<Vec<Value>>,
    pub string_meta: Option<TableRef>,
    table_meta: Option<TableRef>,
    pub output: Output,
    pub(crate) stack: Stack,
    pub(crate) frames: Vec<Frame>,
    pub(crate) open: Vec<CellRef>,
    open_top: usize,
    pub(crate) top: usize,
    pub(crate) native_depth: usize,
    pub(crate) pcall: Option<Value>,
    pub(crate) xpcall: Option<Value>,
    pub(crate) yielder: Option<Value>,
    pub(crate) pairs: Option<Value>,
    pub(crate) pending: Option<Pending>,
    in_instruction: bool,
    joined: usize,
    pub(crate) trampolines: Trampolines,
    pub(crate) called_from_native: bool,
    failure: Option<Error>,
    pub(crate) current: usize,
    pub(crate) threads: crate::threads::Threads,
    pub(crate) resumers: Vec<Rc<RefCell<Coroutine>>>,
    pub(crate) main: Rc<RefCell<Coroutine>>,
    pub(crate) fuel: i64,
    pub(crate) work: usize,
    pub(crate) unwindable: bool,
    pausable: bool,
    watched: bool,
    jit_allowed: bool,
    pub(crate) jit: bool,
    pub(crate) intrinsics: Vec<(Value, crate::jit::Intrinsic)>,
    pub(crate) spare: std::mem::MaybeUninit<Value>,
    pub(crate) spare_slot: usize,
    /// How many of its arguments the running quick function leaves in front of its results.
    pub(crate) skipped: usize,
    pub(crate) heap: crate::gc::Heap,
    failing: Option<Failing>,
    hook: Option<Rc<HookFn>>,
    hook_mask: HookMask,
    hook_countdown: u32,
    hook_line: Option<(usize, i32)>,
    in_hook: bool,
    pub(crate) warnings: Option<Vec<u8>>,
    pub(crate) called_once: Vec<(CallSite, Value)>,
    pub(crate) shapes: crate::shape::Known,
    pub(crate) raised: Option<crate::trace::Raised>,
    closed: bool,
}

impl Drop for Vm {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.close();
        }
    }
}

#[derive(Clone)]
pub(crate) struct CallSite {
    proto: Option<ProtoRef>,
    pc: usize,
}

impl PartialEq for CallSite {
    fn eq(&self, other: &CallSite) -> bool {
        self.pc == other.pc
            && match (&self.proto, &other.proto) {
                (Some(left), Some(right)) => ProtoRef::ptr_eq(left, right),
                (left, right) => left.is_none() && right.is_none(),
            }
    }
}

pub type HookFn = dyn Fn(&mut Vm, HookEvent) -> Result<(), Error>;

#[derive(Clone, Copy, Default)]
pub struct HookMask {
    pub count: u32,
    pub lines: bool,
}

/// The hook that another one stands in for.
pub struct ReplacedHook {
    hook: Option<Rc<HookFn>>,
    mask: HookMask,
    countdown: u32,
    line: Option<(usize, i32)>,
    is_running: bool,
    fuel: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookEvent {
    Count,
    Line(i32),
    /// An error was raised, and every function is still on the stack. `Vm::failing` has it.
    Error,
}

/// An error on its way to what catches it.
#[derive(Clone)]
pub struct Failing {
    pub error: Value,
    /// The source of the function that catches the error, when one does.
    pub caught_in: Option<Str>,
}

pub struct FrameInfo {
    pub source: Str,
    pub current_line: i32,
    pub line_defined: i32,
    pub last_line_defined: i32,
    pub is_main: bool,
    pub params: usize,
    pub upvalues: usize,
    pub is_vararg: bool,
}

pub use astral_pluto::chunk_id;

impl Vm {
    pub fn bare() -> Vm {
        Vm::with_interner(crate::load::Interner::default())
    }

    pub(crate) fn with_interner(mut interner: crate::load::Interner) -> Vm {
        let main = Rc::new(RefCell::new(Coroutine {
            id: 0,
            status: Status::Running,
            body: None,
            failure: None,
            state: ThreadState::default(),
            pending: None,
            is_task: false,
            preempted: false,
        }));

        let index_key = hashed_key(&mut interner, Event::Index.name());
        let newindex_key = hashed_key(&mut interner, Event::NewIndex.name());
        let len_key = hashed_key(&mut interner, Event::Len.name());
        let method_key = hashed_key(&mut interner, "__mindex");

        Vm {
            globals: Tracked::new(RefCell::new(Table::default())),
            index_key,
            newindex_key,
            len_key,
            method_key,
            interner,
            recycled: Vec::new(),
            string_meta: None,
            table_meta: None,
            output: Box::new(|bytes| {
                use std::io::Write;
                let _ = std::io::stdout().write_all(bytes);
            }),
            stack: Stack(Vec::with_capacity(1024)),
            frames: Vec::new(),
            open: Vec::new(),
            open_top: 0,
            top: 0,
            native_depth: 0,
            pcall: None,
            xpcall: None,
            yielder: None,
            pairs: None,
            pending: None,
            in_instruction: false,
            joined: 0,
            trampolines: Trampolines::default(),
            called_from_native: false,
            failure: None,
            current: 0,
            threads: crate::threads::Threads::new(&main),
            resumers: Vec::new(),
            main,
            fuel: i64::MAX,
            work: 0,
            unwindable: false,
            pausable: false,
            watched: false,
            jit_allowed: true,
            jit: true,
            intrinsics: Vec::new(),
            spare: std::mem::MaybeUninit::uninit(),
            spare_slot: 0,
            skipped: 0,
            heap: crate::gc::Heap::default(),
            hook: None,
            hook_mask: HookMask::default(),
            hook_countdown: 0,
            hook_line: None,
            in_hook: false,
            warnings: None,
            called_once: Vec::new(),
            shapes: crate::shape::Known::default(),
            raised: None,
            failing: None,
            closed: false,
        }
    }

    pub(crate) fn interned(&mut self, text: &str) -> Value {
        Value::Str(self.interner.intern(text.as_bytes()))
    }

    /// The one string this VM keeps for a name, so that looking it up compares pointers.
    pub fn name(&mut self, bytes: &[u8]) -> Str {
        self.interner.intern(bytes)
    }

    /// A string with these bytes, shared with plugin code that names the same bytes.
    pub fn shared_text(&self, bytes: &[u8]) -> Str {
        self.interner
            .known(bytes)
            .cloned()
            .unwrap_or_else(|| Str::from(bytes))
    }

    pub fn set_global(&mut self, name: &str, value: Value) {
        self.globals.borrow_mut().set_str(name, value);
    }

    pub fn global(&self, name: &str) -> Value {
        self.globals.borrow().get_str(name)
    }

    /// Makes plugin code name library functions with the strings the libraries are keyed by, so
    /// that finding one compares pointers.
    pub(crate) fn share_library_names(&mut self) {
        let globals = self.globals.clone();
        let interner = &mut self.interner;
        globals.borrow_mut().each_name(&mut |name, value| {
            interner.adopt(name);

            if let Kind::Table(library) = value.kind()
                && !Rc::ptr_eq(&library, &globals)
            {
                library
                    .borrow_mut()
                    .each_name(&mut |name, _| interner.adopt(name));
            }
        });
    }

    pub fn new_table(&mut self) -> TableRef {
        let table = Tracked::new(RefCell::new(Table::default()));
        self.heap.track_table(&table);
        table
    }

    fn default_table_meta(&mut self) -> TableRef {
        if let Some(meta) = &self.table_meta {
            return meta.clone();
        }

        let meta = Tracked::new(RefCell::new(Table::default()));
        let library = self.global("table");
        meta.borrow_mut().set_str("__mindex", library);
        self.table_meta = Some(meta.clone());
        meta
    }

    pub fn fresh_table(&mut self, array: usize, hash: usize) -> TableRef {
        self.hold_table(Table::with_capacity(array, hash))
    }

    /// Hands `table` to the program, with the methods that every list has.
    pub(crate) fn hold_table(&mut self, mut table: Table) -> TableRef {
        table.meta = Some(self.default_table_meta());
        let table = Tracked::new(RefCell::new(table));
        self.heap.track_table(&table);
        table
    }

    pub fn load(&mut self, source: &[u8], chunkname: &str) -> Result<Value, Error> {
        let bytecode = astral_pluto::compile(source, chunkname)
            .map_err(|error| Error::message(error.to_string()))?;
        self.load_bytecode(&bytecode)
    }

    pub fn load_bytecode(&mut self, bytecode: &[u8]) -> Result<Value, Error> {
        let proto = crate::load::load(bytecode, &mut self.interner).map_err(Error::message)?;

        Ok(self.main_closure(proto))
    }

    pub(crate) fn main_closure(&mut self, proto: ProtoRef) -> Value {
        let environment = Tracked::new(RefCell::new(Upvalue::Closed(Value::Table(
            self.globals.clone(),
        ))));
        self.heap.track_cell(&environment);
        let mut upvalues = vec![environment];

        for _ in 1..proto.upvalues.len() {
            let empty = Tracked::new(RefCell::new(Upvalue::Closed(Value::Nil)));
            self.heap.track_cell(&empty);
            upvalues.push(empty);
        }

        upvalues.truncate(proto.upvalues.len());
        let closure = Closure::new(proto, upvalues);
        self.heap.track_closure(&closure);

        Value::Lua(closure)
    }

    pub fn metatable(&self, value: &Value) -> Option<TableRef> {
        match value.kind() {
            Kind::Table(table) => table.borrow().meta.clone(),
            Kind::Str(_) => self.string_meta.clone(),
            Kind::Userdata(userdata) => userdata.meta.borrow().clone(),
            _ => None,
        }
    }

    pub fn set_metatable(&mut self, table: &TableRef, meta: Option<TableRef>) {
        let finalized = meta
            .as_ref()
            .is_some_and(|meta| !meta.borrow().get_str("__gc").is_nil());
        table.borrow_mut().meta = meta;

        if finalized {
            self.heap.finalize_later(table);
        }
    }

    #[inline(always)]
    pub(crate) fn raw_settable(&self, table: &Table) -> bool {
        let Some(meta) = &table.meta else {
            return true;
        };

        let Ok(meta) = (unsafe { meta.try_borrow_unguarded() }) else {
            return false;
        };

        if meta.lacks_flag(crate::table::ABSENT_NEWINDEX) {
            return true;
        }

        let (newindex_name, newindex_hash) = &self.newindex_key;
        meta.lacks_slowly(crate::table::ABSENT_NEWINDEX, newindex_name, *newindex_hash)
    }

    /// Whether reading and writing a table's own places never calls a metamethod.
    pub(crate) fn is_plain(&self, table: &Table) -> bool {
        let (index_name, index_hash) = &self.index_key;

        self.raw_settable(table)
            && table.meta.as_ref().is_none_or(|meta| {
                meta.try_borrow().is_ok_and(|meta| {
                    meta.lacks(crate::table::ABSENT_INDEX, index_name, *index_hash)
                })
            })
    }

    pub(crate) fn int_index_fast(&self, object: &Value, index: i64) -> Option<Value> {
        let table = object.table()?;

        let table = table.borrow();
        let value = table.get_int(index);

        if !value.is_nil() {
            return Some(value);
        }

        let Some(meta) = &table.meta else {
            return Some(Value::Nil);
        };

        let (index_name, index_hash) = &self.index_key;
        meta.borrow()
            .lacks(crate::table::ABSENT_INDEX, index_name, *index_hash)
            .then_some(Value::Nil)
    }

    #[inline(always)]
    pub(crate) fn field_fast(
        &self,
        object: &Value,
        key: &Value,
        hash: u64,
        hint: &Hint,
        method: bool,
    ) -> Option<Value> {
        let table = object.table()?;

        let table = unsafe { table.try_borrow_unguarded() }.ok()?;

        if let Some(value) = table.find_hinted(key, hash, hint) {
            return Some(value.duplicate());
        }

        let Some(meta) = &table.meta else {
            return Some(Value::Nil);
        };

        let meta = unsafe { meta.try_borrow_unguarded() }.ok()?;
        let (index_name, index_hash) = &self.index_key;

        match (meta.find_hashed(index_name, *index_hash))
            .as_ref()
            .map(|value| value.kind())
        {
            None if method => None,
            None => Some(Value::Nil),
            Some(Kind::Table(fallback)) => {
                let fallback = unsafe { fallback.try_borrow_unguarded() }.ok()?;

                match fallback.find_hinted(key, hash, hint) {
                    Some(found) => Some(found.duplicate()),
                    None => (!method && fallback.meta.is_none()).then_some(Value::Nil),
                }
            }
            Some(_) => None,
        }
    }

    #[inline(always)]
    pub(crate) fn set_field_fast(
        &self,
        object: &Value,
        key: &Value,
        hash: u64,
        hint: &Hint,
        value: Value,
    ) -> Option<Value> {
        let Some(table) = object.table() else {
            return Some(value);
        };

        let mut table = table.borrow_mut();

        let Err(value) = table.set_existing_hinted(key, hash, hint, value) else {
            return None;
        };

        if self.raw_settable(&table) || table.has_hashed(key, hash) {
            table.set_hashed(key.clone(), hash, value);
            None
        } else {
            Some(value)
        }
    }

    pub fn metamethod(&self, value: &Value, event: Event) -> Value {
        match self.metatable(value) {
            Some(meta) => meta.borrow().get_str(event.name()),
            None => Value::Nil,
        }
    }

    fn method_index(&self, value: &Value) -> Value {
        match self.metatable(value) {
            Some(meta) => meta.borrow().get_str("__mindex"),
            None => Value::Nil,
        }
    }

    pub fn call(&mut self, function: Value, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
        if self.is_too_deep(self.native_depth) {
            return Err(self.runtime_error("stack overflow"));
        }

        let is_outermost = self.native_depth == 0 && self.frames.is_empty();

        if is_outermost {
            self.heap.account.start();
        }

        let in_instruction = std::mem::take(&mut self.in_instruction);
        self.native_depth += 1;
        let result = self.call_inner(function, arguments, in_instruction);
        self.native_depth -= 1;
        self.in_instruction = in_instruction;

        if is_outermost {
            self.finalize_userdata();
            self.heap.account.stop();
        }

        result.map_err(Error::unlocated)
    }

    /// Whether another call inside a native function could run out of the thread's own stack.
    ///
    /// The thread can change while a native function waits, so this asks the one that runs now.
    fn is_too_deep(&self, depth: usize) -> bool {
        depth >= MAX_NATIVE_DEPTH || stack_room::is_short()
    }

    fn call_inner(
        &mut self,
        mut function: Value,
        mut arguments: Vec<Value>,
        in_instruction: bool,
    ) -> Result<Vec<Value>, Error> {
        for _ in 0..100 {
            if let Kind::Native(native) = function.kind() {
                let saved = std::mem::replace(&mut self.called_from_native, true);
                let result = self.call_native(&native, arguments);
                self.called_from_native = saved;
                self.settle_memory()?;

                return match result {
                    Err(Error::Yield(_)) if !in_instruction => {
                        Err(Error::Runtime(Value::str(YIELD_ACROSS_NATIVE)))
                    }
                    Err(Error::Yield(values)) => {
                        let rest = self.rest_of_instruction(self.top);
                        self.pending = Some(Pending::Rest(Box::new(rest)));
                        Err(Error::Yield(values))
                    }
                    other => other,
                };
            }

            if let Kind::Lua(closure) = function.kind() {
                let closure = (*closure).clone();
                let stop = self.frames.len();
                let at = self.top.max(
                    self.frames
                        .last()
                        .map_or(0, |frame| frame.base + frame.closure.proto.max_stack),
                );
                self.ensure_stack(at + arguments.len() + 1)?;
                let count = arguments.len();

                for (offset, argument) in arguments.into_iter().enumerate() {
                    self.stack[at + offset] = argument;
                }

                self.push_frame(closure, at, count, at, -1, Catch::None)?;
                let saved_top = self.top;
                let is_pausable = self.pausable && stop == 0 && self.native_depth == 1;
                let result = self.execute(stop, is_pausable || in_instruction);

                if !matches!(result, Err(Error::Yield(_))) {
                    self.top = saved_top;
                } else if in_instruction {
                    let rest = self.rest_of_instruction(saved_top);
                    self.frames[stop].extra_mut().rest = Some(rest);
                }

                return result;
            }

            let handler = self.metamethod(&function, Event::Call);

            if handler.is_nil() {
                return Err(self
                    .runtime_error(&format!("attempt to call a {} value", function.type_name())));
            }

            arguments.insert(0, std::mem::replace(&mut function, handler));
        }

        Err(self.runtime_error("'__call' chain too long; possible loop"))
    }

    fn rest_of_instruction(&self, top: usize) -> Rest {
        Rest {
            top,
            step: Step::Result(self.joined),
        }
    }

    /// Lets a metamethod that `work` calls pause the coroutine in the middle of an instruction.
    fn pausing<T>(&mut self, yieldable: bool, work: impl FnOnce(&mut Vm) -> T) -> T {
        self.in_instruction = yieldable;
        let outcome = work(self);
        self.in_instruction = false;
        outcome
    }

    /// Does what an instruction still had to do when the metamethod it called paused.
    fn finish(&mut self, rest: Rest, results: Vec<Value>) -> Result<(), Error> {
        self.top = rest.top;

        let joining = match rest.step {
            Step::Close(None) => {
                let frame = self.frames.last_mut().expect("the closing function");
                frame.pc -= 1;
                return Ok(());
            }
            Step::Close(Some(error)) => return self.unwind(0, error, true),
            Step::Result(joining) => joining,
        };

        let frame = self.frames.last_mut().expect("the interrupted function");
        let code = &frame.closure.proto.code;
        let instruction = code[frame.pc - 1];
        let ra = frame.base + arg_a(instruction);

        match opcode(instruction) {
            OP_LT | OP_LE | OP_EQ | OP_LTI | OP_LEI | OP_GTI | OP_GEI => {
                let is_true = results.first().is_some_and(Value::truthy);

                if is_true != arg_k(instruction) {
                    frame.pc += 1;
                }

                Ok(())
            }
            OP_MMBIN | OP_MMBINI | OP_MMBINK => {
                let destination = frame.base + arg_a(code[frame.pc - 2]);
                self.place_results(results, destination, 1)
            }
            OP_SETTABUP | OP_SETTABLE | OP_SETI | OP_SETFIELD => Ok(()),
            OP_TFORCALL => self.place_results(results, ra + 3, arg_c(instruction) as i32),
            OP_CONCAT => {
                let mut values = self.stack[ra..ra + joining].to_vec();
                values.push(results.into_iter().next().unwrap_or_default());
                let joined = self.pausing(true, |vm| vm.concat(&values))?;
                self.stack[ra].store(joined);
                Ok(())
            }
            _ => self.place_results(results, ra, 1),
        }
    }

    /// The `__pairs` of what `pairs` is called on, when it is one that can pause.
    fn pairs_handler(&self, function: &Value, ra: usize, count: usize) -> Option<Value> {
        let is_pairs = self
            .pairs
            .as_ref()
            .is_some_and(|pairs| pairs.is_same(function));

        if !is_pairs || count == 0 {
            return None;
        }

        let handler = self
            .metatable(&self.stack[ra + 1])?
            .borrow()
            .get_str("__pairs");
        let can_pause = matches!(handler.kind(), Kind::Lua(_)) || self.may_pause(&handler);

        can_pause.then_some(handler)
    }

    /// Whether a function given to `pcall` can pause, which is not a Lua function itself.
    fn target_may_pause(&self, target: &Value) -> bool {
        self.may_pause(target)
            || !matches!(target.kind(), Kind::Native(_))
                && !self.metamethod(target, Event::Call).is_nil()
    }

    /// Whether calling this native function can pause the coroutine that calls it.
    fn may_pause(&self, function: &Value) -> bool {
        self.protects(function)
            || self
                .yielder
                .as_ref()
                .is_some_and(|yielder| yielder.is_same(function))
    }

    /// Calls a native function from a function of its own, which stays behind while it is paused.
    fn push_trampoline(&mut self, function: Value, arguments: Vec<Value>) -> Result<(), Error> {
        let trampoline = self.trampoline(CALL)?;
        let count = arguments.len() + 1;
        self.ensure_stack(count + 1)?;

        for (offset, value) in [function].into_iter().chain(arguments).enumerate() {
            self.stack[offset].store(value);
        }

        self.push_frame(trampoline, 0, count, 0, -1, Catch::None)
    }

    #[inline(always)]
    fn ensure_stack(&mut self, size: usize) -> Result<(), Error> {
        if self.stack.len() >= size {
            return Ok(());
        }

        self.grow_stack(size)
    }

    #[cold]
    #[inline(never)]
    fn grow_stack(&mut self, size: usize) -> Result<(), Error> {
        if size > MAX_STACK {
            return Err(self.runtime_error("stack overflow"));
        }

        self.stack.resize(size, Value::Nil);

        Ok(())
    }

    #[inline(always)]
    fn recycle(&mut self, mut values: Vec<Value>) {
        if values.capacity() > 0 && values.capacity() <= 64 && self.recycled.len() < 16 {
            values.clear();
            self.recycled.push(values);
        }
    }

    pub(crate) fn quick_argument(&self, base: usize, count: usize, index: usize) -> Option<&Value> {
        if index < count {
            self.stack.get(base + index)
        } else {
            None
        }
    }

    pub(crate) fn quick_put(&mut self, at: usize, value: Value) -> Result<(), Error> {
        self.ensure_stack(at + 1)?;
        self.stack[at].store(value);
        Ok(())
    }

    /// Calls a native function's quick form on arguments that already sit on the stack.
    pub(crate) fn call_quickly(
        &mut self,
        function: &Value,
        base: usize,
        count: usize,
        wanted: i32,
    ) -> bool {
        let Kind::Native(native) = function.kind() else {
            return false;
        };

        if origins::is_on() && origins::needs_place(&native, &self.stack[base..base + count]) {
            return false;
        }

        let native = (*native).clone();

        native
            .quick
            .as_ref()
            .is_some_and(|quick| self.call_quick(&native, quick, base, count, base - 1, wanted))
    }

    #[inline(always)]
    fn call_native(&mut self, native: &Native, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
        let _marks = marks::enter(native, &arguments);
        let _origins = origins::enter(&self.frames, native, &arguments);
        let receiver = marks::receiver(&arguments);
        let changed = origins::receiver(&arguments);
        let outcome = (native.call)(self, arguments);
        marks::keep(receiver.as_deref());
        origins::keep(changed.as_deref());

        outcome
    }

    /// Calls a native function from the fast loop. A failure waits in `failure` for the full
    /// interpreter, which runs the same instruction again and knows how to raise it.
    pub(crate) fn call_native_quickly(
        &mut self,
        function: &Value,
        base: usize,
        count: usize,
        wanted: i32,
        pc: usize,
    ) -> bool {
        if self.is_too_deep(self.native_depth) || self.protects(function) {
            return false;
        }

        let Kind::Native(native) = function.kind() else {
            return false;
        };

        let native = (*native).clone();
        self.sync_pc(pc + 1);
        self.native_depth += 1;
        let saved = std::mem::replace(&mut self.called_from_native, false);
        let outcome = self.call_from_stack(&native, base, count);
        self.called_from_native = saved;
        self.native_depth -= 1;

        let placed = outcome.and_then(|returned| match returned {
            Returned::OnStack(produced) => self.settle_results(base, produced, base - 1, wanted),
            Returned::Values(results) => self.place_results(results, base - 1, wanted),
        });

        if let Err(error) = placed {
            self.failure = Some(error);
            return false;
        }

        if self.heap.account.is_over() {
            self.fuel = 0;
        }

        true
    }

    /// Whether this is `pcall` or `xpcall`, whose frames only the full interpreter makes.
    fn protects(&self, function: &Value) -> bool {
        [&self.pcall, &self.xpcall]
            .into_iter()
            .flatten()
            .any(|protector| protector.is_same(function))
    }

    fn call_from_stack(
        &mut self,
        native: &Native,
        base: usize,
        count: usize,
    ) -> Result<Returned, Error> {
        if let Some(host) = &native.host {
            return self
                .call_host(native, host, base, count)
                .map(Returned::OnStack);
        }

        let arguments = self.arguments_from(base, count);
        self.call_native(native, arguments).map(Returned::Values)
    }

    /// One step of a generic `for` over a built-in iterator, whose state sits at `at`. The values
    /// are as they were when it declines.
    pub(crate) fn iterate_quickly(&mut self, at: usize, wanted: i32) -> bool {
        let native = match self.stack[at].kind() {
            Kind::Native(native) if native.quick.is_some() => (*native).clone(),
            _ => return false,
        };

        let Some(quick) = &native.quick else {
            return false;
        };

        self.stack[at + 4] = self.stack[at + 1].clone();
        self.stack[at + 5] = std::mem::take(&mut self.stack[at + 3]);

        let stepped = self.call_quick(&native, quick, at + 4, 2, at + 3, wanted);

        if !stepped {
            self.stack[at + 3] = self.stack[at + 5].clone();
        }

        stepped
    }

    /// A method from the library of an object's type, for a string or a table without a class.
    pub(crate) fn library_method(
        &self,
        object: &Value,
        key: &Value,
        hash: u64,
        hint: &Hint,
    ) -> Option<Value> {
        let (index_name, index_hash) = &self.index_key;
        let (method_name, method_hash) = &self.method_key;

        let library = match object.kind() {
            Kind::Table(table) => {
                let table = table.borrow();
                let meta = table.meta.as_ref()?.borrow();

                if table.find_hashed(key, hash).is_some()
                    || meta.find_hashed(index_name, *index_hash).is_some()
                {
                    return None;
                }

                meta.find_hashed(method_name, *method_hash)?.duplicate()
            }
            Kind::Str(_) => {
                let meta = self.string_meta.as_ref()?.borrow();
                meta.find_hashed(index_name, *index_hash)?.duplicate()
            }
            _ => return None,
        };

        let Kind::Table(library) = library.kind() else {
            return None;
        };

        let library = library.borrow();

        library.find_hinted(key, hash, hint).map(Value::duplicate)
    }

    /// Joins strings and whole numbers, or declines.
    pub(crate) fn concat_quickly(&mut self, at: usize, count: usize) -> bool {
        let Some(length) = plain_length(&self.stack[at..at + count]) else {
            return false;
        };

        if origins::is_on() && origins::needs_place_to_join(&self.stack[at..at + count]) {
            return false;
        }

        if self.charge_result(length).is_err() {
            return false;
        }

        let joined = concat_plain(&self.stack[at..at + count], length);
        self.stack[at].store(joined);
        true
    }

    fn call_quick(
        &mut self,
        native: &Native,
        quick: &QuickFn,
        base: usize,
        count: usize,
        destination: usize,
        wanted: i32,
    ) -> bool {
        let produced = {
            let arguments = &self.stack[base..base + count];
            let _marks = marks::enter(native, arguments);
            let _origins = origins::enter(&self.frames, native, arguments);
            quick(self, base, count)
        };

        let Ok(produced) = produced else {
            return false;
        };

        if produced == FALLBACK {
            return false;
        }

        let first = base + std::mem::take(&mut self.skipped);

        if self
            .settle_results(first, produced, destination, wanted)
            .is_err()
        {
            return false;
        }

        if self.heap.account.is_over() {
            self.fuel = 0;
        }

        true
    }

    /// Moves `produced` results from `base` to `destination`, cut or filled to what was wanted.
    #[inline(always)]
    fn settle_results(
        &mut self,
        base: usize,
        produced: usize,
        destination: usize,
        wanted: i32,
    ) -> Result<(), Error> {
        if produced == 1 && wanted == 1 && destination < base {
            let value = std::mem::take(&mut self.stack[base]);
            self.stack[destination].store(value);
            return Ok(());
        }

        let kept = if wanted < 0 {
            produced
        } else {
            wanted as usize
        };

        self.ensure_stack(destination.max(base) + kept.max(produced) + 1)?;

        for offset in 0..kept {
            let value = if offset < produced {
                std::mem::take(&mut self.stack[base + offset])
            } else {
                Value::Nil
            };

            self.stack[destination + offset].store(value);
        }

        for offset in kept..produced {
            self.stack[base + offset].store(Value::Nil);
        }

        if wanted < 0 {
            self.top = destination + kept;
        }

        Ok(())
    }

    /// Hands a host function's arguments to its own stack, leaving nil behind.
    pub fn take_arguments(&mut self, base: usize, count: usize, into: &mut Vec<Value>) {
        into.extend(
            self.stack[base..base + count]
                .iter_mut()
                .map(std::mem::take),
        );
    }

    /// Lays a host function's results where its arguments were.
    pub fn leave_results(
        &mut self,
        base: usize,
        results: impl ExactSizeIterator<Item = Value>,
    ) -> Result<usize, Error> {
        let count = results.len();
        self.ensure_stack(base + count)?;

        for (slot, value) in self.stack[base..].iter_mut().zip(results) {
            slot.store(value);
        }

        Ok(count)
    }

    fn call_host(
        &mut self,
        native: &Native,
        host: &QuickFn,
        base: usize,
        count: usize,
    ) -> Result<usize, Error> {
        let arguments = &self.stack[base..base + count];
        let _marks = marks::enter(native, arguments);
        let _origins = origins::enter(&self.frames, native, arguments);
        let receiver = marks::receiver(arguments);
        let changed = origins::receiver(arguments);
        let outcome = host(self, base, count);
        marks::keep(receiver.as_deref());
        origins::keep(changed.as_deref());

        outcome
    }

    fn arguments_from(&mut self, start: usize, count: usize) -> Vec<Value> {
        let mut arguments = self.recycled.pop().unwrap_or_default();
        arguments.extend_from_slice(&self.stack[start..start + count]);
        arguments
    }

    #[inline(always)]
    pub(crate) fn enter_lua(
        &mut self,
        callee: Rc<Closure>,
        function_slot: usize,
        count: usize,
        wanted: i32,
        caller_pc: usize,
    ) -> Result<(), Rc<Closure>> {
        let proto = &callee.proto;
        let base = function_slot + 1;
        let size = base + proto.quick_size;
        let depth = self.frames.len();

        if count > u8::MAX as usize
            || depth == 0
            || depth == self.frames.capacity()
            || self.stack.len() < size
        {
            return Err(callee);
        }

        if count < proto.params {
            for index in base + count..base + proto.params {
                let slot = &mut self.stack[index];

                if !slot.is_scalar() {
                    return Err(callee);
                }

                unsafe { std::ptr::write(slot, Value::Nil) };
            }
        }

        unsafe {
            let length = depth;
            (*self.frames.as_mut_ptr().add(length - 1)).pc = caller_pc;
            std::ptr::write(
                self.frames.as_mut_ptr().add(length),
                Frame {
                    closure: callee,
                    base,
                    pc: 0,
                    ret: function_slot,
                    wanted,
                    extra: None,
                },
            );
            self.frames.set_len(length + 1);
        }

        Ok(())
    }

    #[inline(always)]
    pub(crate) fn frame_view(&mut self) -> (*const Closure, usize, usize) {
        let frame = unsafe { self.frames.last().unwrap_unchecked() };
        (Rc::as_ptr(&frame.closure), frame.base, frame.pc)
    }

    fn push_frame(
        &mut self,
        closure: Rc<Closure>,
        base: usize,
        count: usize,
        ret: usize,
        wanted: i32,
        catch: Catch,
    ) -> Result<(), Error> {
        if self.frames.len() >= MAX_FRAMES {
            return Err(self.runtime_error("stack overflow"));
        }

        let proto = &closure.proto;
        let params = proto.params;
        let max_stack = proto.max_stack;
        let vararg = proto.flag & (crate::load::PF_VAHID | PF_VATAB) != 0;
        let vatab = proto.flag & PF_VATAB != 0;
        self.ensure_stack(base + max_stack.max(count).max(REGISTER_REACH) + 1)?;
        let mut varargs = Vec::new();

        if vararg && count > params {
            varargs = self.stack[base + params..base + count].to_vec();
        }

        for slot in &mut self.stack[base + count.min(params)..base + params] {
            slot.store(Value::Nil);
        }

        if vatab {
            let table = self.fresh_table(varargs.len(), 1);

            {
                let mut table = table.borrow_mut();
                table.set_str("n", Value::Int(varargs.len() as i64));

                for (index, value) in varargs.drain(..).enumerate() {
                    let _ = table.set(Value::Int(index as i64 + 1), value);
                }
            }

            self.stack[base + params] = Value::Table(table);
        }

        if self.frames.len() == self.frames.capacity() {
            let grown = (self.frames.capacity() * 2).clamp(8, MAX_FRAMES);
            self.frames.reserve_exact(grown - self.frames.len());
        }

        self.frames.push(Frame::with(
            closure,
            base,
            ret,
            wanted,
            FrameExtra {
                varargs,
                catch,
                closing: Vec::new(),
                rest: None,
            },
        ));

        Ok(())
    }

    /// Puts the running line in front of an error that has none.
    fn placed(&self, error: Error) -> Error {
        match error {
            Error::Native(message) => self.runtime_error(&message),
            other => other,
        }
    }

    pub fn runtime_error(&self, message: &str) -> Error {
        Error::Runtime(Value::str(&self.located(message, 1)))
    }

    pub fn located(&self, message: &str, level: usize) -> String {
        match self.where_at(level) {
            Some(position) => format!("{position} {message}"),
            None => message.to_owned(),
        }
    }

    pub fn where_at(&self, level: usize) -> Option<String> {
        if level == 0 || level > self.frames.len() {
            return None;
        }

        let crossed_native =
            (1..level).any(|step| self.frames[self.frames.len() - step].reports_success());

        if crossed_native {
            return None;
        }

        let frame = &self.frames[self.frames.len() - level];
        let proto = &frame.closure.proto;
        let line = proto.running_line(frame.pc)?;

        Some(format!("{}:{line}:", chunk_id(&proto.source)))
    }

    #[inline(always)]
    pub(crate) fn upvalue_value(&self, cell: &CellRef) -> Value {
        if let Ok(upvalue) = unsafe { cell.try_borrow_unguarded() } {
            match upvalue {
                Upvalue::Closed(value) => return value.duplicate(),
                Upvalue::Open(thread, index) if *thread == self.current => {
                    return self.stack[*index].duplicate();
                }
                Upvalue::Open(..) => {}
            }
        }

        self.upvalue_get(cell)
    }

    pub(crate) fn upvalue_get(&self, cell: &CellRef) -> Value {
        match &*cell.borrow() {
            Upvalue::Closed(value) => value.clone(),
            Upvalue::Open(thread, index) if *thread == self.current => self.stack[*index].clone(),
            Upvalue::Open(thread, index) => self
                .thread(*thread)
                .map(|thread| {
                    thread
                        .borrow()
                        .state
                        .stack
                        .get(*index)
                        .cloned()
                        .unwrap_or_default()
                })
                .unwrap_or_default(),
        }
    }

    pub(crate) fn thread(&self, id: usize) -> Option<Rc<RefCell<Coroutine>>> {
        self.threads.get(id)
    }

    fn upvalue_set(&mut self, cell: &CellRef, value: Value) {
        let (thread, index) = match &mut *cell.borrow_mut() {
            Upvalue::Closed(slot) => {
                *slot = value;
                return;
            }
            Upvalue::Open(thread, index) => (*thread, *index),
        };

        if thread == self.current {
            self.stack[index] = value;
        } else if let Some(thread) = self.thread(thread)
            && let Some(slot) = thread.borrow_mut().state.stack.get_mut(index)
        {
            *slot = value;
        }
    }

    fn find_upvalue(&mut self, index: usize) -> CellRef {
        for cell in self.open.iter().rev() {
            if let Upvalue::Open(_, at) = *cell.borrow() {
                if at == index {
                    return cell.clone();
                }

                if at < index {
                    break;
                }
            }
        }

        let cell = Tracked::new(RefCell::new(Upvalue::Open(self.current, index)));
        self.heap.track_cell(&cell);
        let position = self
            .open
            .iter()
            .position(|open| matches!(*open.borrow(), Upvalue::Open(_, at) if at > index))
            .unwrap_or(self.open.len());
        self.open.insert(position, cell.clone());
        self.track_open_top();
        cell
    }

    fn track_open_top(&mut self) {
        self.open_top = match self.open.last() {
            None => 0,
            Some(cell) => match unsafe { cell.try_borrow_unguarded() } {
                Ok(Upvalue::Open(_, index)) => index + 1,
                _ => usize::MAX,
            },
        };
    }

    #[inline(always)]
    fn close_upvalues(&mut self, level: usize) {
        if self.open_top > level {
            self.close_upvalues_slowly(level);
        }
    }

    #[inline(never)]
    fn close_upvalues_slowly(&mut self, level: usize) {
        while let Some(cell) = self.open.last() {
            let Upvalue::Open(_, index) = *cell.borrow() else {
                self.open.pop();
                continue;
            };

            if index < level {
                break;
            }

            let value = self.stack[index].clone();
            *cell.borrow_mut() = Upvalue::Closed(value);
            self.open.pop();
        }

        self.track_open_top();
    }

    fn close_variables(
        &mut self,
        level: usize,
        error: Option<Value>,
        yieldable: bool,
    ) -> Result<(), Error> {
        let mut pending_error = error;

        while let Some(frame) = self.frames.last_mut() {
            let Some(&slot) = frame.closing().last() else {
                break;
            };

            if slot < level {
                break;
            }

            frame.extra_mut().closing.pop();
            let value = self.stack[slot].clone();

            let (handler, arguments) = if matches!(value.kind(), Kind::Lua(_)) {
                (value, Vec::new())
            } else {
                let arguments = [value.clone()].into_iter().chain(pending_error.clone());
                (self.metamethod(&value, Event::Close), arguments.collect())
            };

            let boundary = self.frames.len();
            let outcome = self.pausing(yieldable, |vm| vm.call(handler, arguments));

            if matches!(outcome, Err(Error::Yield(_))) {
                self.close_later(boundary, pending_error);
                return outcome.map(drop);
            }

            if let Err(error) = outcome {
                pending_error = Some(error.value());
            }
        }

        self.close_upvalues(level);

        match pending_error {
            Some(value) if !value.is_nil() => Err(Error::Runtime(value)),
            _ => Ok(()),
        }
    }

    /// Notes that closing goes on when the handler that paused returns.
    fn close_later(&mut self, boundary: usize, error: Option<Value>) {
        let rest = match self.frames.get_mut(boundary) {
            Some(frame) => frame.extra_mut().rest.as_mut(),
            None => match &mut self.pending {
                Some(Pending::Rest(rest)) => Some(&mut **rest),
                _ => None,
            },
        };

        if let Some(rest) = rest {
            rest.step = Step::Close(error);
        }
    }

    pub fn index(&mut self, object: &Value, key: &Value) -> Result<Value, Error> {
        self.index_with(object, key, false)
    }

    fn index_with(&mut self, object: &Value, key: &Value, method: bool) -> Result<Value, Error> {
        let mut current = object.clone();

        for _ in 0..2000 {
            let handler = match current.kind() {
                Kind::Table(table) => {
                    let table = table.borrow();
                    let value = table.get(key);

                    if !value.is_nil() {
                        return Ok(value);
                    }

                    let Some(meta) = &table.meta else {
                        return Ok(Value::Nil);
                    };

                    let meta = meta.borrow();
                    let handler = meta.get_str("__index");

                    if handler.is_nil() && method {
                        meta.get_str("__mindex")
                    } else {
                        handler
                    }
                }
                Kind::Str(text) => {
                    if let Kind::Int(position) = key.kind() {
                        let length = text.len() as i64;

                        let position = if position < 0 {
                            position + length + 1
                        } else {
                            position
                        };

                        if position < 1 || position > length {
                            return Ok(Value::Nil);
                        }

                        return Ok(Value::bytes(
                            &text[position as usize - 1..position as usize],
                        ));
                    }

                    let handler = self.metamethod(&current, Event::Index);

                    if handler.is_nil() && method {
                        self.method_index(&current)
                    } else {
                        handler
                    }
                }
                _ => {
                    let handler = self.metamethod(&current, Event::Index);

                    let handler = if handler.is_nil() && method {
                        self.method_index(&current)
                    } else {
                        handler
                    };

                    if handler.is_nil() {
                        return Err(Error::message(format!(
                            "attempt to index a {} value",
                            current.type_name()
                        )));
                    }

                    handler
                }
            };

            if handler.is_nil() {
                return Ok(Value::Nil);
            }

            if matches!(handler.kind(), Kind::Lua(_) | Kind::Native(_)) {
                let mut results = self.call(handler, vec![current, key.clone()])?;
                return Ok(if results.is_empty() {
                    Value::Nil
                } else {
                    results.swap_remove(0)
                });
            }

            current = handler;
        }

        Err(Error::message("'__index' chain too long; possible loop"))
    }

    pub fn set_index(&mut self, object: &Value, key: Value, value: Value) -> Result<(), Error> {
        let mut current = object.clone();

        for _ in 0..2000 {
            let handler = match current.kind() {
                Kind::Table(table) => {
                    if self.raw_settable(&table.borrow()) {
                        return table.borrow_mut().set(key, value).map_err(Error::message);
                    }

                    let is_new = table.borrow().get(&key).is_nil();
                    let meta = table.borrow().meta.clone().filter(|_| is_new);
                    let handler =
                        meta.map_or(Value::Nil, |meta| meta.borrow().get_str("__newindex"));

                    if handler.is_nil() {
                        return table.borrow_mut().set(key, value).map_err(Error::message);
                    }

                    handler
                }
                _ => {
                    let handler = self.metamethod(&current, Event::NewIndex);

                    if handler.is_nil() {
                        return Err(Error::message(format!(
                            "attempt to index a {} value",
                            current.type_name()
                        )));
                    }

                    handler
                }
            };

            if matches!(handler.kind(), Kind::Lua(_) | Kind::Native(_)) {
                self.call(handler, vec![current, key, value])?;
                return Ok(());
            }

            current = handler;
        }

        Err(Error::message("'__newindex' chain too long; possible loop"))
    }

    pub fn equals(&mut self, left: &Value, right: &Value) -> Result<bool, Error> {
        if left.raw_equals(right) {
            return Ok(true);
        }

        let (Kind::Table(_), Kind::Table(_)) = (left.kind(), right.kind()) else {
            return Ok(false);
        };

        let mut handler = self.metamethod(left, Event::Eq);

        if handler.is_nil() {
            handler = self.metamethod(right, Event::Eq);
        }

        if handler.is_nil() {
            return Ok(false);
        }

        let results = self.call(handler, vec![left.clone(), right.clone()])?;
        Ok(results.first().is_some_and(Value::truthy))
    }

    pub fn less_than(&mut self, left: &Value, right: &Value) -> Result<bool, Error> {
        if let Some(result) = numeric_less(left, right, false) {
            return Ok(result);
        }

        if let (Kind::Str(a), Kind::Str(b)) = (left.kind(), right.kind()) {
            return Ok(*a < *b);
        }

        self.compare_with(left, right, Event::Lt)
    }

    pub fn less_equal(&mut self, left: &Value, right: &Value) -> Result<bool, Error> {
        if let Some(result) = numeric_less(left, right, true) {
            return Ok(result);
        }

        if let (Kind::Str(a), Kind::Str(b)) = (left.kind(), right.kind()) {
            return Ok(*a <= *b);
        }

        self.compare_with(left, right, Event::Le)
    }

    fn compare_with(&mut self, left: &Value, right: &Value, event: Event) -> Result<bool, Error> {
        let mut handler = self.metamethod(left, event);

        if handler.is_nil() {
            handler = self.metamethod(right, event);
        }

        if handler.is_nil() {
            let (a, b) = (left.type_name(), right.type_name());
            return Err(Error::message(if a == b {
                format!("attempt to compare two {a} values")
            } else {
                format!("attempt to compare {a} with {b}")
            }));
        }

        let results = self.call(handler, vec![left.clone(), right.clone()])?;
        Ok(results.first().is_some_and(Value::truthy))
    }

    #[inline(always)]
    pub(crate) fn length_fast(&self, value: &Value) -> Option<i64> {
        match value.kind() {
            Kind::Str(text) => Some(text.len() as i64),
            Kind::Table(table) => {
                let table = unsafe { table.try_borrow_unguarded() }.ok()?;

                let plain = match &table.meta {
                    None => true,
                    Some(meta) => {
                        let (len_name, len_hash) = &self.len_key;
                        meta.borrow()
                            .lacks(crate::table::ABSENT_LEN, len_name, *len_hash)
                    }
                };

                plain.then(|| table.length())
            }
            _ => None,
        }
    }

    pub fn length(&mut self, value: &Value) -> Result<Value, Error> {
        if let Kind::Str(text) = value.kind() {
            return Ok(Value::Int(text.len() as i64));
        }

        let handler = self.metamethod(value, Event::Len);

        if !handler.is_nil() {
            let mut results = self.call(handler, vec![value.clone(), value.clone()])?;
            return Ok(if results.is_empty() {
                Value::Nil
            } else {
                results.swap_remove(0)
            });
        }

        match value.kind() {
            Kind::Table(table) => Ok(Value::Int(table.borrow().length())),
            _ => Err(Error::message(format!(
                "attempt to get length of a {} value",
                value.type_name()
            ))),
        }
    }

    pub fn arithmetic(
        &mut self,
        event: Event,
        left: &Value,
        right: &Value,
    ) -> Result<Value, Error> {
        if let Some(result) = arith(event, left, right)? {
            return Ok(result);
        }

        let coerced = (left.to_number(), right.to_number());

        if let (Some(a), Some(b)) = &coerced
            && let (Kind::Str(_), _) | (_, Kind::Str(_)) = (left.kind(), right.kind())
            && let Some(result) = arith(event, a, b)?
        {
            return Ok(result);
        }

        let mut handler = self.metamethod(left, event);
        let string_involved = !event.is_bitwise()
            && (matches!(left.kind(), Kind::Str(_)) || matches!(right.kind(), Kind::Str(_)));

        if handler.is_nil() && string_involved {
            let right_handler = self.metamethod(right, event);

            if matches!(right.kind(), Kind::Str(_)) || right_handler.is_nil() {
                let operation = &event.name()[2..];
                return Err(Error::message(format!(
                    "attempt to {operation} a '{}' with a '{}'",
                    left.type_name(),
                    right.type_name()
                )));
            }

            handler = right_handler;
        }

        if handler.is_nil() {
            handler = self.metamethod(right, event);
        }

        if handler.is_nil() {
            let culprit = if event.is_bitwise() {
                if let (Some(_), Some(_)) = coerced {
                    return Err(Error::message(NO_INTEGER));
                }

                if left.to_number().is_none() {
                    left
                } else {
                    right
                }
            } else if left.to_number().is_none() {
                left
            } else {
                right
            };

            let action = if event.is_bitwise() {
                "perform bitwise operation on"
            } else {
                "perform arithmetic on"
            };

            return Err(Error::message(format!(
                "attempt to {action} a {} value",
                culprit.type_name()
            )));
        }

        let mut results = self.call(handler, vec![left.clone(), right.clone()])?;
        Ok(if results.is_empty() {
            Value::Nil
        } else {
            results.swap_remove(0)
        })
    }

    pub fn concat(&mut self, values: &[Value]) -> Result<Value, Error> {
        let mut accumulator = values[values.len() - 1].clone();

        for (left, value) in values[..values.len() - 1].iter().enumerate().rev() {
            self.joined = left;
            accumulator = self.concat_pair(value, &accumulator)?;
        }

        Ok(accumulator)
    }

    fn concat_pair(&mut self, left: &Value, right: &Value) -> Result<Value, Error> {
        if let (Some(a), Some(b)) = (concat_bytes(left), concat_bytes(right)) {
            self.reserve(a.len() + b.len())?;
            let mut joined = Vec::with_capacity(a.len() + b.len());
            joined.extend_from_slice(&a);
            joined.extend_from_slice(&b);
            let marks = Str::marks(&a) | Str::marks(&b);
            let joined = Value::Str(Str::copied(&joined, marks));
            origins::joined_pair(&self.frames, left, right, &joined);

            return Ok(joined);
        }

        let mut handler = self.metamethod(left, Event::Concat);

        if handler.is_nil() {
            handler = self.metamethod(right, Event::Concat);
        }

        if handler.is_nil() {
            let culprit = if concat_bytes(left).is_none() {
                left
            } else {
                right
            };

            return Err(Error::message(format!(
                "attempt to concatenate a {} value",
                culprit.type_name()
            )));
        }

        let mut results = self.call(handler, vec![left.clone(), right.clone()])?;
        Ok(if results.is_empty() {
            Value::Nil
        } else {
            results.swap_remove(0)
        })
    }

    pub fn tostring(&mut self, value: &Value) -> Result<Value, Error> {
        if let Kind::Str(_) = value.kind() {
            return Ok(value.clone());
        }

        let meta = self.metatable(value);

        if let Some(meta) = meta {
            let custom = meta.borrow().get_str("__tostring");

            if !custom.is_nil() {
                let mut results = self.call(custom, vec![value.clone()])?;

                let result = if results.is_empty() {
                    Value::Nil
                } else {
                    results.swap_remove(0)
                };

                return match result.kind() {
                    Kind::Str(_) => Ok(result),
                    Kind::Int(_) | Kind::Float(_) => Ok(Value::str(&number_text(&result))),
                    _ => Err(Error::message("'__tostring' must return a string")),
                };
            }

            if let Kind::Str(name) = meta.borrow().get_str("__name").kind()
                && let Kind::Table(_) = value.kind()
            {
                return Ok(Value::str(&format!(
                    "{}: 0x{:x}",
                    String::from_utf8_lossy(&name),
                    value.identity()
                )));
            }
        }

        Ok(Value::str(&display(value)))
    }

    fn describe(&self, register: usize) -> String {
        let Some(frame) = self.frames.last() else {
            return String::new();
        };

        let proto = &frame.closure.proto;
        let mut pc = frame.pc.saturating_sub(1);

        if matches!(opcode(proto.code[pc]), OP_MMBIN | OP_MMBINI | OP_MMBINK) {
            pc = pc.saturating_sub(1);
        }

        match describe_register(proto, pc, register) {
            Some(text) => format!(" ({text})"),
            None => String::new(),
        }
    }

    /// Names what the loop runs over whose iterator is in `register`.
    fn describe_looped(&self, register: usize) -> String {
        let Some(frame) = self.frames.last() else {
            return String::new();
        };

        let proto = &frame.closure.proto;
        let call = frame.pc.saturating_sub(1);

        (0..call)
            .rev()
            .find(|at| {
                let instruction = proto.code[*at];
                opcode(instruction) == OP_TFORPREP && at + 1 + arg_bx(instruction) == call
            })
            .and_then(|start| {
                let at = last_write(proto, start, register)?;

                if opcode(proto.code[at]) == OP_CALL {
                    let callee = describe_register(proto, at, register)?;
                    return Some(format!("result of {callee}"));
                }

                describe_written(proto, at)
            })
            .map_or_else(String::new, |text| format!(" ({text})"))
    }

    fn describe_upvalue(&self, index: usize) -> String {
        let Some(frame) = self.frames.last() else {
            return String::new();
        };

        match frame
            .closure
            .proto
            .upvalues
            .get(index)
            .and_then(|upvalue| upvalue.name.as_ref())
        {
            Some(name) => format!(" (upvalue '{}')", String::from_utf8_lossy(name)),
            None => String::new(),
        }
    }

    pub fn set_jit(&mut self, on: bool) {
        self.jit_allowed = on;
        self.jit = on && !self.counts_only();
    }

    pub fn set_hook(&mut self, hook: Option<Rc<HookFn>>, mask: HookMask) {
        self.hook_mask = if hook.is_some() {
            mask
        } else {
            HookMask::default()
        };

        self.hook = hook;
        self.watched = self.hook.is_some() && self.hook_mask.lines;
        self.jit = self.jit_allowed && !self.counts_only();

        self.fuel = if self.counts_only() {
            i64::from(self.hook_mask.count)
        } else {
            i64::MAX
        };

        self.hook_countdown = self.hook_mask.count;
        self.hook_line = None;
    }

    /// Puts another hook in place, also from within a hook, until `restore_hook`.
    pub fn replace_hook(&mut self, hook: Rc<HookFn>, mask: HookMask) -> ReplacedHook {
        let replaced = ReplacedHook {
            hook: self.hook.take(),
            mask: self.hook_mask,
            countdown: self.hook_countdown,
            line: self.hook_line,
            is_running: std::mem::take(&mut self.in_hook),
            fuel: self.fuel,
        };

        self.set_hook(Some(hook), mask);
        replaced
    }

    pub fn restore_hook(&mut self, replaced: ReplacedHook) {
        self.set_hook(replaced.hook, replaced.mask);
        self.hook_countdown = replaced.countdown;
        self.hook_line = replaced.line;
        self.in_hook = replaced.is_running;
        self.fuel = replaced.fuel;
    }

    /// A hook that only counts is charged at loops and calls, so the fast interpreter keeps running.
    fn counts_only(&self) -> bool {
        self.hook.is_some() && self.hook_mask.count > 0 && !self.hook_mask.lines
    }

    #[cold]
    fn refuel(&mut self) -> Result<(), Error> {
        if !self.counts_only() {
            self.fuel = i64::MAX;
            return self.check_memory();
        }

        self.fuel = i64::from(self.hook_mask.count);

        let Some(hook) = self.hook.clone().filter(|_| !self.in_hook) else {
            return Ok(());
        };

        self.in_hook = true;
        let outcome = hook(self, HookEvent::Count);
        self.in_hook = false;

        self.finalize_userdata();
        self.check_memory().and(outcome)
    }

    /// The instructions left before the hook counts again, if there is one that counts.
    pub(crate) fn left_in_slice(&self) -> Option<i64> {
        if self.hook.is_none() || self.hook_mask.count == 0 || self.in_hook {
            return None;
        }

        Some(if self.counts_only() {
            self.fuel.max(0)
        } else {
            i64::from(self.hook_countdown)
        })
    }

    pub(crate) fn spend_in_slice(&mut self, instructions: i64) {
        if self.counts_only() {
            self.fuel -= instructions;
        } else {
            self.hook_countdown -= instructions as u32;
        }
    }

    pub(crate) fn start_slice(&mut self) -> Result<(), Error> {
        if self.counts_only() {
            return self.refuel();
        }

        self.hook_countdown = self.hook_mask.count;

        let Some(hook) = self.hook.clone() else {
            return Ok(());
        };

        self.in_hook = true;
        let outcome = hook(self, HookEvent::Count);
        self.in_hook = false;
        outcome
    }

    /// The error that the hook was told about last.
    pub fn failing(&self) -> Option<&Failing> {
        self.failing.as_ref()
    }

    /// Tells a hook that watches lines about an error, once until something catches it.
    #[cold]
    fn report_failing(&mut self, error: &Value) {
        let is_known = self.failing.as_ref().is_some_and(|failing| {
            failing.caught_in.is_none() && failing.error.identity() == error.identity()
        });

        if is_known || self.in_hook {
            return;
        }

        let Some(hook) = self.hook.clone() else {
            return;
        };

        let catcher = self.frames.iter().rposition(Frame::catches);
        self.failing = Some(Failing {
            error: error.clone(),
            caught_in: catcher
                .and_then(|index| self.frames.get(index.checked_sub(1)?))
                .map(|frame| frame.closure.proto.source.clone()),
        });
        self.in_hook = true;
        let _ = hook(self, HookEvent::Error);
        self.in_hook = false;
    }

    fn hooked(&self) -> bool {
        self.hook.is_some() && !self.in_hook
    }

    fn run_hooks(&mut self, pc: usize) -> Result<(), Error> {
        let Some(hook) = self.hook.clone() else {
            return Ok(());
        };

        let mut events = Vec::new();

        if self.hook_mask.count > 0 {
            self.hook_countdown = self.hook_countdown.saturating_sub(1);

            if self.hook_countdown == 0 {
                self.hook_countdown = self.hook_mask.count;
                events.push(HookEvent::Count);
            }
        }

        if self.hook_mask.lines
            && let Some(frame) = self.frames.last()
            && let Some(line) = frame.closure.proto.line(pc).filter(|line| *line > 0)
        {
            let depth = self.frames.len();
            let place = (depth, line);

            if pc == 0 {
                self.hook_line = None;
            } else if self.hook_line.is_some_and(|(last, _)| last > depth) {
                self.hook_line = frame.closure.proto.line(pc - 1).map(|line| (depth, line));
            }

            if self.hook_line != Some(place) {
                self.hook_line = Some(place);
                events.push(HookEvent::Line(line));
            }
        }

        for event in events {
            self.in_hook = true;
            let outcome = hook(self, event);
            self.in_hook = false;
            outcome?;
        }

        Ok(())
    }

    pub(crate) fn call_site(&self) -> CallSite {
        let frame = self.frames.last();

        CallSite {
            proto: frame.map(|frame| frame.closure.proto.clone()),
            pc: frame.map_or(0, |frame| frame.pc),
        }
    }

    /// Lets go of everything the program made and runs the finalizers that are left.
    pub fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }

        self.hook = None;
        self.frames.clear();
        self.open.clear();
        self.stack.fill(Value::Nil);
        self.string_meta = None;
        self.intrinsics.clear();
        self.called_once.clear();
        self.raised = None;
        self.failing = None;
        let globals = std::mem::take(&mut *self.globals.borrow_mut());
        drop(globals);
        self.collect_garbage();
        self.table_meta = None;
        self.collect_garbage();
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame_info(&self, level: usize) -> Option<FrameInfo> {
        let frame = self.frames.get(self.frames.len().checked_sub(level + 1)?)?;
        let proto = &frame.closure.proto;

        Some(FrameInfo {
            source: proto.source.clone(),
            current_line: proto.running_line(frame.pc).unwrap_or(-1),
            line_defined: proto.line_defined,
            last_line_defined: proto.last_line_defined,
            is_main: proto.line_defined == 0,
            params: proto.params,
            upvalues: frame.closure.upvalues.len(),
            is_vararg: proto.flag & (crate::load::PF_VAHID | crate::load::PF_VATAB) != 0,
        })
    }

    /// What the caller of the function at `level` calls it, and what kind of name that is.
    pub fn frame_name(&self, level: usize) -> Option<(Str, &'static CStr)> {
        called_name(&self.frames, self.frames.len().checked_sub(level + 1)?)
    }

    pub fn frame_function(&self, level: usize) -> Option<Value> {
        let frame = self.frames.get(self.frames.len().checked_sub(level + 1)?)?;
        Some(Value::Lua(frame.closure.clone()))
    }

    pub fn frame_local(&self, level: usize, number: usize) -> Option<(Str, Value)> {
        let frame = self.frames.get(self.frames.len().checked_sub(level + 1)?)?;
        let name = frame
            .closure
            .proto
            .nth_active_local(frame.pc.saturating_sub(1), number)?;
        let value = self
            .stack
            .get(frame.base + number - 1)
            .cloned()
            .unwrap_or_default();
        Some((name, value))
    }

    /// Gives an active local another value, and says whether there is one.
    pub fn set_frame_local(&mut self, level: usize, number: usize, value: Value) -> bool {
        if number == 0 || self.frame_local(level, number).is_none() {
            return false;
        }

        let base = self.frames[self.frames.len() - level - 1].base;

        match self.stack.get_mut(base + number - 1) {
            Some(held) => {
                *held = value;
                true
            }
            None => false,
        }
    }

    pub fn upvalue(&self, closure: &Rc<Closure>, number: usize) -> Option<(Str, Value)> {
        let cell = closure.upvalues.get(number.checked_sub(1)?)?;
        let name = closure
            .proto
            .upvalues
            .get(number - 1)
            .and_then(|info| info.name.clone())
            .unwrap_or_else(|| Str::from(&b""[..]));

        let value = match &*cell.borrow() {
            Upvalue::Closed(value) => value.clone(),
            Upvalue::Open(thread, index) => self.open_value(*thread, *index),
        };

        Some((name, value))
    }

    pub fn set_upvalue(&mut self, closure: &Rc<Closure>, number: usize, value: Value) -> bool {
        let Some(cell) = closure.upvalues.get(number.wrapping_sub(1)).cloned() else {
            return false;
        };

        self.upvalue_set(&cell, value);
        true
    }

    fn open_value(&self, thread: usize, index: usize) -> Value {
        if thread == self.current {
            return self.stack.get(index).cloned().unwrap_or_default();
        }

        self.thread(thread)
            .and_then(|coroutine| coroutine.borrow().state.stack.get(index).cloned())
            .unwrap_or_default()
    }

    pub(crate) fn clear_dead_stack(&mut self, inside_native_call: bool) {
        let Some(frame) = self.frames.last() else {
            self.stack.fill(Value::Nil);
            return;
        };

        let proto = &frame.closure.proto;
        let mut live = frame.base + proto.max_stack;

        if inside_native_call
            && let Some(&instruction) = proto.code.get(frame.pc.wrapping_sub(1))
            && matches!(opcode(instruction), OP_CALL | OP_TAILCALL | OP_TRYCALL)
        {
            live = live.min(frame.base + arg_a(instruction));
        }

        if let Some(dead) = self.stack.get_mut(live..) {
            dead.fill(Value::Nil);
        }
    }

    fn sync_pc(&mut self, pc: usize) {
        if let Some(frame) = self.frames.last_mut() {
            frame.pc = pc;
        }
    }

    fn place_results(
        &mut self,
        mut results: Vec<Value>,
        destination: usize,
        wanted: i32,
    ) -> Result<(), Error> {
        let count = if wanted < 0 {
            results.len()
        } else {
            wanted as usize
        };

        self.ensure_stack(destination + count + 1)?;
        let produced = results.len();

        for (offset, value) in results.drain(..).take(count).enumerate() {
            self.stack[destination + offset].store(value);
        }

        self.recycle(results);

        for offset in produced..count {
            self.stack[destination + offset].store(Value::Nil);
        }

        if wanted < 0 {
            self.top = destination + count;
        }

        Ok(())
    }

    fn unwind(&mut self, stop: usize, error: Value, yieldable: bool) -> Result<(), Error> {
        if self.hook_mask.lines {
            self.report_failing(&error);
        }

        let catcher = (stop + 1..self.frames.len())
            .rev()
            .find(|index| self.frames[*index].catches());

        let mut error = error;

        let Some(catcher) = catcher else {
            self.keep_trace(&error);

            while self.frames.len() > stop {
                let base = self.frames.last().map_or(0, |frame| frame.base);

                match self.close_variables(base, Some(error.clone()), yieldable) {
                    Err(Error::Yield(values)) => return Err(Error::Yield(values)),
                    Err(closing) => error = closing.value(),
                    Ok(()) => {}
                }

                self.frames.pop();
            }

            return Err(Error::Runtime(error));
        };

        while self.frames.len() > catcher + 1 {
            let base = self.frames.last().map_or(0, |frame| frame.base);

            match self.close_variables(base, Some(error.clone()), yieldable) {
                Err(Error::Yield(values)) => return Err(Error::Yield(values)),
                Err(closing) => error = closing.value(),
                Ok(()) => {}
            }

            self.frames.pop();
        }

        let base = self.frames[catcher].base;

        match self.close_variables(base, Some(error.clone()), yieldable) {
            Err(Error::Yield(values)) => return Err(Error::Yield(values)),
            Err(closing) => error = closing.value(),
            Ok(()) => {}
        }

        let frame = self.frames.pop().expect("catcher frame");

        let handled = match frame.catch() {
            Catch::Handler(handler) => match self.call(handler, vec![error]) {
                Ok(mut results) => {
                    if results.is_empty() {
                        Value::Nil
                    } else {
                        results.swap_remove(0)
                    }
                }
                Err(nested) => nested.value(),
            },
            Catch::Try => {
                return self.place_results(tried(error), frame.ret, frame.wanted);
            }
            _ => error,
        };

        self.place_results(vec![Value::Bool(false), handled], frame.ret, frame.wanted)
    }

    pub(crate) fn execute(&mut self, stop: usize, yieldable: bool) -> Result<Vec<Value>, Error> {
        let outer = std::mem::replace(&mut self.unwindable, yieldable);
        let outcome = self.execute_frames(stop, yieldable);
        self.unwindable = outer;
        outcome
    }

    fn execute_frames(&mut self, stop: usize, yieldable: bool) -> Result<Vec<Value>, Error> {
        loop {
            match self.run_frames(stop, yieldable) {
                Ok(values) => return Ok(values),
                Err(Error::Yield(values)) => return Err(Error::Yield(values)),
                Err(Error::Runtime(error)) => self.unwind(stop, error, yieldable)?,
                Err(Error::Native(message)) => {
                    let located = self.runtime_error(&message).value();
                    self.unwind(stop, located, yieldable)?;
                }
            }
        }
    }

    fn run_frames(&mut self, stop: usize, yieldable: bool) -> Result<Vec<Value>, Error> {
        'frame: loop {
            let frame = self.frames.last().expect("running frame");
            let closure: &Closure = unsafe { &*Rc::as_ptr(&frame.closure) };
            let proto = &closure.proto;
            let base = frame.base;
            let mut pc = frame.pc;
            let code = &proto.code;
            let constants = &proto.constants;
            let hashes = &proto.constant_hashes;
            let hints = &proto.slot_hints;

            macro_rules! fail {
                ($message:expr) => {{
                    self.sync_pc(pc);
                    let message = $message;
                    return Err(self.runtime_error(AsRef::<str>::as_ref(&message)));
                }};
            }

            macro_rules! attempt {
                ($expression:expr) => {{
                    self.sync_pc(pc);
                    match $expression {
                        Ok(value) => value,
                        Err(Error::Native(message)) => return Err(self.runtime_error(&message)),
                        Err(error) => return Err(error),
                    }
                }};
            }

            'instruction: loop {
                self.fuel -= 1;

                if self.fuel <= 0 {
                    attempt!(self.refuel());
                }

                if self.watched {
                    if self.hooked() {
                        self.sync_pc(pc + 1);
                        let outcome = self.run_hooks(pc);
                        self.sync_pc(pc);
                        attempt!(outcome);
                    }
                } else {
                    self.sync_pc(pc);
                    let ctx = crate::fast::Ctx::new(stop);
                    pc = crate::fast::run(self, &ctx);

                    if ctx.switched.get() {
                        self.sync_pc(pc);
                        continue 'frame;
                    }
                }

                let instruction = code[pc];
                pc += 1;

                let a = arg_a(instruction);
                let ra = base + a;

                match opcode(instruction) {
                    OP_MOVE => {
                        let value = self.stack[base + arg_b(instruction)].clone();
                        self.stack[ra].store(value);
                    }
                    OP_LOADI => self.stack[ra].store(Value::Int(arg_sbx(instruction))),
                    OP_LOADF => self.stack[ra].store(Value::Float(arg_sbx(instruction) as f64)),
                    OP_LOADK => self.stack[ra].store(constants[arg_bx(instruction)].clone()),
                    OP_LOADKX => {
                        self.stack[ra].store(constants[arg_ax(code[pc])].clone());
                        pc += 1;
                    }
                    OP_LOADFALSE => self.stack[ra] = Value::Bool(false),
                    OP_LFALSESKIP => {
                        self.stack[ra].store(Value::Bool(false));
                        pc += 1;
                    }
                    OP_LOADTRUE => self.stack[ra].store(Value::Bool(true)),
                    OP_LOADNIL => {
                        self.stack[ra..=ra + arg_b(instruction)].fill(Value::Nil);

                        if arg_k(instruction) {
                            self.top = ra;
                        }
                    }
                    OP_GETUPVAL => {
                        self.stack[ra] = self.upvalue_get(&closure.upvalues[arg_b(instruction)])
                    }
                    OP_SETUPVAL => {
                        let value = self.stack[ra].clone();
                        self.upvalue_set(&closure.upvalues[arg_b(instruction)], value);
                    }
                    OP_GETTABUP => {
                        let table = self.upvalue_get(&closure.upvalues[arg_b(instruction)]);
                        let key = &constants[arg_c(instruction)];

                        let value = match table.kind() {
                            Kind::Table(t) => {
                                let fast = t.borrow().get_hinted(
                                    key,
                                    hashes[arg_c(instruction)],
                                    &hints[pc - 1],
                                );

                                if fast.is_nil() && t.borrow().meta.is_some() {
                                    attempt!(self.pausing(yieldable, |vm| vm.index(&table, key)))
                                } else {
                                    fast
                                }
                            }
                            _ => {
                                let suffix = self.describe_upvalue(arg_b(instruction));
                                self.sync_pc(pc);

                                match self.pausing(yieldable, |vm| vm.index(&table, key)) {
                                    Ok(value) => value,
                                    Err(Error::Yield(values)) => return Err(Error::Yield(values)),
                                    Err(_) => fail!(format!(
                                        "attempt to index a {} value{}",
                                        table.type_name(),
                                        suffix
                                    )),
                                }
                            }
                        };

                        self.stack[ra].store(value);
                    }
                    OP_GETTABLE | OP_GETI | OP_GETFIELD | OP_SELF => {
                        let op = opcode(instruction);
                        let b = arg_b(instruction);

                        let int_key = match op {
                            OP_GETI => Some(arg_c(instruction) as i64),
                            OP_GETTABLE => match (self.stack[base + arg_c(instruction)]).kind() {
                                Kind::Int(index) => Some(index),
                                _ => None,
                            },
                            _ => None,
                        };

                        if let Some(index) = int_key
                            && let Some(value) = self.int_index_fast(&self.stack[base + b], index)
                        {
                            self.stack[ra].store(value);
                            continue;
                        }

                        if op == OP_GETFIELD || op == OP_SELF {
                            let c = arg_c(instruction);
                            let found = self.field_fast(
                                &self.stack[base + b],
                                &constants[c],
                                hashes[c],
                                &hints[pc - 1],
                                op == OP_SELF,
                            );

                            if let Some(value) = found {
                                if op == OP_SELF {
                                    self.stack[ra + 1] = self.stack[base + b].clone();
                                }

                                self.stack[ra].store(value);
                                continue;
                            }
                        }

                        let object = self.stack[base + b].clone();

                        let key = match op {
                            OP_GETTABLE => self.stack[base + arg_c(instruction)].clone(),
                            OP_GETI => Value::Int(arg_c(instruction) as i64),
                            _ => constants[arg_c(instruction)].clone(),
                        };

                        if op == OP_SELF {
                            self.stack[ra + 1].store(object.clone());
                        }

                        let fast = match object.kind() {
                            Kind::Table(t) => {
                                let t = t.borrow();
                                let value = t.get(&key);

                                if value.is_nil() && t.meta.is_some() {
                                    None
                                } else {
                                    Some(value)
                                }
                            }
                            _ => None,
                        };

                        let value = match fast {
                            Some(value) => value,
                            None => {
                                self.sync_pc(pc);

                                let is_method =
                                    matches!(op, OP_SELF | OP_GETTABLE) && arg_k(instruction);

                                match self.pausing(yieldable, |vm| {
                                    vm.index_with(&object, &key, is_method)
                                }) {
                                    Ok(value) => value,
                                    Err(Error::Native(message))
                                        if message.starts_with("attempt to index")
                                            && !matches!(object.kind(), Kind::Table(_)) =>
                                    {
                                        let suffix = self.describe(b);
                                        fail!(format!(
                                            "attempt to index a {} value{}",
                                            object.type_name(),
                                            suffix
                                        ))
                                    }
                                    Err(error) => return Err(self.placed(error)),
                                }
                            }
                        };

                        self.stack[ra].store(value);
                    }
                    OP_SETTABUP => {
                        let table = self.upvalue_get(&closure.upvalues[a]);
                        let key = constants[arg_b(instruction)].clone();
                        let value = self.rk(instruction, base, constants);
                        attempt!(self.pausing(yieldable, |vm| vm.set_index(&table, key, value)));
                    }
                    OP_SETTABLE | OP_SETI | OP_SETFIELD => {
                        let op = opcode(instruction);

                        if op == OP_SETFIELD {
                            let b = arg_b(instruction);
                            let value = self.rk(instruction, base, constants);

                            if self
                                .set_field_fast(
                                    &self.stack[ra],
                                    &constants[b],
                                    hashes[b],
                                    &hints[pc - 1],
                                    value,
                                )
                                .is_none()
                            {
                                continue;
                            }
                        }

                        let object = self.stack[ra].clone();

                        let key = match op {
                            OP_SETTABLE => self.stack[base + arg_b(instruction)].clone(),
                            OP_SETI => Value::Int(arg_b(instruction) as i64),
                            _ => constants[arg_b(instruction)].clone(),
                        };

                        let value = self.rk(instruction, base, constants);

                        if let Kind::Table(t) = object.kind()
                            && (self.raw_settable(&t.borrow()) || !t.borrow().get(&key).is_nil())
                        {
                            let result = t.borrow_mut().set(key, value);

                            if let Err(message) = result {
                                fail!(message.to_owned());
                            }

                            continue;
                        }

                        self.sync_pc(pc);

                        match self.pausing(yieldable, |vm| vm.set_index(&object, key, value)) {
                            Ok(()) => {}
                            Err(Error::Native(message))
                                if message.starts_with("attempt to index")
                                    && !matches!(object.kind(), Kind::Table(_)) =>
                            {
                                let suffix = self.describe(a);
                                fail!(format!(
                                    "attempt to index a {} value{}",
                                    object.type_name(),
                                    suffix
                                ))
                            }
                            Err(error) => return Err(self.placed(error)),
                        }
                    }
                    OP_NEWTABLE => {
                        let mut hash = arg_vb(instruction);
                        let mut array = arg_vc(instruction);

                        if hash > 0 {
                            hash = 1 << (hash - 1);
                        }

                        if arg_k(instruction) {
                            array += arg_ax(code[pc]) * (MAXARG_VC + 1);
                        }

                        pc += 1;
                        let table = self.fresh_table(array, hash);
                        self.stack[ra].store(Value::Table(table));

                        if self.heap.due {
                            self.sync_pc(pc);
                            self.collect_at_allocation();
                        }
                    }
                    OP_ADDI => {
                        let left = &self.stack[base + arg_b(instruction)];
                        let immediate = arg_sc(instruction);

                        let result = match left.kind() {
                            Kind::Int(int) => Some(Value::Int(int.wrapping_add(immediate))),
                            Kind::Float(float) => Some(Value::Float(float + immediate as f64)),
                            _ => None,
                        };

                        if let Some(result) = result {
                            self.stack[ra].store(result);
                            pc += 1;
                        }
                    }
                    OP_ADDK | OP_SUBK | OP_MULK | OP_MODK | OP_POWK | OP_DIVK | OP_IDIVK
                    | OP_BANDK | OP_BORK | OP_BXORK => {
                        if let Some(result) = quick_arith(
                            opcode(instruction) - OP_ADDK,
                            &self.stack[base + arg_b(instruction)],
                            &constants[arg_c(instruction)],
                        ) {
                            self.stack[ra].store(result);
                            pc += 1;
                            continue;
                        }

                        let event = match opcode(instruction) {
                            OP_ADDK => Event::Add,
                            OP_SUBK => Event::Sub,
                            OP_MULK => Event::Mul,
                            OP_MODK => Event::Mod,
                            OP_POWK => Event::Pow,
                            OP_DIVK => Event::Div,
                            OP_IDIVK => Event::Idiv,
                            OP_BANDK => Event::Band,
                            OP_BORK => Event::Bor,
                            _ => Event::Bxor,
                        };

                        let left = self.stack[base + arg_b(instruction)].clone();
                        let right = &constants[arg_c(instruction)];

                        let result = match arith(event, &left, right) {
                            Ok(result) => result,
                            Err(Error::Native(message)) => fail!(message),
                            Err(error) => return Err(error),
                        };

                        if let Some(result) = result {
                            self.stack[ra].store(result);
                            pc += 1;
                        }
                    }
                    OP_SHRI | OP_SHLI => {
                        let left = &self.stack[base + arg_b(instruction)];
                        let immediate = arg_sc(instruction);

                        let result = match left.kind() {
                            Kind::Int(int) => Some(if opcode(instruction) == OP_SHRI {
                                shift_left(int, immediate.wrapping_neg())
                            } else {
                                shift_left(immediate, int)
                            }),
                            Kind::Float(float) => float_to_int(float).map(|int| {
                                if opcode(instruction) == OP_SHRI {
                                    shift_left(int, immediate.wrapping_neg())
                                } else {
                                    shift_left(immediate, int)
                                }
                            }),
                            _ => None,
                        };

                        if let Some(result) = result {
                            self.stack[ra].store(Value::Int(result));
                            pc += 1;
                        }
                    }
                    OP_ADD..=OP_SHR => {
                        if let Some(result) = quick_arith(
                            opcode(instruction) - OP_ADD,
                            &self.stack[base + arg_b(instruction)],
                            &self.stack[base + arg_c(instruction)],
                        ) {
                            self.stack[ra].store(result);
                            pc += 1;
                            continue;
                        }

                        let event = match opcode(instruction) {
                            OP_ADD => Event::Add,
                            OP_SUB => Event::Sub,
                            OP_MUL => Event::Mul,
                            OP_MOD => Event::Mod,
                            OP_POW => Event::Pow,
                            OP_DIV => Event::Div,
                            OP_IDIV => Event::Idiv,
                            OP_BAND => Event::Band,
                            OP_BOR => Event::Bor,
                            OP_BXOR => Event::Bxor,
                            OP_SHL => Event::Shl,
                            _ => Event::Shr,
                        };

                        let result = match arith(
                            event,
                            &self.stack[base + arg_b(instruction)],
                            &self.stack[base + arg_c(instruction)],
                        ) {
                            Ok(result) => result,
                            Err(Error::Native(message)) => fail!(message),
                            Err(error) => return Err(error),
                        };

                        if let Some(result) = result {
                            self.stack[ra].store(result);
                            pc += 1;
                        }
                    }
                    OP_MMBIN | OP_MMBINI | OP_MMBINK => {
                        let previous = code[pc - 2];
                        let destination = base + arg_a(previous);
                        let event = Event::from_tm(arg_c(instruction) as u32).unwrap_or(Event::Add);
                        let left = self.stack[ra].clone();

                        let (operand, register) = match opcode(instruction) {
                            OP_MMBIN => (
                                self.stack[base + arg_b(instruction)].clone(),
                                Some(arg_b(instruction)),
                            ),
                            OP_MMBINI => (Value::Int(arg_sb(instruction)), None),
                            _ => (constants[arg_b(instruction)].clone(), None),
                        };

                        let flipped = opcode(instruction) != OP_MMBIN && arg_k(instruction);

                        let (x, y) = if flipped {
                            (operand.clone(), left.clone())
                        } else {
                            (left.clone(), operand.clone())
                        };

                        self.sync_pc(pc);

                        let result =
                            match self.pausing(yieldable, |vm| vm.arithmetic(event, &x, &y)) {
                                Ok(result) => result,
                                Err(Error::Native(message))
                                    if message == NO_INTEGER
                                        || (message.starts_with("attempt to")
                                            && !message.contains("' with a '")) =>
                                {
                                    let culprit_is_left = if event.is_bitwise() {
                                        left.to_integer().is_none()
                                    } else {
                                        left.to_number().is_none()
                                    };

                                    let suffix = if culprit_is_left {
                                        self.describe(a)
                                    } else if let Some(register) = register {
                                        self.describe(register)
                                    } else {
                                        String::new()
                                    };

                                    fail!(if message == NO_INTEGER {
                                        message.replacen("number", &format!("number{suffix}"), 1)
                                    } else {
                                        format!("{message}{suffix}")
                                    })
                                }
                                Err(error) => return Err(self.placed(error)),
                            };

                        self.stack[destination] = result;
                    }
                    OP_UNM => {
                        let value = self.stack[base + arg_b(instruction)].clone();

                        self.stack[ra] = match value.kind() {
                            Kind::Int(int) => Value::Int(int.wrapping_neg()),
                            Kind::Float(float) => Value::Float(-float),
                            _ => {
                                self.sync_pc(pc);

                                match self.pausing(yieldable, |vm| {
                                    vm.arithmetic(Event::Unm, &value, &value)
                                }) {
                                    Ok(result) => result,
                                    Err(Error::Native(message))
                                        if message.starts_with("attempt to") =>
                                    {
                                        let suffix = self.describe(arg_b(instruction));
                                        fail!(format!("{}{}", message, suffix))
                                    }
                                    Err(error) => return Err(self.placed(error)),
                                }
                            }
                        };
                    }
                    OP_BNOT => {
                        let value = self.stack[base + arg_b(instruction)].clone();

                        self.stack[ra] = match value
                            .to_integer()
                            .filter(|_| !matches!(value.kind(), Kind::Str(_)))
                        {
                            Some(int) => Value::Int(!int),
                            None => {
                                self.sync_pc(pc);

                                match self.pausing(yieldable, |vm| {
                                    vm.arithmetic(Event::Bnot, &value, &value)
                                }) {
                                    Ok(result) => result,
                                    Err(Error::Native(message))
                                        if message.starts_with("attempt to") =>
                                    {
                                        let suffix = self.describe(arg_b(instruction));
                                        fail!(format!("{}{}", message, suffix))
                                    }
                                    Err(error) => return Err(self.placed(error)),
                                }
                            }
                        };
                    }
                    OP_NOT => {
                        self.stack[ra] =
                            Value::Bool(!self.stack[base + arg_b(instruction)].truthy())
                    }
                    OP_LEN => {
                        let value = self.stack[base + arg_b(instruction)].clone();
                        self.sync_pc(pc);

                        self.stack[ra] = match self.pausing(yieldable, |vm| vm.length(&value)) {
                            Ok(result) => result,
                            Err(Error::Native(message)) if message.starts_with("attempt to") => {
                                let suffix = self.describe(arg_b(instruction));
                                fail!(format!("{}{}", message, suffix))
                            }
                            Err(error) => return Err(error),
                        };
                    }
                    OP_CONCAT => {
                        let count = arg_b(instruction);

                        if let Some(length) = plain_length(&self.stack[ra..ra + count]) {
                            self.sync_pc(pc);
                            attempt!(self.charge_result(length));
                            let values = &self.stack[ra..ra + count];
                            let joined = concat_plain(values, length);
                            origins::joined(&self.frames, values, &joined);
                            self.stack[ra].store(joined);
                            continue;
                        }

                        let values: Vec<Value> = self.stack[ra..ra + count].to_vec();
                        self.sync_pc(pc);

                        let result = match self.pausing(yieldable, |vm| vm.concat(&values)) {
                            Ok(result) => result,
                            Err(Error::Native(message))
                                if message.starts_with("attempt to concatenate") =>
                            {
                                let culprit = values
                                    .iter()
                                    .rposition(|value| concat_bytes(value).is_none())
                                    .unwrap_or(0);
                                let suffix = self.describe(a + culprit);
                                fail!(format!("{}{}", message, suffix))
                            }
                            Err(error) => return Err(error),
                        };

                        self.stack[ra].store(result);
                    }
                    OP_CLOSE => {
                        self.sync_pc(pc);
                        self.close_variables(ra, None, yieldable)?;
                    }
                    OP_TBC => {
                        let value = &self.stack[ra];

                        if !matches!(value.kind(), Kind::Nil | Kind::Bool(false)) {
                            if self.metamethod(value, Event::Close).is_nil() {
                                let name = proto
                                    .local_name(a, pc - 1)
                                    .map(|name| String::from_utf8_lossy(name).into_owned())
                                    .unwrap_or_else(|| "?".to_owned());
                                fail!(format!("variable '{}' got a non-closable value", name));
                            }

                            if let Some(frame) = self.frames.last_mut() {
                                frame.extra_mut().closing.push(ra);
                            }
                        }
                    }
                    OP_DEFER => {
                        if let Some(frame) = self.frames.last_mut() {
                            frame.extra_mut().closing.push(ra);
                        }
                    }
                    OP_ISRECORD => {
                        let value = self.stack[ra].clone();
                        let fits = attempt!(self.fits(value, &constants[arg_bx(instruction)]));
                        self.stack[ra].store(fits);
                    }
                    OP_TRYTEST => {
                        if !self.stack[ra].is_nil() || self.stack[ra + 1].is_nil() {
                            pc += 1;
                        }
                    }
                    OP_JMP => pc = (pc as i64 + arg_sj(instruction)) as usize,
                    OP_EQ => {
                        let left = self.stack[ra].clone();
                        let right = self.stack[base + arg_b(instruction)].clone();
                        let result =
                            attempt!(self.pausing(yieldable, |vm| vm.equals(&left, &right)));

                        if result != arg_k(instruction) {
                            pc += 1;
                        }
                    }
                    OP_LT | OP_LE => {
                        let ordering =
                            number_order(&self.stack[ra], &self.stack[base + arg_b(instruction)]);

                        if let Some(ordering) = ordering {
                            let result = if opcode(instruction) == OP_LT {
                                ordering.is_lt()
                            } else {
                                ordering.is_le()
                            };

                            if result != arg_k(instruction) {
                                pc += 1;
                            }

                            continue;
                        }

                        let left = self.stack[ra].clone();
                        let right = self.stack[base + arg_b(instruction)].clone();

                        let result = if opcode(instruction) == OP_LT {
                            attempt!(self.pausing(yieldable, |vm| vm.less_than(&left, &right)))
                        } else {
                            attempt!(self.pausing(yieldable, |vm| vm.less_equal(&left, &right)))
                        };

                        if result != arg_k(instruction) {
                            pc += 1;
                        }
                    }
                    OP_EQK => {
                        let result = self.stack[ra].raw_equals(&constants[arg_b(instruction)]);

                        if result != arg_k(instruction) {
                            pc += 1;
                        }
                    }
                    OP_EQI | OP_LTI | OP_LEI | OP_GTI | OP_GEI => {
                        if let Kind::Int(left) = self.stack[ra].kind() {
                            let right = arg_sb(instruction);

                            let result = match opcode(instruction) {
                                OP_EQI => left == right,
                                OP_LTI => left < right,
                                OP_LEI => left <= right,
                                OP_GTI => left > right,
                                _ => left >= right,
                            };

                            if result != arg_k(instruction) {
                                pc += 1;
                            }

                            continue;
                        }

                        let left = self.stack[ra].clone();

                        let immediate = if arg_c(instruction) == 0 {
                            Value::Int(arg_sb(instruction))
                        } else {
                            Value::Float(arg_sb(instruction) as f64)
                        };

                        let result = match opcode(instruction) {
                            OP_EQI => left.raw_equals(&immediate),
                            OP_LTI => attempt!(
                                self.pausing(yieldable, |vm| vm.less_than(&left, &immediate))
                            ),
                            OP_LEI => attempt!(
                                self.pausing(yieldable, |vm| vm.less_equal(&left, &immediate))
                            ),
                            OP_GTI => attempt!(
                                self.pausing(yieldable, |vm| vm.less_than(&immediate, &left))
                            ),
                            _ => attempt!(
                                self.pausing(yieldable, |vm| vm.less_equal(&immediate, &left))
                            ),
                        };

                        if result != arg_k(instruction) {
                            pc += 1;
                        }
                    }
                    OP_TEST => {
                        if self.stack[ra].truthy() != arg_k(instruction) {
                            pc += 1;
                        }
                    }
                    OP_TESTSET => {
                        let value = self.stack[base + arg_b(instruction)].clone();

                        if value.truthy() == arg_k(instruction) {
                            self.stack[ra].store(value);
                        } else {
                            pc += 1;
                        }
                    }
                    OP_CALL | OP_TAILCALL | OP_TRYCALL => {
                        let is_try = opcode(instruction) == OP_TRYCALL;
                        let b = arg_b(instruction);
                        let count = if b == 0 { self.top - ra - 1 } else { b - 1 };
                        let tail = opcode(instruction) == OP_TAILCALL;

                        let wanted = if tail {
                            -1
                        } else {
                            arg_c(instruction) as i32 - 1
                        };

                        self.sync_pc(pc);

                        let mut function = self.stack[ra].clone();
                        let mut count = count;

                        for _ in 0..100 {
                            if matches!(function.kind(), Kind::Lua(_) | Kind::Native(_)) {
                                break;
                            }

                            let handler = self.metamethod(&function, Event::Call);

                            if handler.is_nil() {
                                let suffix = self.describe(a);
                                let message = format!(
                                    "attempt to call a {} value{}",
                                    function.type_name(),
                                    suffix
                                );

                                if is_try {
                                    let error = self.runtime_error(&message).value();
                                    self.place_results(tried(error), ra, wanted)?;
                                    continue 'instruction;
                                }

                                fail!(message);
                            }

                            self.ensure_stack(ra + count + 3)?;

                            for slot in (ra..=ra + count).rev() {
                                self.stack[slot + 1] = self.stack[slot].clone();
                            }

                            self.stack[ra].store(handler.clone());
                            count += 1;
                            function = handler;
                        }

                        if let Kind::Native(native) = function.kind() {
                            let is_pcall =
                                self.pcall.as_ref().is_some_and(|p| p.is_same(&function));
                            let is_xpcall =
                                self.xpcall.as_ref().is_some_and(|p| p.is_same(&function));

                            if (is_pcall && count >= 1) || (is_xpcall && count >= 2) {
                                let target = self.stack[ra + 1].clone();

                                let (catch, first, skip) = if is_xpcall {
                                    (Catch::Handler(self.stack[ra + 2].clone()), ra + 3, 2)
                                } else {
                                    (Catch::Protected, ra + 2, 1)
                                };

                                if let Kind::Lua(target_closure) = target.kind() {
                                    let arguments = count - skip;
                                    let new_base = ra + 1;

                                    for offset in 0..arguments {
                                        self.stack[new_base + offset] =
                                            self.stack[first + offset].clone();
                                    }

                                    self.push_frame(
                                        target_closure.clone(),
                                        new_base,
                                        arguments,
                                        ra,
                                        wanted,
                                        catch,
                                    )?;
                                    continue 'frame;
                                }

                                if yieldable && self.target_may_pause(&target) {
                                    let trampoline = self.trampoline(CALL)?;
                                    let arguments = count - skip;
                                    self.stack[ra + 1].store(target);

                                    for offset in 0..arguments {
                                        self.stack[ra + 2 + offset] =
                                            self.stack[first + offset].clone();
                                    }

                                    self.push_frame(
                                        trampoline,
                                        ra + 1,
                                        arguments + 1,
                                        ra,
                                        wanted,
                                        catch,
                                    )?;
                                    continue 'frame;
                                }
                            }

                            if yieldable
                                && let Some(handler) = self.pairs_handler(&function, ra, count)
                            {
                                let trampoline = self.trampoline(PAIRS)?;
                                self.stack[ra + 2] = self.stack[ra + 1].clone();
                                self.stack[ra + 1].store(handler);
                                self.push_frame(trampoline, ra + 1, 2, ra, wanted, Catch::None)?;
                                continue 'frame;
                            }

                            if let Some(quick) = &native.quick
                                && self.call_quick(&native, quick, ra + 1, count, ra, wanted)
                            {
                                self.check_memory()?;
                                continue;
                            }

                            self.native_depth += 1;
                            let saved = std::mem::replace(&mut self.called_from_native, false);

                            let outcome = if let Some(error) = self.failure.take() {
                                Err(error)
                            } else if self.is_too_deep(self.native_depth - 1) {
                                Err(self.runtime_error("stack overflow"))
                            } else {
                                self.call_from_stack(&native, ra + 1, count)
                            };

                            self.called_from_native = saved;
                            self.native_depth -= 1;

                            let outcome = match outcome {
                                Err(Error::Native(message)) => {
                                    let method = describe_register(proto, pc - 1, a)
                                        .is_some_and(|text| text.starts_with("method"));
                                    Err(self.runtime_error(&adjust_for_method(
                                        message,
                                        method,
                                        native.name,
                                    )))
                                }
                                other => other,
                            };

                            let results = match outcome {
                                Ok(Returned::OnStack(produced)) => {
                                    self.settle_results(ra + 1, produced, ra, wanted)?;
                                    self.check_memory()?;
                                    continue;
                                }
                                Ok(Returned::Values(results)) => results,
                                Err(Error::Yield(values)) => {
                                    if yieldable {
                                        self.pending = Some(Pending::Results(ra, wanted));
                                        return Err(Error::Yield(values));
                                    }

                                    return Err(self.runtime_error(YIELD_ACROSS_NATIVE));
                                }
                                Err(error) if is_try => tried(error.value()),
                                Err(error) => return Err(error),
                            };

                            self.place_results(results, ra, wanted)?;
                            self.check_memory()?;
                            continue;
                        }

                        let Ok(callee) = function.into_lua() else {
                            fail!("attempt to call a non-function value");
                        };

                        if tail {
                            let frame = self.frames.last().expect("frame");
                            let (old_base, ret, wanted_by_caller) =
                                (frame.base, frame.ret, frame.wanted);
                            let catch = frame.catch();
                            self.close_variables(old_base, None, false)?;

                            for offset in 0..count {
                                self.stack[old_base + offset] = self.stack[ra + 1 + offset].clone();
                            }

                            self.frames.pop();
                            self.push_frame(callee, old_base, count, ret, wanted_by_caller, catch)?;
                        } else {
                            self.stack[ra].store(Value::Nil);
                            let catch = if is_try { Catch::Try } else { Catch::None };
                            self.push_frame(callee, ra + 1, count, ra, wanted, catch)?;
                        }

                        continue 'frame;
                    }
                    OP_RETURN | OP_RETURN0 | OP_RETURN1 => {
                        if opcode(instruction) != OP_RETURN
                            && self.return_quickly(stop, ra, opcode(instruction) == OP_RETURN1)
                        {
                            continue 'frame;
                        }

                        let results = match opcode(instruction) {
                            OP_RETURN0 => Vec::new(),
                            OP_RETURN1 => vec![self.stack[ra].clone()],
                            _ => {
                                let b = arg_b(instruction);
                                let count = if b == 0 { self.top - ra } else { b - 1 };
                                self.stack[ra..ra + count].to_vec()
                            }
                        };

                        self.sync_pc(pc);

                        if let Some(values) = self.return_from_frame(stop, results, yieldable)? {
                            return Ok(values);
                        }

                        continue 'frame;
                    }
                    OP_FORLOOP => {
                        if let Some(step) = self.stack[ra + 1].int() {
                            let Some(count) = self.stack[ra].int() else {
                                unreachable!()
                            };

                            if count as u64 > 0 {
                                let Some(index) = self.stack[ra + 2].int() else {
                                    unreachable!()
                                };

                                self.stack[ra].store(Value::Int((count as u64 - 1) as i64));
                                self.stack[ra + 2].store(Value::Int(index.wrapping_add(step)));
                                pc -= arg_bx(instruction);
                            }
                        } else {
                            let (Kind::Float(limit), Kind::Float(step), Kind::Float(index)) = (
                                self.stack[ra].kind(),
                                (self.stack[ra + 1]).kind(),
                                (self.stack[ra + 2]).kind(),
                            ) else {
                                unreachable!()
                            };

                            let next = index + step;

                            let continues = if step > 0.0 {
                                next <= limit
                            } else {
                                limit <= next
                            };

                            if continues {
                                self.stack[ra + 2].store(Value::Float(next));
                                pc -= arg_bx(instruction);
                            }
                        }
                    }
                    OP_FORPREP => {
                        self.sync_pc(pc);

                        let skip = match for_prepare(&mut self.stack[ra..ra + 3]) {
                            Ok(skip) => skip,
                            Err(message) => fail!(message),
                        };

                        if skip {
                            pc += arg_bx(instruction) + 1;
                        }
                    }
                    OP_TFORPREP => {
                        if let Kind::Table(table) = self.stack[ra].kind() {
                            let callable = table
                                .borrow()
                                .meta
                                .as_ref()
                                .is_some_and(|meta| !meta.borrow().get_str("__call").is_nil());

                            if !callable {
                                self.stack[ra + 1] = self.stack[ra].clone();
                                self.stack[ra] = self.global_next();
                            }
                        }

                        self.stack.swap(ra + 2, ra + 3);
                        let closing = &self.stack[ra + 2];

                        if !matches!(closing.kind(), Kind::Nil | Kind::Bool(false)) {
                            if self.metamethod(closing, Event::Close).is_nil() {
                                fail!("variable '(for state)' got a non-closable value");
                            }

                            if let Some(frame) = self.frames.last_mut() {
                                frame.extra_mut().closing.push(ra + 2);
                            }
                        }

                        pc += arg_bx(instruction);
                    }
                    OP_TFORCALL => {
                        self.stack[ra + 5] = self.stack[ra + 3].clone();
                        self.stack[ra + 4] = self.stack[ra + 1].clone();
                        let wanted = arg_c(instruction) as i32;
                        let function = self.stack[ra].clone();
                        self.stack[ra + 3].store(Value::Nil);
                        self.sync_pc(pc);

                        match function.into_lua() {
                            Ok(callee) => {
                                self.push_frame(callee, ra + 4, 2, ra + 3, wanted, Catch::None)?;
                                continue 'frame;
                            }
                            Err(other) => {
                                if let Kind::Native(native) = other.kind()
                                    && let Some(quick) = &native.quick
                                    && self.call_quick(&native, quick, ra + 4, 2, ra + 3, wanted)
                                {
                                    continue;
                                }

                                let arguments =
                                    vec![self.stack[ra + 4].clone(), self.stack[ra + 5].clone()];

                                let results = match other.kind() {
                                    Kind::Native(native) => {
                                        self.native_depth += 1;
                                        let outcome = self.call_native(&native, arguments);
                                        self.native_depth -= 1;

                                        match outcome {
                                            Err(Error::Yield(values)) if yieldable => {
                                                self.pending =
                                                    Some(Pending::Results(ra + 3, wanted));
                                                return Err(Error::Yield(values));
                                            }
                                            outcome => attempt!(outcome),
                                        }
                                    }
                                    _ => {
                                        if self.metamethod(&other, Event::Call).is_nil() {
                                            fail!(format!(
                                                "attempt to loop over a {} value{}",
                                                other.type_name(),
                                                self.describe_looped(a)
                                            ));
                                        }

                                        attempt!(self.pausing(yieldable, |vm| {
                                            vm.call(other.clone(), arguments)
                                        }))
                                    }
                                };

                                self.place_results(results, ra + 3, wanted)?;
                            }
                        }
                    }
                    OP_TFORLOOP => {
                        if !self.stack[ra + 3].is_nil() {
                            pc -= arg_bx(instruction);
                        }
                    }
                    OP_SETLIST => {
                        let mut count = arg_vb(instruction);
                        let mut last = arg_vc(instruction);

                        if count == 0 {
                            count = self.top - ra - 1;
                        }

                        if arg_k(instruction) {
                            last += arg_ax(code[pc]) * (MAXARG_VC + 1);
                            pc += 1;
                        }

                        let Some(table) = self.stack[ra].table() else {
                            unreachable!()
                        };

                        let table = table.clone();
                        let mut table = table.borrow_mut();

                        let values = self.stack[ra + 1..=ra + count].iter().cloned();
                        table.set_list(last, values);
                    }
                    OP_CLOSURE => {
                        let child = proto.protos[arg_bx(instruction)].clone();
                        let upvalues = child
                            .upvalues
                            .iter()
                            .map(|info| {
                                if info.instack {
                                    self.find_upvalue(base + info.index)
                                } else {
                                    closure.upvalues[info.index].clone()
                                }
                            })
                            .collect();
                        let created = Closure::new(child, upvalues);
                        self.heap.track_closure(&created);
                        self.stack[ra].store(Value::Lua(created));

                        if self.heap.due {
                            self.sync_pc(pc);
                            self.collect_at_allocation();
                        }
                    }
                    OP_VARARG => {
                        let wanted = arg_c(instruction) as i32 - 1;

                        let values: Vec<Value> = if arg_k(instruction) {
                            let packed = self.stack[base + arg_b(instruction)].clone();

                            let Some(table) = packed.table() else {
                                fail!("vararg table has no proper 'n'");
                            };

                            let count = match table.borrow().get_str("n").kind() {
                                Kind::Int(n) if (0..=i64::from(i32::MAX / 2)).contains(&n) => n,
                                _ => fail!("vararg table has no proper 'n'"),
                            };

                            let take = if wanted < 0 {
                                count
                            } else {
                                count.min(i64::from(wanted))
                            };

                            let table = table.borrow();
                            (1..=take).map(|index| table.get_int(index)).collect()
                        } else {
                            let varargs = self.frames.last().expect("frame").varargs();

                            if wanted < 0 {
                                varargs.to_vec()
                            } else {
                                varargs.iter().take(wanted as usize).cloned().collect()
                            }
                        };

                        self.place_results(values, ra, wanted)?;
                    }
                    OP_GETVARG => {
                        let key = &self.stack[base + arg_c(instruction)];
                        let varargs = self.frames.last().expect("frame").varargs();

                        let value = match key.kind() {
                            Kind::Str(text) if &**text == b"n" => Value::Int(varargs.len() as i64),
                            key => {
                                match key.to_integer().filter(|_| !matches!(key, Kind::Str(_))) {
                                    Some(index)
                                        if index >= 1 && (index as u64) <= varargs.len() as u64 =>
                                    {
                                        varargs[index as usize - 1].clone()
                                    }
                                    _ => Value::Nil,
                                }
                            }
                        };

                        self.stack[ra].store(value);
                    }
                    OP_ERRNNIL => {
                        if !self.stack[ra].is_nil() {
                            let index = arg_bx(instruction);

                            let name =
                                match (index.checked_sub(1).and_then(|index| constants.get(index)))
                                    .as_ref()
                                    .map(|value| value.kind())
                                {
                                    Some(Kind::Str(name)) => {
                                        String::from_utf8_lossy(&name).into_owned()
                                    }
                                    _ => "?".to_owned(),
                                };

                            fail!(format!("global '{}' already defined", name));
                        }
                    }
                    OP_VARARGPREP => {}
                    OP_EXTRAARG => {}
                    OP_IN => {
                        let needle = self.stack[ra].clone();
                        let haystack = self.stack[base + arg_b(instruction)].clone();

                        let found = match (needle.kind(), haystack.kind()) {
                            (Kind::Str(needle), Kind::Str(haystack)) => {
                                needle.is_empty()
                                    || haystack
                                        .windows(needle.len())
                                        .any(|window| window == &needle[..])
                            }
                            (_, Kind::Table(table)) => {
                                let values: Vec<Value> = table.borrow().values().collect();
                                let mut found = false;

                                for value in &values {
                                    if attempt!(self.equals(&needle, value)) {
                                        found = true;
                                        break;
                                    }
                                }

                                found
                            }
                            (Kind::Str(_), other) => fail!(format!(
                                "expected second 'in' operand to be table or string, got {}",
                                other.type_name()
                            )),
                            (_, other) => fail!(format!(
                                "expected second 'in' operand to be table, got {}",
                                other.type_name()
                            )),
                        };

                        self.stack[ra].store(Value::Bool(found));
                    }
                    other => fail!(format!("unknown opcode {}", other)),
                }
            }
        }
    }

    fn global_next(&self) -> Value {
        self.globals.borrow().get_str("next")
    }

    fn return_from_frame(
        &mut self,
        stop: usize,
        mut results: Vec<Value>,
        yieldable: bool,
    ) -> Result<Option<Vec<Value>>, Error> {
        let base = self.frames.last().expect("frame").base;

        if !self.frames.last().expect("frame").closing().is_empty() {
            self.close_variables(base, None, yieldable)?;
        } else {
            self.close_upvalues(base);
        }

        let mut frame = self.frames.pop().expect("frame");
        let rest = frame.extra.as_mut().and_then(|extra| extra.rest.take());

        if let Some(rest) = rest {
            return self.finish(rest, results).map(|()| None);
        }

        if frame.reports_success() {
            results.insert(0, Value::Bool(true));
        }

        if self.frames.len() <= stop {
            return Ok(Some(results));
        }

        self.place_results(results, frame.ret, frame.wanted)?;
        Ok(None)
    }

    #[inline(always)]
    pub(crate) fn return_quickly(&mut self, stop: usize, at: usize, has_value: bool) -> bool {
        let depth = self.frames.len();

        if depth <= stop + 1 {
            return false;
        }

        let frame = unsafe { self.frames.get_unchecked(depth - 1) };

        if frame.wanted > 1
            || frame.extra.is_some()
            || Rc::strong_count(&frame.closure) < 2
            || self.open_top > frame.base
        {
            return false;
        }

        let (ret, wanted) = (frame.ret, frame.wanted);

        let count = if wanted < 0 {
            usize::from(has_value)
        } else {
            wanted as usize
        };

        let closure = unsafe {
            let length = self.frames.len() - 1;
            self.frames.set_len(length);
            std::ptr::read(self.frames.as_ptr().add(length)).closure
        };

        unsafe { Rc::decrement_strong_count(Rc::into_raw(closure)) };

        if count == 1 {
            if has_value && at < self.stack.len() && at != ret {
                unsafe {
                    let stack = self.stack.as_mut_ptr();
                    std::ptr::copy_nonoverlapping(
                        stack.add(at) as *const u64,
                        stack.add(ret) as *mut u64,
                        std::mem::size_of::<Value>() / 8,
                    );
                    std::ptr::write(stack.add(at), Value::Nil);
                }
            } else if !has_value {
                unsafe { std::ptr::write(&mut self.stack[ret], Value::Nil) };
            }
        }

        if wanted < 0 {
            self.top = ret + count;
        }

        true
    }

    #[inline(always)]
    fn rk(&self, instruction: u32, base: usize, constants: &[Value]) -> Value {
        if arg_k(instruction) {
            constants[arg_c(instruction)].clone()
        } else {
            self.stack[base + arg_c(instruction)].clone()
        }
    }
}

fn adjust_for_method(message: String, method: bool, name: &str) -> String {
    if !method {
        return message;
    }

    let Some(rest) = message.strip_prefix("bad argument #") else {
        return message;
    };

    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();

    let Ok(index) = digits.parse::<usize>() else {
        return message;
    };

    let tail = &rest[digits.len()..];

    if index == 1 {
        let reason = tail
            .split_once('(')
            .map_or("", |(_, reason)| reason.trim_end_matches(')'));
        return format!("calling '{name}' on bad self ({reason})");
    }

    format!("bad argument #{}{tail}", index - 1)
}

fn integer_digits(value: i64, buffer: &mut [u8; 20]) -> &[u8] {
    let mut magnitude = value.unsigned_abs();
    let mut at = buffer.len();

    loop {
        at -= 1;
        buffer[at] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;

        if magnitude == 0 {
            break;
        }
    }

    if value < 0 {
        at -= 1;
        buffer[at] = b'-';
    }

    &buffer[at..]
}

fn plain_length(values: &[Value]) -> Option<usize> {
    let mut digits = [0u8; 20];
    let mut total = 0usize;

    for value in values {
        total += match value.kind() {
            Kind::Str(text) => text.len(),
            Kind::Int(int) => integer_digits(int, &mut digits).len(),
            _ => return None,
        };
    }

    Some(total)
}

fn concat_plain(values: &[Value], length: usize) -> Value {
    let mut digits = [0u8; 20];
    let joined = Str::filled_with_marks(length, marks::of_values(values), |buffer| {
        let mut at = 0;

        for value in values {
            let piece = match (value.str_bytes(), value.int()) {
                (Some(text), _) => text,
                (None, Some(int)) => integer_digits(int, &mut digits),
                (None, None) => &[],
            };

            for (slot, byte) in buffer[at..at + piece.len()].iter_mut().zip(piece) {
                slot.write(*byte);
            }

            at += piece.len();
        }
    });

    Value::Str(joined)
}

fn concat_bytes(value: &Value) -> Option<Str> {
    match value.kind() {
        Kind::Str(text) => Some(text.clone()),
        Kind::Int(_) | Kind::Float(_) => Some(Str::from(number_text(value).as_bytes())),
        _ => None,
    }
}

pub fn display(value: &Value) -> String {
    match value.kind() {
        Kind::Nil => "nil".to_owned(),
        Kind::Bool(flag) => flag.to_string(),
        Kind::Int(int) => int.to_string(),
        Kind::Float(float) => format_float(float),
        Kind::Str(text) => String::from_utf8_lossy(&text).into_owned(),
        Kind::Table(_) => format!("table: 0x{:x}", value.identity()),
        Kind::Lua(_) => format!("function: 0x{:x}", value.identity()),
        Kind::Native(_) => format!("function: 0x{:x}", value.identity()),
        Kind::Thread(_) => format!("thread: 0x{:x}", value.identity()),
        Kind::LightUserdata(0) => "null".to_owned(),
        Kind::Userdata(_) | Kind::LightUserdata(_) => {
            format!("userdata: 0x{:x}", value.identity())
        }
    }
}

const NAME_KINDS: [&CStr; 6] = [
    c"local",
    c"global",
    c"field",
    c"method",
    c"upvalue",
    c"constant",
];

const YIELD_ACROSS_NATIVE: &str = "attempt to yield across a C-call boundary";
const NO_INTEGER: &str = "number has no integer representation";
const UNKNOWN_KEY: &str = "?";

/// Names the key of `list[key]`: the text itself, or the variable that holds the key in brackets.
fn describe_key(proto: &Proto, pc: usize, register: usize) -> String {
    let Some(described) = describe_register(proto, pc, register) else {
        return UNKNOWN_KEY.to_owned();
    };

    let (kind, name) = described
        .split_once(' ')
        .unwrap_or(("", described.as_str()));
    let name = name.trim_matches('\'');

    if kind == "constant" {
        name.to_owned()
    } else {
        format!("[{name}]")
    }
}

fn describe_register(proto: &Proto, pc: usize, register: usize) -> Option<String> {
    if let Some(name) = proto.local_name(register, pc) {
        return Some(format!("local '{}'", String::from_utf8_lossy(name)));
    }

    describe_written(proto, last_write(proto, pc, register)?)
}

/// Where the code before `pc` wrote to `register` last.
fn last_write(proto: &Proto, pc: usize, register: usize) -> Option<usize> {
    let mut setter = None;

    for (at, instruction) in proto.code.iter().enumerate().take(pc) {
        let op = opcode(*instruction);
        let a = arg_a(*instruction);

        let writes = match op {
            OP_LOADNIL => (a..=a + arg_b(*instruction)).contains(&register),
            OP_TFORCALL => register >= a + 2,
            OP_CALL | OP_TAILCALL | OP_TRYCALL => register >= a,
            OP_JMP => {
                let target = (at as i64 + 1 + arg_sj(*instruction)) as usize;

                if target <= pc && target > at && setter.is_some_and(|setter| setter < target) {
                    setter = None;
                }

                false
            }
            OP_SETTABUP | OP_SETTABLE | OP_SETI | OP_SETFIELD | OP_SETUPVAL | OP_SETLIST
            | OP_EQ | OP_LT | OP_LE | OP_EQK | OP_EQI | OP_LTI | OP_LEI | OP_GTI | OP_GEI
            | OP_TEST | OP_RETURN | OP_RETURN0 | OP_RETURN1 | OP_FORLOOP | OP_FORPREP
            | OP_TFORPREP | OP_TFORLOOP | OP_CLOSE | OP_TBC | OP_MMBIN | OP_MMBINI | OP_MMBINK
            | OP_EXTRAARG | OP_VARARGPREP | OP_ERRNNIL | OP_DEFER | OP_TRYTEST => false,
            _ => a == register,
        };

        if writes {
            setter = Some(at);
        }
    }

    setter
}

/// Names the value that the instruction at `at` writes.
fn describe_written(proto: &Proto, at: usize) -> Option<String> {
    let instruction = proto.code[at];

    let constant_name = |index: usize| match proto.constants.get(index).map(Value::kind) {
        Some(Kind::Str(name)) => Some(String::from_utf8_lossy(&name).into_owned()),
        _ => None,
    };

    match opcode(instruction) {
        OP_MOVE => {
            let source = arg_b(instruction);

            if source < arg_a(instruction) {
                return describe_register(proto, at, source);
            }

            None
        }
        OP_GETTABUP => {
            let name = constant_name(arg_c(instruction))?;
            let environment = proto
                .upvalues
                .get(arg_b(instruction))
                .and_then(|upvalue| upvalue.name.as_deref())
                .is_some_and(|upvalue| upvalue == b"_ENV");
            Some(if environment {
                format!("global '{name}'")
            } else {
                format!("field '{name}'")
            })
        }
        OP_GETFIELD => Some(format!("field '{}'", constant_name(arg_c(instruction))?)),
        OP_GETTABLE => Some(format!(
            "field '{}'",
            describe_key(proto, at, arg_c(instruction))
        )),
        OP_GETI => Some(format!("field '[{}]'", arg_c(instruction))),
        OP_SELF => Some(format!("method '{}'", constant_name(arg_c(instruction))?)),
        OP_GETUPVAL => {
            let name = proto.upvalues.get(arg_b(instruction))?.name.as_ref()?;
            Some(format!("upvalue '{}'", String::from_utf8_lossy(name)))
        }
        OP_LOADK => match proto.constants.get(arg_bx(instruction)).map(Value::kind) {
            Some(Kind::Str(text)) => Some(format!("constant '{}'", String::from_utf8_lossy(&text))),
            _ => None,
        },
        _ => None,
    }
}

pub fn numeric_less(left: &Value, right: &Value, or_equal: bool) -> Option<bool> {
    Some(match (left.kind(), right.kind()) {
        (Kind::Int(a), Kind::Int(b)) => {
            if or_equal {
                a <= b
            } else {
                a < b
            }
        }
        (Kind::Float(a), Kind::Float(b)) => {
            if or_equal {
                a <= b
            } else {
                a < b
            }
        }
        (Kind::Int(a), Kind::Float(b)) => int_less_float(a, b, or_equal),
        (Kind::Float(a), Kind::Int(b)) => float_less_int(a, b, or_equal),
        _ => return None,
    })
}

const TWO_63: f64 = 9_223_372_036_854_775_808.0;

fn int_less_float(int: i64, float: f64, or_equal: bool) -> bool {
    if float.is_nan() {
        return false;
    }

    if float >= TWO_63 {
        return true;
    }

    if float < -TWO_63 {
        return false;
    }

    if or_equal {
        int <= float.floor() as i64
    } else {
        int < float.ceil() as i64
    }
}

fn float_less_int(float: f64, int: i64, or_equal: bool) -> bool {
    if float.is_nan() {
        return false;
    }

    if float >= TWO_63 {
        return false;
    }

    if float < -TWO_63 {
        return true;
    }

    if or_equal {
        float.ceil() as i64 <= int
    } else {
        (float.floor() as i64) < int
    }
}

pub fn shift_left(value: i64, shift: i64) -> i64 {
    if shift <= -64 || shift >= 64 {
        0
    } else if shift >= 0 {
        ((value as u64) << shift) as i64
    } else {
        ((value as u64) >> (-shift)) as i64
    }
}

fn to_bit_integer(value: &Value) -> Option<i64> {
    match value.kind() {
        Kind::Int(int) => Some(int),
        Kind::Float(float) => float_to_int(float),
        _ => None,
    }
}

pub fn floor_mod_float(a: f64, b: f64) -> f64 {
    let remainder = a % b;

    if remainder != 0.0 && (remainder < 0.0) != (b < 0.0) {
        remainder + b
    } else {
        remainder
    }
}

pub fn arith(event: Event, left: &Value, right: &Value) -> Result<Option<Value>, Error> {
    if event.is_bitwise() {
        let (Some(a), Some(b)) = (to_bit_integer(left), to_bit_integer(right)) else {
            if matches!(left.kind(), Kind::Int(_) | Kind::Float(_))
                && matches!(right.kind(), Kind::Int(_) | Kind::Float(_))
            {
                return Err(Error::message(NO_INTEGER));
            }

            return Ok(None);
        };

        return Ok(Some(Value::Int(match event {
            Event::Band => a & b,
            Event::Bor => a | b,
            Event::Bxor => a ^ b,
            Event::Shl => shift_left(a, b),
            Event::Shr => shift_left(a, b.wrapping_neg()),
            _ => !a,
        })));
    }

    if let (Kind::Int(a), Kind::Int(b)) = (left.kind(), right.kind()) {
        let (a, b) = (a, b);
        return Ok(Some(match event {
            Event::Add => Value::Int(a.wrapping_add(b)),
            Event::Sub => Value::Int(a.wrapping_sub(b)),
            Event::Mul => Value::Int(a.wrapping_mul(b)),
            Event::Unm => Value::Int(a.wrapping_neg()),
            Event::Idiv => {
                if b == 0 {
                    return Err(Error::message("attempt to divide by zero"));
                }

                if b == -1 {
                    Value::Int(a.wrapping_neg())
                } else {
                    let quotient = a / b;
                    Value::Int(if (a % b != 0) && ((a < 0) != (b < 0)) {
                        quotient - 1
                    } else {
                        quotient
                    })
                }
            }
            Event::Mod => {
                if b == 0 {
                    return Err(Error::message("attempt to perform 'n%0'"));
                }

                if b == -1 {
                    Value::Int(0)
                } else {
                    let remainder = a % b;
                    Value::Int(if remainder != 0 && ((remainder < 0) != (b < 0)) {
                        remainder + b
                    } else {
                        remainder
                    })
                }
            }
            Event::Div => Value::Float(a as f64 / b as f64),
            Event::Pow => Value::Float((a as f64).powf(b as f64)),
            _ => return Ok(None),
        }));
    }

    let (Some(a), Some(b)) = (number_as_float(left), number_as_float(right)) else {
        return Ok(None);
    };

    Ok(Some(Value::Float(match event {
        Event::Add => a + b,
        Event::Sub => a - b,
        Event::Mul => a * b,
        Event::Div => a / b,
        Event::Pow => {
            if b == 2.0 {
                a * a
            } else {
                a.powf(b)
            }
        }
        Event::Idiv => (a / b).floor(),
        Event::Mod => {
            if b.is_infinite() && a.is_finite() {
                if (a >= 0.0) == (b > 0.0) { a } else { b }
            } else {
                floor_mod_float(a, b)
            }
        }
        Event::Unm => -a,
        _ => return Ok(None),
    })))
}

fn number_as_float(value: &Value) -> Option<f64> {
    match value.kind() {
        Kind::Int(int) => Some(int as f64),
        Kind::Float(float) => Some(float),
        _ => None,
    }
}

fn for_error(value: &Value, what: &str) -> String {
    format!(
        "bad 'for' {what} (number expected, got {})",
        value.type_name()
    )
}

fn for_prepare(slots: &mut [Value]) -> Result<bool, String> {
    if let (Kind::Int(init), Kind::Int(step)) = (slots[0].kind(), slots[2].kind()) {
        let (init, step) = (init, step);

        if step == 0 {
            return Err("'for' step is zero".to_owned());
        }

        let limit = match slots[1].kind() {
            Kind::Int(limit) => limit,
            other => {
                let Some(float) = other.to_float() else {
                    return Err(for_error(&slots[1], "limit"));
                };

                if float.is_nan() {
                    return Ok(true);
                }

                let rounded = if step < 0 {
                    float.ceil()
                } else {
                    float.floor()
                };

                if rounded >= TWO_63 {
                    if step < 0 {
                        return Ok(true);
                    }

                    i64::MAX
                } else if rounded < -TWO_63 {
                    if step > 0 {
                        return Ok(true);
                    }

                    i64::MIN
                } else {
                    rounded as i64
                }
            }
        };

        if if step > 0 { init > limit } else { init < limit } {
            return Ok(true);
        }

        let count = if step > 0 {
            let span = (limit as u64).wrapping_sub(init as u64);
            if step != 1 { span / step as u64 } else { span }
        } else {
            let span = (init as u64).wrapping_sub(limit as u64);
            span / ((-(step + 1)) as u64 + 1)
        };

        slots[0] = Value::Int(count as i64);
        slots[1] = Value::Int(step);
        slots[2] = Value::Int(init);
        return Ok(false);
    }

    let number = |value: &Value, what: &str| match value.kind() {
        Kind::Int(int) => Ok(int as f64),
        Kind::Float(float) => Ok(float),
        Kind::Str(text) => crate::value::parse_number(&text)
            .and_then(|parsed| number_as_float(&parsed))
            .ok_or_else(|| for_error(value, what)),
        _ => Err(for_error(value, what)),
    };

    let limit = number(&slots[1], "limit")?;
    let step = number(&slots[2], "step")?;
    let init = number(&slots[0], "initial value")?;

    if step == 0.0 {
        return Err("'for' step is zero".to_owned());
    }

    if if step > 0.0 {
        limit < init
    } else {
        init < limit
    } {
        return Ok(true);
    }

    slots[0] = Value::Float(limit);
    slots[1] = Value::Float(step);
    slots[2] = Value::Float(init);
    Ok(false)
}

fn hashed_key(interner: &mut crate::load::Interner, name: &str) -> (Value, u64) {
    let key = Value::Str(interner.intern(name.as_bytes()));
    let hash = crate::table::hash_key(&key).unwrap_or_default();
    (key, hash)
}

pub(crate) const ADD: u32 = 0;
pub(crate) const SUB: u32 = 1;
pub(crate) const MUL: u32 = 2;
pub(crate) const MOD: u32 = 3;
pub(crate) const DIV: u32 = 5;

#[inline(always)]
pub(crate) fn quick_arith(offset: u32, left: &Value, right: &Value) -> Option<Value> {
    if let Some((a, b)) = Value::small_ints(left, right) {
        return match offset {
            ADD => Value::small(a + b),
            SUB => Value::small(a - b),
            MUL => Value::small(a.wrapping_mul(b)),
            MOD if b > 0 => Value::small(a.rem_euclid(b)),
            DIV => Some(Value::Float(a as f64 / b as f64)),
            _ => None,
        };
    }

    let (a, b) = Value::floats(left, right)?;

    float_arith(offset, a, b)
}

#[inline(always)]
pub(crate) fn mixed_arith(offset: u32, left: &Value, right: &Value) -> Option<Value> {
    if Value::small_ints(left, right).is_some() {
        return quick_arith(offset, left, right);
    }

    let (a, b) = Value::widened_floats(left, right)?;

    float_arith(offset, a, b)
}

#[inline(always)]
fn float_arith(offset: u32, a: f64, b: f64) -> Option<Value> {
    match offset {
        ADD => Some(Value::Float(a + b)),
        SUB => Some(Value::Float(a - b)),
        MUL => Some(Value::Float(a * b)),
        DIV => Some(Value::Float(a / b)),
        _ => None,
    }
}

#[inline(always)]
pub(crate) fn number_order(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    if let Some((a, b)) = Value::small_ints(left, right) {
        return Some(a.cmp(&b));
    }

    match (left.kind(), right.kind()) {
        (Kind::Int(a), Kind::Int(b)) => Some(a.cmp(&b)),
        (Kind::Float(a), Kind::Float(b)) => a.partial_cmp(&b).or(Some(std::cmp::Ordering::Greater)),
        _ => None,
    }
}
