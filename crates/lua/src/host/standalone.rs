use core::ffi::c_int;
use std::ptr;

use super::install::{Identity, install_api, install_require};
use crate::sandbox::Sandbox;

const IDENTIFIER: &str = "standalone";
const LOCALE: &str = "en-US";

/// A sandbox with the `astral` table but no plugin behind it. Only functions that need nothing
/// from Discord, the phone or the plugin may be called in it.
pub fn sandbox(
    memory: usize,
    budget_slices: c_int,
    slice_instructions: c_int,
) -> Result<Sandbox, String> {
    let mut sandbox = Sandbox::new(memory, budget_slices, slice_instructions);

    let identity = Identity {
        identifier: IDENTIFIER.to_owned(),
        locale: LOCALE.to_owned(),
        languages: vec![LOCALE.to_owned()],
    };

    install_api(sandbox.lua(), ptr::null_mut(), &identity);
    install_require(sandbox.lua(), ptr::null_mut());

    match sandbox.load_prelude().or_else(|| sandbox.call(0, 0)) {
        Some(error) => Err(String::from_utf8_lossy(&error).into_owned()),
        None => Ok(sandbox),
    }
}
