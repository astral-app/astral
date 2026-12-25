use core::ffi::c_int;
use std::rc::Rc;

use astral_pluto_vm::{Error, HookFn, Kind, Str, Value as Held};

use super::calls::in_frame;
use super::{Lua, count_of};
use crate::api::{Flow, FrameInfo, HookEvent, HookMask};
use crate::state::FrameKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallFrame {
    Host,
    Plugin(usize),
}

#[derive(Clone)]
pub struct Hook(Rc<HookFn>);

fn text_of(name: &Str) -> String {
    String::from_utf8_lossy(name).into_owned()
}

impl Lua {
    pub fn hook(
        &self,
        body: impl Fn(&mut Lua, HookEvent) -> Result<Flow, String> + 'static,
    ) -> Hook {
        let state = self.state;

        Hook(Rc::new(move |_, event| {
            in_frame(
                state,
                FrameKind::Hook,
                None,
                |_, _| {},
                |lua| body(lua, event),
                |vm, _, flow, _| match flow {
                    Flow::Continue => Ok(()),
                    Flow::Preempt if vm.can_preempt() => Err(vm.preempt()),
                    Flow::Preempt => Err(Error::Runtime(Held::str(
                        "attempt to yield from outside a coroutine",
                    ))),
                },
            )
        }))
    }

    pub fn set_hook(&mut self, hook: &Hook, mask: HookMask) {
        self.vm().set_hook(Some(hook.0.clone()), mask);
    }

    /// Runs `work` under `hook` in place of the one that is set, also from within that one.
    pub fn under_hook<T>(
        &mut self,
        hook: &Hook,
        mask: HookMask,
        work: impl FnOnce(&mut Lua) -> T,
    ) -> T {
        let replaced = self.vm().replace_hook(hook.0.clone(), mask);
        let result = work(self);
        self.vm().restore_hook(replaced);
        result
    }

    pub fn clear_hook(&mut self) {
        self.vm().set_hook(None, HookMask::default());
    }

    pub fn frame(&mut self, level: c_int) -> Option<CallFrame> {
        let level = usize::try_from(level).ok()?;

        let level = if self.state().frame.kind == FrameKind::Function {
            let Some(level) = level.checked_sub(1) else {
                return Some(CallFrame::Host);
            };

            level
        } else {
            level
        };

        (level < self.vm().frame_count()).then_some(CallFrame::Plugin(level))
    }

    pub fn frame_info(&mut self, frame: CallFrame) -> Option<FrameInfo> {
        match frame {
            CallFrame::Host => None,
            CallFrame::Plugin(level) => self.vm().frame_info(level),
        }
    }

    pub fn frame_name(&mut self, frame: CallFrame) -> Option<String> {
        match frame {
            CallFrame::Host => None,
            CallFrame::Plugin(level) => self.vm().frame_name(level).map(|(name, _)| text_of(&name)),
        }
    }

    pub fn push_frame_function(&mut self, frame: CallFrame) -> bool {
        let CallFrame::Plugin(level) = frame else {
            return false;
        };

        let Some(function) = self.vm().frame_function(level) else {
            return false;
        };

        self.push(function);

        true
    }

    /// Pushes the frame's local `slot` and returns its name, or pushes nothing and returns `None`.
    pub fn get_local(&mut self, frame: CallFrame, slot: c_int) -> Option<String> {
        let (CallFrame::Plugin(level), 1..) = (frame, slot) else {
            return None;
        };

        let (name, value) = self.vm().frame_local(level, count_of(slot))?;
        self.push(value);

        Some(text_of(&name))
    }

    /// Pops a value into the frame's local `slot`.
    pub fn set_local(&mut self, frame: CallFrame, slot: c_int) -> bool {
        let (CallFrame::Plugin(level), 1..) = (frame, slot) else {
            return false;
        };

        let value = self.state_mut().pop();

        self.vm().set_frame_local(level, count_of(slot), value)
    }

    /// Pushes the error that was raised last, and gives the source of what catches it.
    pub(crate) fn push_failing(&mut self) -> Option<Option<Str>> {
        let failing = self.vm().failing()?.clone();
        self.push(failing.error);

        Some(failing.caught_in)
    }

    /// Pushes upvalue `slot` of the function at `function` and returns its name, or pushes
    /// nothing and returns `None`.
    pub fn get_upvalue(&mut self, function: c_int, slot: c_int) -> Option<String> {
        let function = self.held(function);

        let Kind::Lua(closure) = function.kind() else {
            return None;
        };

        let (name, value) = self.vm().upvalue(&closure, count_of(slot))?;
        self.push(value);

        Some(text_of(&name))
    }

    /// Pops a value into upvalue `slot` of the function at `function`.
    pub fn set_upvalue(&mut self, function: c_int, slot: c_int) -> bool {
        let function = self.held(function);

        let Kind::Lua(closure) = function.kind() else {
            return false;
        };

        let slot = count_of(slot);

        if self.vm().upvalue(&closure, slot).is_none() {
            return false;
        }

        let value = self.state_mut().pop();

        self.vm().set_upvalue(&closure, slot, value)
    }

    pub(crate) fn defined_at(&self, index: c_int) -> Option<(Str, i32)> {
        match self.at(index)?.kind() {
            Kind::Lua(closure) => Some((closure.proto.source.clone(), closure.proto.line_defined)),
            _ => None,
        }
    }

    /// The chunk and line that is running.
    pub(crate) fn running_place(&mut self) -> Option<(Str, i32)> {
        self.vm().running_place()
    }

    pub(crate) fn located(&mut self, message: &str) -> String {
        match self.vm().where_at(1) {
            Some(place) => format!("{place} {message}"),
            None => message.to_owned(),
        }
    }
}
