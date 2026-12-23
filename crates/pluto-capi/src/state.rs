use astral_pluto_vm::Kind;
use astral_pluto_vm::Str;
use core::ffi::{c_char, c_int, c_void};
use std::cell::RefCell;
use std::ffi::CStr;
use std::rc::Rc;

use astral_pluto_vm::{Error, TableRef, Value, Vm};

use crate::{Alloc, REGISTRYINDEX, RIDX_GLOBALS, RIDX_MAINTHREAD};

const FIRST_REFERENCE: c_int = 3;
const RECENT_STRINGS: usize = 256;
const LONGEST_RECENT: usize = 40;

pub type Upvalues = Rc<RefCell<Vec<Value>>>;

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
    name: Option<Str>,
    recent: Box<[Option<Str>; RECENT_STRINGS]>,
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
    pub fn create(vm: Vm, allocate: Option<Alloc>, user: *mut c_void) -> *mut LuaState {
        let vm = Box::into_raw(Box::new(vm));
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
            name: None,
            recent: Box::new([const { None }; RECENT_STRINGS]),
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
        unsafe {
            let lua = &mut (*allocation).state;
            lua.stack.clear();
            lua.registry = Value::Nil;
            lua.recent.fill(None);
            lua.vm().close();
            drop(Box::from_raw(lua.vm));
            drop(Box::from_raw(allocation));
        }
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

    /// Holds the last function name that was looked up, so its pointer stays valid.
    pub fn keep_name(&mut self, name: Str) -> *const c_char {
        c_string(self.name.insert(name))
    }

    /// A string with these bytes, shared with the last one made from them when it is short.
    pub fn text(&mut self, bytes: &[u8]) -> Str {
        self.recent_or(bytes, |vm| vm.shared_text(bytes))
    }

    /// The string the VM keeps for a field or global name.
    pub fn name(&mut self, bytes: &[u8]) -> Str {
        self.recent_or(bytes, |vm| vm.name(bytes))
    }

    fn recent_or(&mut self, bytes: &[u8], make: impl FnOnce(&mut Vm) -> Str) -> Str {
        if bytes.len() > LONGEST_RECENT || !astral_pluto_vm::marks::current().is_empty() {
            return Str::from(bytes);
        }

        let place = astral_pluto_vm::hash_bytes(bytes) as usize % RECENT_STRINGS;

        if let Some(known) = &self.recent[place]
            && known[..] == *bytes
        {
            return known.clone();
        }

        let text = make(self.vm());
        self.recent[place] = Some(text.clone());
        text
    }

    pub fn key(&mut self, name: &CStr) -> Value {
        Value::Str(self.name(name.to_bytes()))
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

/// Valid for as long as something in the VM holds `text`.
pub fn c_string(text: &Str) -> *const c_char {
    if text.is_empty() {
        return c"".as_ptr();
    }

    Str::as_ptr(text).cast()
}
