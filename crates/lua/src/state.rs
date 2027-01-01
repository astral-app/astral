use core::ffi::c_int;
use core::ptr::NonNull;
use std::rc::Rc;

use astral_pluto_vm::{Error, Kind, Str, TableRef, Value, Vm, hash_bytes, marks, origins};

use crate::api::{GLOBALS, Integer, REGISTRYINDEX};

const MAIN_THREAD: Integer = 1;
const FIRST_REFERENCE: c_int = 3;
const RECENT_STRINGS: usize = 256;
const LONGEST_RECENT: usize = 40;
const STACK_CAPACITY: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameKind {
    Host,
    Function,
    Hook,
}

pub(crate) struct Frame {
    pub(crate) base: usize,
    pub(crate) upvalues: Option<Rc<[Value]>>,
    pub(crate) kind: FrameKind,
    pub(crate) raised: Option<Value>,
}

pub struct State {
    pub(crate) vm: NonNull<Vm>,
    pub(crate) stack: Vec<Value>,
    pub(crate) frame: Frame,
    registry: Value,
    recent: Box<[Option<Str>; RECENT_STRINGS]>,
    free_references: Vec<c_int>,
    next_reference: c_int,
}

impl State {
    pub(crate) fn create(vm: Vm) -> NonNull<State> {
        let mut vm = Box::new(vm);
        let registry = vm.new_table();
        let globals = Value::Table(vm.globals.clone());
        let (main, _) = vm.running();
        let _ = registry.borrow_mut().set(Value::Int(MAIN_THREAD), main);
        let _ = registry.borrow_mut().set(Value::Int(GLOBALS), globals);

        NonNull::from(Box::leak(Box::new(State {
            vm: NonNull::from(Box::leak(vm)),
            stack: Vec::with_capacity(STACK_CAPACITY),
            frame: Frame {
                base: 0,
                upvalues: None,
                kind: FrameKind::Host,
                raised: None,
            },
            registry: Value::Table(registry),
            recent: Box::new([const { None }; RECENT_STRINGS]),
            free_references: Vec::new(),
            next_reference: FIRST_REFERENCE,
        })))
    }

    /// # Safety
    ///
    /// `state` must come from [`State::create`], and nothing may use it afterwards.
    pub(crate) unsafe fn destroy(state: NonNull<State>) {
        let State { vm, .. } = *unsafe { Box::from_raw(state.as_ptr()) };
        let mut vm = unsafe { Box::from_raw(vm.as_ptr()) };
        vm.close();
    }

    pub(crate) fn top(&self) -> c_int {
        (self.stack.len() - self.frame.base) as c_int
    }

    pub(crate) fn slot(&self, index: c_int) -> Option<usize> {
        let distance = index.unsigned_abs() as usize;

        let at = if index > 0 {
            self.frame.base + distance - 1
        } else {
            self.stack.len().checked_sub(distance)?
        };

        (at >= self.frame.base && at < self.stack.len()).then_some(at)
    }

    pub(crate) fn at(&self, index: c_int) -> Option<&Value> {
        if index > REGISTRYINDEX {
            return self.slot(index).map(|at| &self.stack[at]);
        }

        if index == REGISTRYINDEX {
            return Some(&self.registry);
        }

        self.frame
            .upvalues
            .as_ref()?
            .get((REGISTRYINDEX - index) as usize - 1)
    }

    pub(crate) fn table(&self, index: c_int) -> Option<TableRef> {
        match self.at(index)?.kind() {
            Kind::Table(table) => Some((*table).clone()),
            _ => None,
        }
    }

    pub(crate) fn pop(&mut self) -> Value {
        if self.stack.len() > self.frame.base {
            self.stack.pop().unwrap_or_default()
        } else {
            Value::Nil
        }
    }

    pub(crate) fn raise(&mut self, error: &Error) {
        self.frame.raised = Some(error.value());
    }

    pub(crate) fn raise_text(&mut self, text: &str) {
        self.frame.raised = Some(Value::str(text));
    }

    /// A string with these bytes, shared with the last one made from them when it is short.
    pub(crate) fn text(&mut self, vm: &mut Vm, bytes: &[u8]) -> Str {
        let text = self.recent_or(bytes, || vm.shared_text(bytes));
        vm.adopt(bytes.len());

        text
    }

    /// The string the VM keeps for a field or global name.
    pub(crate) fn name(&mut self, vm: &mut Vm, name: &str) -> Value {
        Value::Str(origins::quiet(|| {
            self.recent_or(name.as_bytes(), || vm.name(name.as_bytes()))
        }))
    }

    fn recent_or(&mut self, bytes: &[u8], make: impl FnOnce() -> Str) -> Str {
        if bytes.len() > LONGEST_RECENT || !marks::current().is_empty() || origins::is_following() {
            return Str::from(bytes);
        }

        let recent = &mut self.recent[hash_bytes(bytes) as usize % RECENT_STRINGS];

        match recent {
            Some(known) if known[..] == *bytes => known.clone(),
            _ => recent.insert(make()).clone(),
        }
    }

    pub(crate) fn take_reference(&mut self) -> c_int {
        self.free_references.pop().unwrap_or_else(|| {
            let reference = self.next_reference;
            self.next_reference += 1;

            reference
        })
    }

    pub(crate) fn release_reference(&mut self, reference: c_int) {
        if reference >= FIRST_REFERENCE {
            self.free_references.push(reference);
        }
    }
}
