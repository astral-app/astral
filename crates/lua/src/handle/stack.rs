use core::ffi::{CStr, c_int, c_void};

use super::Lua;
use crate::api::{self as lua, CFunction, Hook};
use crate::debugger::{DebugRecord, text_of};

impl Lua {
    /// The call frame `level` levels up the stack, or `None` past the outermost one.
    pub fn frame(&self, level: c_int) -> Option<DebugRecord> {
        let mut record = unsafe { DebugRecord::empty() };
        let found = unsafe { lua::lua_getstack(self.as_ptr(), level, record.raw()) } != 0;

        found.then_some(record)
    }

    /// Fills `record` with the fields `what` names; `f` and `L` push values. A leading `>`,
    /// which would pop a function, is refused.
    pub fn frame_info(&mut self, record: &mut DebugRecord, what: &CStr) -> bool {
        if what.to_bytes().starts_with(b">") {
            return false;
        }

        unsafe { lua::lua_getinfo(self.as_ptr(), what.as_ptr(), record.raw()) != 0 }
    }

    /// Pushes the frame's local `slot` and returns its name, or pushes nothing and returns `None`.
    pub fn get_local(&mut self, record: &DebugRecord, slot: c_int) -> Option<String> {
        let name = unsafe { lua::lua_getlocal(self.as_ptr(), record.as_raw(), slot) };

        (!name.is_null()).then(|| text_of(name))
    }

    /// Pushes upvalue `slot` of the function at `function` and returns its name, or pushes
    /// nothing and returns `None`.
    pub fn get_upvalue(&mut self, function: c_int, slot: c_int) -> Option<String> {
        let name = unsafe { lua::lua_getupvalue(self.as_ptr(), function, slot) };

        (!name.is_null()).then(|| text_of(name))
    }

    /// Pops a value into upvalue `slot` of the function at `function`.
    pub fn set_upvalue(&mut self, function: c_int, slot: c_int) -> bool {
        unsafe { !lua::lua_setupvalue(self.as_ptr(), function, slot).is_null() }
    }

    /// Pushes the metatable of the value at `index`, or pushes nothing and returns `false`.
    pub fn get_metatable(&mut self, index: c_int) -> bool {
        unsafe { lua::lua_getmetatable(self.as_ptr(), index) != 0 }
    }

    /// Pops a table or nil and sets it as the metatable of the value at `index`.
    pub fn set_metatable(&mut self, index: c_int) {
        unsafe { lua::lua_setmetatable(self.as_ptr(), index) };
    }

    pub fn push_function(&mut self, function: CFunction) {
        unsafe { lua::lua_pushcclosure(self.as_ptr(), function, 0) }
    }

    /// Pushes `value`'s address; reading it back is the caller's unsafe step.
    pub fn push_light_userdata<T>(&mut self, value: &mut T) {
        unsafe { lua::lua_pushlightuserdata(self.as_ptr(), (value as *mut T).cast()) }
    }

    /// Compiles `source` and pushes the chunk, or pushes the error message; returns the status.
    /// Loads bytecode astral compiled itself, such as the prelude, without running the verifier on it.
    pub fn load_trusted_bytecode(&mut self, bytecode: &[u8], name: &CStr) -> c_int {
        unsafe {
            lua::luaL_loadbufferx(
                self.as_ptr(),
                bytecode.as_ptr().cast(),
                bytecode.len(),
                name.as_ptr(),
                c"b".as_ptr(),
            )
        }
    }

    pub fn load(&mut self, source: &[u8], name: &CStr, mode: &CStr) -> c_int {
        if let Some(bytecode) = crate::compiler::compile_text(source, name, mode) {
            return unsafe {
                lua::luaL_loadbufferx(
                    self.as_ptr(),
                    bytecode.as_ptr().cast(),
                    bytecode.len(),
                    name.as_ptr(),
                    c"b".as_ptr(),
                )
            };
        }

        if let Err(message) = crate::bytecode_check::check(source) {
            return unsafe { crate::bytecode_check::push_rejection(self.as_ptr(), &message) };
        }

        unsafe {
            lua::luaL_loadbufferx(
                self.as_ptr(),
                source.as_ptr().cast(),
                source.len(),
                name.as_ptr(),
                mode.as_ptr(),
            )
        }
    }

    /// Opens a library as `require` would, sets it as a global and leaves it on the stack.
    pub fn require_library(&mut self, name: &CStr, open: CFunction) {
        unsafe { lua::luaL_requiref(self.as_ptr(), name.as_ptr(), open, 1) }
    }

    pub fn set_hook(&mut self, hook: Option<Hook>, mask: c_int, count: c_int) {
        unsafe { lua::lua_sethook(self.as_ptr(), hook, mask, count) }
    }

    /// The user pointer the state's allocator was created with.
    pub fn allocator_data(&self) -> *mut c_void {
        let mut user = core::ptr::null_mut();
        unsafe { lua::lua_getallocf(self.as_ptr(), &mut user) };

        user
    }
}
