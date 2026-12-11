use core::ffi::c_int;

use super::Lua;
use crate::api::{self as lua, CFunction};
use crate::host::Plugin;

impl Lua {
    /// The handle for a plugin's own state, or `None` once the plugin has closed it. Callers hold
    /// the host lock, so the state stays open while the handle is used.
    pub fn of_plugin(plugin: &Plugin) -> Option<Self> {
        let state = plugin.state();

        (!state.is_null()).then(|| unsafe { Self::from_raw(state) })
    }

    /// Pushes a C function with the `upvalues` values on top of the stack as its upvalues.
    pub fn push_closure(&mut self, function: CFunction, upvalues: c_int) {
        unsafe { lua::lua_pushcclosure(self.as_ptr(), function, upvalues) }
    }

    /// Sets `key` to `value` in the table on top of the stack.
    pub fn set_text(&mut self, key: &str, value: &str) {
        self.push_str(value);
        self.set_field(-2, key);
    }

    /// Sets `key` to `value` in the table on top of the stack, unless `value` is empty.
    pub fn set_optional(&mut self, key: &str, value: &str) {
        if !value.is_empty() {
            self.set_text(key, value);
        }
    }

    /// Sets `key` to `value` in the table on top of the stack.
    pub fn set_flag(&mut self, key: &str, value: bool) {
        self.push_bool(value);
        self.set_field(-2, key);
    }

    /// True when the value at `index` is the boolean `true`.
    pub fn is_true(&self, index: c_int) -> bool {
        self.kind(index) == lua::TBOOLEAN && self.to_bool(index)
    }
}
