#[cfg(not(feature = "rust-vm"))]
use core::ffi::c_void;
use std::sync::Arc;

use super::api::{self as lua, LuaState};
#[cfg(not(feature = "rust-vm"))]
use super::sandbox::{Sandbox, charge_external, refund_external};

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

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.0[..self.0.len() - 1]).unwrap_or_default()
    }

    pub fn holders(&self) -> usize {
        Arc::strong_count(&self.0)
    }

    pub unsafe fn push(&self, state: *mut LuaState) {
        unsafe { push_external(state, &self.0) }
    }
}

#[cfg(not(feature = "rust-vm"))]
struct External {
    bytes: Arc<Vec<u8>>,
    sandbox: *mut Sandbox,
}

#[cfg(feature = "rust-vm")]
unsafe fn push_external(state: *mut LuaState, terminated: &Arc<Vec<u8>>) {
    unsafe { lua::push_bytes(state, &terminated[..terminated.len() - 1]) };
}

#[cfg(not(feature = "rust-vm"))]
unsafe fn push_external(state: *mut LuaState, terminated: &Arc<Vec<u8>>) {
    let length = terminated.len() - 1;

    let charged = (length > SHORT_STRING_LIMIT)
        .then(|| unsafe { charge_external(state, length) })
        .flatten();

    let Some(sandbox) = charged else {
        unsafe { lua::push_bytes(state, &terminated[..length]) };
        return;
    };

    let contents = terminated.as_ptr();
    let owner = Box::into_raw(Box::new(External {
        bytes: Arc::clone(terminated),
        sandbox,
    }));

    unsafe {
        lua::lua_pushexternalstring(
            state,
            contents.cast(),
            length,
            Some(release),
            owner.cast::<c_void>(),
        )
    };
}

/// # Safety
///
/// `state` must be a live Lua state with room for one more value. Long strings keep `bytes`
/// without copying and count against the sandbox's memory limit until Lua frees them.
pub unsafe fn push_owned(state: *mut LuaState, mut bytes: Vec<u8>) {
    if bytes.len() <= SHORT_STRING_LIMIT {
        unsafe { lua::push_bytes(state, &bytes) };
        return;
    }

    bytes.push(0);
    unsafe { push_external(state, &Arc::new(bytes)) }
}

#[cfg(not(feature = "rust-vm"))]
unsafe extern "C" fn release(
    owner: *mut c_void,
    _contents: *mut c_void,
    _size: usize,
    _new_size: usize,
) -> *mut c_void {
    let external = unsafe { Box::from_raw(owner.cast::<External>()) };
    unsafe { refund_external(external.sandbox, external.bytes.len() - 1) };
    core::ptr::null_mut()
}
