use core::ffi::c_int;

use super::Lua;
use crate::host::api as host_api;

impl Lua {
    /// The string field `field` of the table at `index`, or `None` when it is absent or not text.
    pub fn table_text(&mut self, index: c_int, field: &str) -> Option<String> {
        host_api::field_text(self, index, field)
    }

    /// The message id argument at `index`, as a snowflake.
    pub fn message_argument(&self, index: c_int) -> Result<u64, String> {
        host_api::message_id(self, index)
    }
}
