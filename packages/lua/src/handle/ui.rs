use core::ffi::{CStr, c_int};

use super::Lua;
use crate::api as lua;
use crate::host::api as host_api;

impl Lua {
    /// The string field `field` of the table at `index`, or `None` when it is absent or not text.
    pub fn table_text(&mut self, index: c_int, field: &CStr) -> Option<String> {
        unsafe { host_api::table_text(self.as_ptr(), index, field) }
    }

    /// The message id argument at `index`, as a snowflake.
    pub fn message_argument(&self, index: c_int) -> Result<u64, String> {
        unsafe { host_api::message_argument(self.as_ptr(), index) }
    }

    /// Loads `code` as a chunk named `chunk` in `mode` (`b` or `t`) and pushes the function or
    /// the error message; returns the Lua status.
    pub fn load_buffer(&mut self, code: &[u8], chunk: &CStr, mode: &CStr) -> c_int {
        unsafe {
            lua::luaL_loadbufferx(
                self.as_ptr(),
                code.as_ptr().cast(),
                code.len(),
                chunk.as_ptr(),
                mode.as_ptr(),
            )
        }
    }

    /// Names the stripped binary chunk on top of the stack after `chunk`, for error lines.
    pub fn name_stripped(&mut self, chunk: &CStr) {
        unsafe { crate::stripped_lines::name_stripped(self.as_ptr(), chunk) }
    }
}
