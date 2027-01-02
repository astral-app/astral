use core::sync::atomic::Ordering;

use serde_json::Value;

use crate::api::NOREF;
use crate::handle::Lua;
use crate::host::api::Outcome;
use crate::host::{self as host, Plugin};
use crate::plugins::capability::Capability;
use crate::wire::regions::Registered;

const MOST_REGIONS: usize = 8;
const MOST_INSERTS: usize = 16;
const PRESS_KEY: &str = "region";
const ANCHOR_LENGTH: core::ops::RangeInclusive<usize> = 3..=95;

fn me(lua: &Lua) -> &'static mut Plugin {
    unsafe { &mut *host::plugin_of(lua) }
}

pub fn press_prefix(identifier: u64) -> String {
    format!("astral.region.{identifier}:")
}

fn tree_at(lua: &mut Lua, index: core::ffi::c_int, function: &str) -> Result<Value, String> {
    lua.to_json(index, 0)
        .filter(|tree| tree.is_object() || tree.is_array())
        .ok_or_else(|| format!("{function}: the tree must be a node table or a list of them"))
}

fn tapped(mut tree: Value, identifier: u64) -> Value {
    super::nodes::tap_actions(&mut tree, identifier, PRESS_KEY);
    tree
}

pub fn sync_regions() {
    let registered = host::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running())
        .flat_map(|plugin| plugin.regions.iter().cloned())
        .collect();
    crate::wire::regions::set_registered(registered);
    host::platform(crate::host::platform_call::Call::WakeTweens);
}

pub fn add(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiInsert)?;
    let anchor = lua.check_text(1)?;

    if !ANCHOR_LENGTH.contains(&anchor.len()) {
        return Err("astral.ui.region: anchor id must be 3 to 95 characters".into());
    }

    let tree = tree_at(lua, 2, "astral.ui.region")?;
    let at_start = lua.to_bool(3);

    let press = if lua.is_function(4) {
        lua.reference_at(4)
    } else {
        NOREF
    };

    let plugin = me(lua);

    if plugin.regions.len() >= MOST_REGIONS || plugin.node_inserts.len() >= MOST_INSERTS {
        return Err(
            "astral.ui.region: at most 8 regions per plugin, sharing the 16 inserts".into(),
        );
    }

    let identifier = host::NEXT_INSERT.fetch_add(1, Ordering::Relaxed);
    plugin.node_inserts.push(host::NodeInsert {
        identifier,
        prefix: press_prefix(identifier),
        kind: String::new(),
        build: NOREF,
        press,
        arrange: String::new(),
    });
    plugin.regions.push(Registered {
        identifier,
        anchor,
        at_start,
        tree: tapped(tree, identifier),
        version: 1,
    });
    host::sync_insert_prefixes();
    sync_regions();
    lua.push_integer(identifier as i64);

    Ok(1)
}

pub fn update(lua: &mut Lua) -> Outcome {
    let identifier = lua.check_integer(1)? as u64;
    let tree = tree_at(lua, 2, "astral.ui.region update")?;

    let Some(region) = me(lua)
        .regions
        .iter_mut()
        .find(|region| region.identifier == identifier)
    else {
        return Err(format!("astral.ui.region update: no region {identifier}"));
    };

    region.tree = tapped(tree, identifier);
    region.version += 1;
    sync_regions();

    Ok(0)
}

pub fn remove(lua: &mut Lua) -> Outcome {
    let identifier = lua.check_integer(1)? as u64;
    let plugin = me(lua);
    let prefix = press_prefix(identifier);
    plugin
        .regions
        .retain(|region| region.identifier != identifier);
    plugin.node_inserts.retain(|entry| entry.prefix != prefix);
    host::sync_insert_prefixes();
    sync_regions();

    Ok(0)
}

/// The node with a key in the newest copy of a region, as a number for `astral.ui.animate`.
pub fn node(lua: &mut Lua) -> Outcome {
    let identifier = lua.check_integer(1)? as u64;
    let key = lua.check_text(2)?;
    let is_mine = me(lua)
        .regions
        .iter()
        .any(|region| region.identifier == identifier);

    match is_mine
        .then(|| crate::wire::regions::keyed(identifier, &key))
        .flatten()
    {
        Some(node) => lua.push_integer(node.into()),
        None => lua.push_nil(),
    }

    Ok(1)
}
