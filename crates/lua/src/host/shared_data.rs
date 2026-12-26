use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api as lua;
use crate::frozen::{self, Frozen};
use crate::handle::Lua;
use crate::host::api::Outcome;

const MAX_NAME_BYTES: usize = 64;
const MAX_SHARED_PER_PLUGIN: usize = 16;
const MAX_SHARED_BYTES: usize = 16 << 20;

type Shared = BTreeMap<(String, String), Arc<Frozen>>;

static SHARED: Mutex<Shared> = Mutex::new(BTreeMap::new());

fn shared() -> MutexGuard<'static, Shared> {
    SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn owner(lua: &Lua) -> Result<String, String> {
    lua.plugin()
        .map(|plugin| plugin.identifier().to_owned())
        .ok_or_else(|| "astral.data: called outside a plugin".to_owned())
}

fn check_name(lua: &Lua, function: &str) -> Result<String, String> {
    let name = lua.check_text(1)?;

    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return Err(format!("{function}: names are 1 to {MAX_NAME_BYTES} bytes"));
    }

    Ok(name)
}

fn tables_held(shared: &Shared, plugin: &str, replacing: &str) -> usize {
    shared
        .iter()
        .filter(|((owner, name), _)| owner == plugin && name != replacing)
        .count()
}

pub fn share(lua: &mut Lua) -> Outcome {
    let name = check_name(lua, "astral.data.share")?;
    lua.check_type(2, lua::Type::Table)?;
    let plugin = owner(lua)?;
    let value = lua
        .to_json(2, 0)
        .ok_or("astral.data.share: the table must be JSON-compatible")?;
    let mut budget = MAX_SHARED_BYTES;
    let root = Arc::new(Frozen::from_json(&value, &mut budget).map_err(|_| {
        format!(
            "astral.data.share: '{name}' is over {} MB",
            MAX_SHARED_BYTES >> 20
        )
    })?);

    {
        let mut shared = shared();

        if tables_held(&shared, &plugin, &name) >= MAX_SHARED_PER_PLUGIN {
            return Err(format!(
                "astral.data.share: at most {MAX_SHARED_PER_PLUGIN} shared tables per plugin"
            ));
        }

        shared.insert((plugin, name), Arc::clone(&root));
    }

    frozen::push_root(lua, &root);

    Ok(1)
}

/// A shared table as plain data, for an engine elsewhere.
#[derive(Debug, Serialize, Deserialize)]
pub struct SharedTable {
    pub owner: String,
    pub name: String,
    pub value: Value,
}

pub fn tables() -> Vec<SharedTable> {
    shared()
        .iter()
        .map(|((owner, name), root)| SharedTable {
            owner: owner.clone(),
            name: name.clone(),
            value: root.to_json(),
        })
        .collect()
}

pub fn replace(tables: &[SharedTable]) {
    let frozen = tables
        .iter()
        .filter_map(|table| {
            let mut budget = MAX_SHARED_BYTES;
            let root = Frozen::from_json(&table.value, &mut budget).ok()?;

            Some(((table.owner.clone(), table.name.clone()), Arc::new(root)))
        })
        .collect();

    *shared() = frozen;
}

pub fn lookup(owner: &str, name: &str) -> Option<Arc<Frozen>> {
    shared().get(&(owner.to_owned(), name.to_owned())).cloned()
}

fn push_found(lua: &mut Lua, found: Option<Arc<Frozen>>) -> Outcome {
    match found {
        Some(root) => frozen::push_root(lua, &root),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn get(lua: &mut Lua) -> Outcome {
    let name = check_name(lua, "astral.data.get")?;

    let plugin = match lua.is_none_or_nil(2) {
        true => owner(lua)?,
        false => lua.check_text(2)?,
    };

    push_found(lua, lookup(&plugin, &name))
}

pub fn worker_get(lua: &mut Lua) -> Outcome {
    let name = check_name(lua, "astral.data.get")?;

    let plugin = match lua.is_none_or_nil(2) {
        true => lua.check_text(lua::upvalue_index(1))?,
        false => lua.check_text(2)?,
    };

    push_found(lua, lookup(&plugin, &name))
}

pub fn copy(lua: &mut Lua) -> Outcome {
    let value =
        frozen::to_json_at(lua, 1).ok_or("astral.data.copy: expected an astral.data view")?;
    lua.push_json(&value, 0);

    Ok(1)
}

pub fn forget(plugin: &str) {
    shared().retain(|(owner, _), _| owner != plugin);
}
