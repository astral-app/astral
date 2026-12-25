use crate::host::{Plugin, hooks};
use crate::wire::abi::{AstralNodePatch, AstralPatchTarget};

use super::Lua;

impl Lua {
    /// Reads `table[field]` of the table on top as a `0xAARRGGBB` color.
    pub fn node_color(&mut self, field: &str) -> Option<u32> {
        hooks::read_color(self, field)
    }

    /// Reads `table[field]` of the table on top as a finite number within the bounds.
    pub fn node_number(&mut self, field: &str, minimum: f64, maximum: f64) -> Option<f64> {
        hooks::read_number(self, field, minimum, maximum)
    }

    /// Reads `table[field]` of the table on top as one edge inset or four.
    pub fn node_quad(&mut self, field: &str) -> Option<[f32; 4]> {
        hooks::read_quad(self, field)
    }

    /// Reads the patch table on top into `patch`.
    pub fn read_node_patch(&mut self, plugin: &Plugin, patch: &mut AstralNodePatch) {
        hooks::read_patch(plugin, self, patch)
    }

    /// Sets `field` on the table on top to a nonzero snowflake.
    pub fn set_snowflake_field(&mut self, field: &str, value: u64) {
        hooks::snowflake_field(self, field, value)
    }

    /// Sets `author_id` on the table on top for the patch target.
    pub fn set_target_author(&mut self, target: &AstralPatchTarget) {
        hooks::target_author(self, target)
    }

    /// Sets `channel_id` on the table on top for the patch target.
    pub fn set_target_channel(&mut self, target: &AstralPatchTarget) {
        hooks::target_channel(self, target)
    }
}
