use std::sync::Arc;

use super::api::{self as lua, LuaState};

#[derive(Clone)]
pub struct SharedText(Arc<str>);

impl SharedText {
    pub fn new(text: &str) -> Self {
        Self(Arc::from(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// # Safety
    ///
    /// `state` must be a live Lua state with room for one more value.
    pub unsafe fn push(&self, state: *mut LuaState) {
        unsafe { lua::push_str(state, &self.0) }
    }
}
