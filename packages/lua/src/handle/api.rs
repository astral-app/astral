use core::ffi::c_int;

use super::Lua;
use crate::api as lua;

impl Lua {
    /// Marks the table at the absolute `index` as a JSON array, so an empty table encodes as `[]`.
    pub fn mark_json_array(&mut self, index: c_int) {
        unsafe {
            crate::json::push_array_metatable(self.as_ptr());
            lua::lua_setmetatable(self.as_ptr(), index);
        }
    }
}
