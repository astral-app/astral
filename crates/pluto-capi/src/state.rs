use astral_pluto_vm::Kind;
use astral_pluto_vm::Str;
use core::ffi::{c_char, c_int, c_void};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use astral_pluto_vm::{Error, TableRef, Value, Vm};

use crate::{Alloc, REGISTRYINDEX, RIDX_GLOBALS, RIDX_MAINTHREAD};

const FIRST_REFERENCE: c_int = 3;
const MIN_STRING_SWEEP: usize = 256;

pub type Upvalues = Rc<RefCell<Vec<Value>>>;
type TerminatedCopy = (Str, Box<[u8]>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Host,
    Function,
    Hook,
}

pub struct Frame {
    pub base: usize,
    pub upvalues: Option<Upvalues>,
    pub kind: FrameKind,
}

pub struct LuaState {
    vm: *mut Vm,
    pub stack: Vec<Value>,
    pub frames: Vec<Frame>,
    pub registry: Value,
    pub pending: Option<Value>,
    pub preempting: bool,
    pub allocate: Alloc,
    pub user: *mut c_void,
    strings: HashMap<usize, TerminatedCopy>,
    sweep_at: usize,
    free_references: Vec<c_int>,
    next_reference: c_int,
}

/// Pluto keeps one pointer of host data in front of every state.
#[repr(C)]
struct Allocation {
    extra_space: usize,
    state: LuaState,
}

pub enum Slot {
    Stack(usize),
    Registry,
    Upvalue(usize),
    Missing,
}

unsafe extern "C" fn refuse_allocation(
    _: *mut c_void,
    _: *mut c_void,
    _: usize,
    _: usize,
) -> *mut c_void {
    core::ptr::null_mut()
}

impl LuaState {
    pub fn create(allocate: Option<Alloc>, user: *mut c_void) -> *mut LuaState {
        let vm = Box::into_raw(Box::new(Vm::new()));
        let mut state = LuaState {
            vm,
            stack: Vec::with_capacity(64),
            frames: vec![Frame {
                base: 0,
                upvalues: None,
                kind: FrameKind::Host,
            }],
            registry: Value::Nil,
            pending: None,
            preempting: false,
            allocate: allocate.unwrap_or(refuse_allocation),
            user,
            strings: HashMap::new(),
            sweep_at: MIN_STRING_SWEEP,
            free_references: Vec::new(),
            next_reference: FIRST_REFERENCE,
        };
        let registry = state.vm().new_table();
        let globals = Value::Table(state.vm().globals.clone());
        let (main, _) = state.vm().running();
        {
            let mut table = registry.borrow_mut();
            let _ = table.set(Value::Int(RIDX_MAINTHREAD), main);
            let _ = table.set(Value::Int(RIDX_GLOBALS), globals);
        }
        state.registry = Value::Table(registry);
        let allocation = Box::into_raw(Box::new(Allocation {
            extra_space: 0,
            state,
        }));

        unsafe { &raw mut (*allocation).state }
    }

    pub unsafe fn destroy(state: *mut LuaState) {
        let allocation = unsafe {
            state
                .cast::<u8>()
                .sub(core::mem::offset_of!(Allocation, state))
                .cast::<Allocation>()
        };
        let allocation = unsafe { Box::from_raw(allocation) };
        drop(unsafe { Box::from_raw(allocation.state.vm) });
    }

    #[allow(clippy::mut_from_ref)]
    pub fn vm(&self) -> &mut Vm {
        unsafe { &mut *self.vm }
    }

    pub fn base(&self) -> usize {
        self.frames.last().map_or(0, |frame| frame.base)
    }

    pub fn frame_kind(&self) -> FrameKind {
        self.frames
            .last()
            .map_or(FrameKind::Host, |frame| frame.kind)
    }

    pub fn top(&self) -> c_int {
        (self.stack.len() - self.base()) as c_int
    }

