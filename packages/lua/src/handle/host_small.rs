use serde_json::Value;

use super::Lua;
use crate::api::{self as lua, CFunction};
use crate::host::Plugin;

impl Lua {
    /// Pushes `body` as a C closure whose one upvalue is `plugin`, the shape every host function
    /// has. `plugin` is only stored here; the host functions that read it back rely on it staying
    /// alive for as long as the closure can run.
    pub fn push_host_function(&mut self, plugin: *mut Plugin, body: CFunction) {
        unsafe {
            lua::lua_pushlightuserdata(self.as_ptr(), plugin.cast());
            lua::lua_pushcclosure(self.as_ptr(), body, 1);
        }
    }

    /// Pops a table and sets it as the metatable of the value at `index`.
    pub fn set_metatable(&mut self, index: core::ffi::c_int) {
        unsafe { lua::lua_setmetatable(self.as_ptr(), index) };
    }

    /// Pushes `value` as Lua, catching errors such as running out of memory; on failure nothing
    /// is left on the stack.
    pub fn push_json_protected(&mut self, value: &Value, depth: i32) -> bool {
        unsafe { crate::json::push_json_protected(self.as_ptr(), value, depth) }
    }

    /// Pushes the `astral.enums` table.
    pub fn push_enums(&mut self) {
        unsafe { crate::enums::push_all(self.as_ptr()) }
    }
}
