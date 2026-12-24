use std::sync::Arc;

use crate::handle::Lua;

#[derive(Clone)]
pub struct SharedText(Arc<str>);

impl SharedText {
    pub fn new(text: &str) -> Self {
        Self(Arc::from(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn push(&self, lua: &mut Lua) {
        lua.push_str(&self.0);
    }
}
