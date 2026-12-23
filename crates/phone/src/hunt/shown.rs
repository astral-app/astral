use std::collections::BTreeSet;
use std::ffi::CString;

use astral_core::lua::host::{self, nodes};
use astral_core::wire::abi::{AstralNodePatch, AstralPatchTarget};

use super::Deed;

const SOMETHING: &str = "1300000000077777777";
const TEXT: &str = "text";
const VIEW: &str = "view";

/// The elements a plugin changes when Discord shows them, whether or not a captured screen has them.
pub fn elements(plugin: &str) -> Vec<Deed> {
    let _held = host::lock();
    let Some(found) = host::find(plugin) else {
        return Vec::new();
    };
    let watched: BTreeSet<(String, String)> = unsafe { &(*found).node_patches }
        .iter()
        .flat_map(|patch| {
            let element = match patch.kind.as_str() {
                "" if patch.prefix.starts_with("message.") => TEXT,
                "" => VIEW,
                kind if host::is_node_path(kind) => VIEW,
                kind => kind,
            };

            [String::new(), SOMETHING.to_owned()]
                .map(|rest| (format!("{}{rest}", patch.prefix), element.to_owned()))
        })
        .collect();

    watched
        .into_iter()
        .map(|(id, element)| Deed::Shown { id, element })
        .collect()
}

pub fn show(id: &str, element: &str) {
    let (Ok(identifier), Ok(kind)) = (CString::new(id), CString::new(element)) else {
        return;
    };
    let target = AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: kind.as_ptr(),
        key: 0,
        message_id: 0,
        author_id: 0,
        channel_id: 0,
        parent: core::ptr::null(),
        node: 0,
        checked: 0,
        label: core::ptr::null(),
    };
    let mut patch = AstralNodePatch::default();

    unsafe { nodes::astral_lua_patch_node(&raw const target, &raw mut patch) };
}
