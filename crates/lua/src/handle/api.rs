use core::ffi::c_int;

use super::Lua;

impl Lua {
    /// Marks the table at the absolute `index` as a JSON array, so an empty table encodes as `[]`.
    pub fn mark_json_array(&mut self, index: c_int) {
        crate::json::push_array_metatable(self);
        self.set_metatable(index);
    }
}
