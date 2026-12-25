use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value};

use crate::handle::Lua;
use crate::wire::abi::{AstralNodePatch, PATCH_PROPS};
use crate::wire::insert::NativeProps;
use crate::wire::{properties, property_kinds};

use super::Plugin;

const MOST_NOTED: usize = 256;

static NOTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn note(plugin: &Plugin, problem: &str) {
    let line = format!("{}: astral.ui.patch: {problem}", plugin.identifier());
    let mut noted = NOTED.lock().unwrap_or_else(PoisonError::into_inner);

    if noted.len() < MOST_NOTED && noted.insert(line.clone()) {
        crate::support::log::log(crate::support::log::INFO, "plugin", &line);
        super::developer_log(&line);
    }
}

fn problem(name: &str, value: &Value) -> Option<String> {
    let Some(property) = properties::property_named(name) else {
        return Some(format!("Discord has no property named {name}"));
    };

    let known = properties::current();

    if property == known.accessibility_id || property == known.on {
        return Some(format!("{name} can't be changed"));
    }

    (property_kinds::is_known(property) && property_kinds::fitting(property, value, None).is_none())
        .then(|| format!("Discord gives {name} another kind of value"))
}

/// Adds the properties in the table on top of the stack to `patch`.
pub fn read(plugin: &Plugin, lua: &mut Lua, patch: &mut AstralNodePatch) {
    let Some(props) = super::nodes::read_props(plugin, lua, "astral.ui.patch") else {
        return;
    };

    let props = match NativeProps::new(props) {
        Ok(props) => props,
        Err(problem) => return note(plugin, &problem),
    };

    for name in props.dropped() {
        note(plugin, &format!("{name} is nested too deeply"));
    }

    let mut fields = props.into_fields();

    if properties::has_names() {
        for problem in fields
            .iter()
            .filter_map(|(name, value)| problem(name, value))
        {
            note(plugin, &problem);
        }

        fields.retain(|name, _| properties::property_named(name).is_some());
    }

    if !fields.is_empty() {
        add(patch, &fields);
        patch.fields |= PATCH_PROPS;
    }
}

/// Sets `props` over what earlier patches gave the same node.
pub fn add(patch: &mut AstralNodePatch, props: &Map<String, Value>) {
    let fields = Arc::make_mut(patch.props.get_or_insert_default());

    for (name, value) in props {
        fields.insert(name.clone(), value.clone());
    }
}
