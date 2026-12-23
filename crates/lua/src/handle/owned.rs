use core::ops::{Deref, DerefMut};

use super::Lua;
use crate::api::State;

pub struct OwnedLua(Lua);

impl OwnedLua {
    pub fn new() -> Self {
        Self(Lua {
            state: State::create(),
        })
    }
}

impl Default for OwnedLua {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for OwnedLua {
    type Target = Lua;

    fn deref(&self) -> &Lua {
        &self.0
    }
}

impl DerefMut for OwnedLua {
    fn deref_mut(&mut self) -> &mut Lua {
        &mut self.0
    }
}

impl Drop for OwnedLua {
    fn drop(&mut self) {
        unsafe { State::destroy(self.0.state) };
    }
}
