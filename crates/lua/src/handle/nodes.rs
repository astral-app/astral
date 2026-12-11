use crate::host::hooks;
use crate::wire::abi::{AstralNodePatch, AstralPatchTarget};

use super::Lua;

impl Lua {
    /// Reads `table[field]` of the table on top as a `0xAARRGGBB` color.
    pub fn node_color(&mut self, field: &str) -> Option<u32> {
        unsafe { hooks::patch_color(self.as_ptr(), field) }
    }

    /// Reads `table[field]` of the table on top as a finite number within the bounds.
    pub fn node_number(&mut self, field: &str, minimum: f64, maximum: f64) -> Option<f64> {
        unsafe { hooks::patch_number(self.as_ptr(), field, minimum, maximum) }
    }

    /// Reads `table[field]` of the table on top as one edge inset or four.
    pub fn node_quad(&mut self, field: &str) -> Option<[f32; 4]> {
        unsafe { hooks::patch_quad(self.as_ptr(), field) }
    }

    /// Reads the patch table on top into `patch`.
    pub fn read_node_patch(&mut self, patch: &mut AstralNodePatch) {
        unsafe { hooks::read_node_patch(self.as_ptr(), patch) }
    }

    /// Sets `field` on the table on top to a nonzero snowflake.
    pub fn set_snowflake_field(&mut self, field: &str, value: u64) {
        unsafe { hooks::push_snowflake_field(self.as_ptr(), field, value) }
    }

    /// Sets `author_id` on the table on top for the patch target.
    pub fn set_target_author(&mut self, target: &AstralPatchTarget) {
        unsafe { hooks::push_target_author(self.as_ptr(), target) }
    }

    /// Sets `channel_id` on the table on top for the patch target.
    pub fn set_target_channel(&mut self, target: &AstralPatchTarget) {
        unsafe { hooks::push_target_channel(self.as_ptr(), target) }
    }
}
