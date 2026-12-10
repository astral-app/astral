use core::ffi::c_void;
use std::sync::Arc;

use super::api::{self as lua, LuaState};

const SHORT_STRING_LIMIT: usize = 40;

#[derive(Clone)]
pub struct SharedText(Arc<Vec<u8>>);

impl SharedText {
    pub fn new(text: &str) -> Self {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
        Self(Arc::new(bytes))
    }

    fn text(&self) -> &[u8] {
        &self.0[..self.0.len() - 1]
    }

    pub fn holders(&self) -> usize {
        Arc::strong_count(&self.0)
    }

    pub unsafe fn push(&self, state: *mut LuaState) {
        let text = self.text();

        if text.len() <= SHORT_STRING_LIMIT {
            unsafe { lua::push_bytes(state, text) };
            return;
        }

        let owner = Arc::into_raw(Arc::clone(&self.0))
            .cast_mut()
            .cast::<c_void>();

        unsafe {
            lua::lua_pushexternalstring(
                state,
                self.0.as_ptr().cast(),
                text.len(),
                Some(release),
                owner,
            )
        };
    }
}

unsafe extern "C" fn release(
    owner: *mut c_void,
    _contents: *mut c_void,
    _size: usize,
    _new_size: usize,
) -> *mut c_void {
    drop(unsafe { Arc::from_raw(owner.cast_const().cast::<Vec<u8>>()) });
    core::ptr::null_mut()
}
