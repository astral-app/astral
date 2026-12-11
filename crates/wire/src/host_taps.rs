use std::collections::BTreeSet;
use std::sync::PoisonError;
use std::sync::RwLock;

use serde_json::{Value, json};

use super::host_names;

pub type TapHandler = fn(Value);

static TAPPED: RwLock<BTreeSet<u16>> = RwLock::new(BTreeSet::new());
static HANDLER: RwLock<Option<TapHandler>> = RwLock::new(None);

pub fn set_handler(handler: TapHandler) {
    *HANDLER.write().unwrap_or_else(PoisonError::into_inner) = Some(handler);
}

pub fn set_modules(modules: impl IntoIterator<Item = u16>) {
    *TAPPED.write().unwrap_or_else(PoisonError::into_inner) = modules.into_iter().collect();
}

pub fn module_number(name: &str) -> Option<u16> {
    host_names::number(name)
}

fn method_name(module: &str, method: u16) -> String {
    let prefix = format!("{module}.");

    host_names::matching(&prefix)
        .into_iter()
        .find(|(name, number)| *number == method && name.starts_with(&prefix))
        .map_or_else(
            || method.to_string(),
            |(name, _)| name[prefix.len()..].to_owned(),
        )
}

fn module_name(module: u16) -> String {
    host_names::matching("")
        .into_iter()
        .find(|(name, number)| *number == module && !name.contains('.') && !name.starts_with('@'))
        .map_or_else(|| module.to_string(), |(name, _)| name)
}

pub fn observe(frame: &[u8]) {
    if frame.len() < 4 {
        return;
    }

    let module = u16::from_le_bytes([frame[2], frame[3]]);

    if !TAPPED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&module)
    {
        return;
    }

    let Some(handler) = *HANDLER.read().unwrap_or_else(PoisonError::into_inner) else {
        return;
    };
    let Some((module, method, arguments)) = super::host_log::tapped_call(frame) else {
        return;
    };
    let module = module_name(module);
    let method = method_name(&module, method);

    handler(json!({ "module": module, "method": method, "arguments": arguments }));
}