    pub fn slot(&self, index: c_int) -> Slot {
        if index > 0 {
            let at = self.base() + index as usize - 1;
            return if at < self.stack.len() {
                Slot::Stack(at)
            } else {
                Slot::Missing
            };
        }

        if index == REGISTRYINDEX {
            return Slot::Registry;
        }

        if index < REGISTRYINDEX {
            return Slot::Upvalue((REGISTRYINDEX - index) as usize);
        }

        let at = self.stack.len() as isize + index as isize;
        if index != 0 && at >= self.base() as isize {
            Slot::Stack(at as usize)
        } else {
            Slot::Missing
        }
    }

    pub fn exists(&self, index: c_int) -> bool {
        match self.slot(index) {
            Slot::Missing => false,
            Slot::Upvalue(number) => self
                .upvalues()
                .is_some_and(|upvalues| number >= 1 && number <= upvalues.borrow().len()),
            _ => true,
        }
    }

    fn upvalues(&self) -> Option<&Upvalues> {
        self.frames.last().and_then(|frame| frame.upvalues.as_ref())
    }

    pub fn get(&self, index: c_int) -> Value {
        match self.slot(index) {
            Slot::Stack(at) => self.stack[at].clone(),
            Slot::Registry => self.registry.clone(),
            Slot::Upvalue(number) => self
                .upvalues()
                .and_then(|upvalues| upvalues.borrow().get(number - 1).cloned())
                .unwrap_or_default(),
            Slot::Missing => Value::Nil,
        }
    }

    pub fn set(&mut self, index: c_int, value: Value) {
        match self.slot(index) {
            Slot::Stack(at) => self.stack[at] = value,
            Slot::Upvalue(number) => {
                if let Some(upvalues) = self.upvalues()
                    && let Some(cell) = upvalues.borrow_mut().get_mut(number - 1)
                {
                    *cell = value;
                }
            }
            Slot::Registry | Slot::Missing => {}
        }
    }

    pub fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    pub fn pop(&mut self) -> Value {
        if self.stack.len() > self.base() {
            self.stack.pop().unwrap_or_default()
        } else {
            Value::Nil
        }
    }

    pub fn absolute(&self, index: c_int) -> c_int {
        if index > 0 || index <= REGISTRYINDEX {
            index
        } else {
            self.top() + index + 1
        }
    }

    pub fn raise(&mut self, error: Error) {
        self.pending = Some(error.value());
    }

    pub fn raise_text(&mut self, text: &str) {
        self.pending = Some(Value::str(text));
    }

    pub fn registry_table(&self) -> Option<TableRef> {
        match self.registry.kind() {
            Kind::Table(table) => Some(table.clone()),
            _ => None,
        }
    }

    pub fn c_string(&mut self, text: &Str) -> *const c_char {
        let key = text.as_ptr() as usize;

        if let Some((_, terminated)) = self.strings.get(&key) {
            return terminated.as_ptr().cast();
        }

        if self.strings.len() >= self.sweep_at {
            self.strings
                .retain(|_, (owner, _)| Str::strong_count(owner) > 1);
            self.sweep_at = (self.strings.len() * 2).max(MIN_STRING_SWEEP);
        }

        let mut terminated = Vec::with_capacity(text.len() + 1);
        terminated.extend_from_slice(text);
        terminated.push(0);
        let terminated = terminated.into_boxed_slice();
        let pointer = terminated.as_ptr().cast();
        self.strings.insert(key, (text.clone(), terminated));
        pointer
    }

    pub fn reference(&mut self) -> c_int {
        self.free_references.pop().unwrap_or_else(|| {
            let reference = self.next_reference;
            self.next_reference += 1;
            reference
        })
    }

    pub fn release_reference(&mut self, reference: c_int) {
        if reference >= FIRST_REFERENCE {
            self.free_references.push(reference);
        }
    }
}

pub fn state<'a>(pointer: *mut LuaState) -> &'a mut LuaState {
    unsafe { &mut *pointer }
}
