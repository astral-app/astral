use core::ffi::c_int;

use super::Lua;
use crate::api::Type;

impl Lua {
    /// Marks the table at the absolute `index` as a JSON array, so an empty table encodes as `[]`.
    pub fn mark_json_array(&mut self, index: c_int) {
        crate::json::push_array_metatable(self);
        self.set_metatable(index);
    }

    /// Pushes the value that encodes as `null`, which stands for an address that points nowhere.
    pub fn push_json_null(&mut self) {
        self.push_address(core::ptr::null::<()>());
    }

    pub fn is_json_null(&self, index: c_int) -> bool {
        self.kind(index) == Type::LightUserdata && self.address_at(index).is_null()
    }
}
