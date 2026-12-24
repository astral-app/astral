use core::ffi::c_int;
use core::ptr::NonNull;
use std::rc::Rc;

use astral_pluto_vm::{Error, Pausable, Trace, Value as Held, Vm};

use super::{Lua, count_of};
use crate::api::{ALL_RESULTS, HostFunction, REGISTRYINDEX, State};
use crate::state::{Frame, FrameKind};

const HOST_FUNCTION: &str = "?";
const LOADED: &str = "_LOADED";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Called {
    Finished,
    Paused,
    Failed,
}

pub(super) fn in_frame<A, R>(
    state: NonNull<State>,
    kind: FrameKind,
    upvalues: Option<Rc<[Held]>>,
    enter: impl FnOnce(&mut Vm, &mut Vec<Held>),
    body: impl FnOnce(&mut Lua) -> Result<A, String>,
    leave: impl FnOnce(&mut Vm, &mut Vec<Held>, A, usize) -> Result<R, Error>,
) -> Result<R, Error> {
    let mut lua = Lua { state };
    let (state, vm) = lua.parts();
    let base = state.stack.len();
    let outer = core::mem::replace(
        &mut state.frame,
        Frame {
            base,
            upvalues,
            kind,
            raised: None,
        },
    );
    enter(vm, &mut state.stack);
    let returned = body(&mut lua);
    let (state, vm) = lua.parts();
    let raised = core::mem::replace(&mut state.frame, outer).raised;

    let outcome = match (returned, raised) {
        (Err(message), _) => Err(Error::Runtime(Held::Str(
            state.text(vm, message.as_bytes()),
        ))),
        (Ok(_), Some(error)) => Err(Error::Runtime(error)),
        (Ok(answer), None) => leave(vm, &mut state.stack, answer, base),
    };

    state.stack.truncate(base);

    outcome
}

fn run<R>(
    state: NonNull<State>,
    function: HostFunction,
    upvalues: Rc<[Held]>,
    enter: impl FnOnce(&mut Vm, &mut Vec<Held>),
    leave: impl FnOnce(&mut Vm, std::vec::Drain<'_, Held>) -> Result<R, Error>,
) -> Result<R, Error> {
    in_frame(
        state,
        FrameKind::Function,
        Some(upvalues),
        enter,
        function,
        |vm, stack, results, base| {
            let start = stack.len().saturating_sub(count_of(results)).max(base);

            leave(vm, stack.drain(start..))
        },
    )
}

fn closure(state: NonNull<State>, function: HostFunction, upvalues: Rc<[Held]>) -> Held {
    let shared = upvalues.clone();

    Held::native_from_host(
        HOST_FUNCTION,
        move |_, arguments| {
            run(
                state,
                function,
                upvalues.clone(),
                |_, stack| stack.extend(arguments),
                |_, results| Ok(results.collect()),
            )
        },
        move |_, base, count| {
            run(
                state,
                function,
                shared.clone(),
                |vm, stack| vm.take_arguments(base, count, stack),
                |vm, results| vm.leave_results(base, results),
            )
        },
    )
}

impl Lua {
    fn take(&mut self, count: c_int) -> Vec<Held> {
        let state = self.state_mut();
        let start = state
            .stack
            .len()
            .saturating_sub(count_of(count))
            .max(state.frame.base);

        state.stack.split_off(start)
    }

    pub fn push_closure(&mut self, function: HostFunction, upvalues: c_int) {
        let upvalues = self.take(upvalues).into();
        let closure = closure(self.state, function, upvalues);
        self.push(closure);
    }

    pub fn push_function(&mut self, function: HostFunction) {
        self.push_closure(function, 0);
    }

    pub fn pcall(&mut self, arguments: c_int, results: c_int) -> bool {
        let arguments = self.take(arguments);
        let function = self.state_mut().pop();

        let outcome = self.vm().call(function, arguments);

        self.push_outcome(outcome.map(Pausable::Finished), results) == Called::Finished
    }

    pub(crate) fn call_pausable(&mut self, arguments: c_int, results: c_int) -> Called {
        let arguments = self.take(arguments);
        let function = self.state_mut().pop();
        let outcome = self.vm().call_pausable(function, arguments);

        self.push_outcome(outcome, results)
    }

    pub(crate) fn resume_paused(&mut self, results: c_int) -> Called {
        let rest = self.state_mut().pop();
        let outcome = self.vm().resume_paused(&rest);

        self.push_outcome(outcome, results)
    }

    fn push_outcome(&mut self, outcome: Result<Pausable, Error>, results: c_int) -> Called {
        match outcome {
            Ok(Pausable::Finished(mut values)) => {
                if results != ALL_RESULTS {
                    values.resize(count_of(results), Held::Nil);
                }

                self.state_mut().stack.append(&mut values);

                Called::Finished
            }
            Ok(Pausable::Paused(rest)) => {
                self.push(rest);

                Called::Paused
            }
            Err(error) => {
                self.push(error.value());

                Called::Failed
            }
        }
    }

    /// Opens a library as `require` would, sets it as a global and leaves it on the stack.
    pub fn require_library(&mut self, name: &str, open: HostFunction) {
        let name = self.name(name);
        self.get_field(REGISTRYINDEX, LOADED);

        if !self.is_table(-1) {
            self.pop(1);
            self.new_table();
            self.push_value(-1);
            self.set_field(REGISTRYINDEX, LOADED);
        }

        self.push(name.clone());
        self.raw_get(-2);

        if !self.to_bool(-1) {
            self.pop(1);
            self.push(name.clone());
            self.push_function(open);
            self.push(name.clone());
            let opened = self.vm_call_one();

            let stored = if opened.is_nil() {
                Held::Bool(true)
            } else {
                opened.clone()
            };

            self.push(stored);
            self.raw_set(-3);
            self.push(opened);
        }

        self.remove(-2);
        let module = self.held(-1);
        let _ = self.vm().globals.borrow_mut().set(name, module);
    }

    pub fn open_libraries(&mut self, libraries: &[(&str, HostFunction)]) {
        for (name, open) in libraries {
            self.require_library(name, *open);
            self.pop(1);
        }
    }

    fn vm_call_one(&mut self) -> Held {
        let arguments = self.take(1);
        let function = self.state_mut().pop();
        let outcome = self
            .vm()
            .call(function, arguments)
            .map(|results| results.into_iter().next().unwrap_or_default());

        self.settled(outcome)
    }

    pub(crate) fn push_globals(&mut self) {
        let globals = self.globals();
        self.push(globals);
    }

    pub(crate) fn push_library(&mut self, name: &str) {
        let library = self.vm().global(name);
        self.push(library);
    }

    pub(crate) fn push_debug_library(&mut self) {
        let library = self.vm().debug_library();
        self.push(Held::Table(library));
    }

    pub fn collect_garbage(&mut self) {
        self.vm().collect_garbage();
    }

    pub fn memory(&self) -> usize {
        unsafe { self.state().vm.as_ref() }.memory()
    }

    pub fn limit_memory(&mut self, bytes: usize) {
        self.vm().set_memory_limit(bytes);
    }

    pub(crate) fn mark_task(&mut self, index: c_int) {
        let coroutine = self.held(index);
        self.vm().mark_task(&coroutine);
    }

    pub(crate) fn can_preempt(&mut self) -> bool {
        self.vm().can_preempt()
    }

    /// Where the error on top of the stack was raised, once.
    pub(crate) fn take_trace(&mut self) -> Option<Trace> {
        let error = self.held(-1);

        self.vm().take_trace(&error)
    }
}
