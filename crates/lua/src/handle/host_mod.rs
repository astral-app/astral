use core::ffi::c_int;

use serde_json::Value;

use super::Lua;

impl Lua {
    pub(crate) fn to_loose_json(&mut self, index: c_int) -> Value {
        crate::json::to_loose_json(self, index)
    }

    /// Pushes `value` as Lua, catching an out of memory error; on failure nothing is pushed.
    pub fn push_json_protected(&mut self, value: &Value, depth: i32) -> bool {
        unsafe { crate::json::push_json_protected(self.as_ptr(), value, depth) }
    }

    pub fn push_optional(&mut self, value: Option<&str>) {
        match value {
            Some(value) => self.push_str(value),
            None => self.push_nil(),
        }
    }
}
