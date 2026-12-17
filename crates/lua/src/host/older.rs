use std::sync::{PoisonError, RwLock};

use crate::handle::Lua;
use crate::plugins::package::ApiVersion;

const ROOT: &str = "astral";

struct Older {
    version: ApiVersion,
    missing: Vec<String>,
}

static OLDER: RwLock<Option<Older>> = RwLock::new(None);

pub fn pretend(version: ApiVersion, missing: Vec<String>) {
    *OLDER.write().unwrap_or_else(PoisonError::into_inner) = Some(Older { version, missing });
}

pub fn api_version() -> ApiVersion {
    OLDER
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map_or(crate::API_VERSION, |older| older.version)
}

fn remove(lua: &mut Lua, path: &str) {
    let top = lua.top();
    let mut parts = path.split('.').peekable();

    if parts.next() != Some(ROOT) {
        return;
    }

    lua.get_global(c"astral");

    while let Some(part) = parts.next() {
        if !lua.is_table(-1) {
            break;
        }

        if parts.peek().is_none() {
            lua.push_str(part);
            lua.push_nil();
            lua.raw_set(-3);
            break;
        }

        lua.get_field(-1, part);
    }

    lua.set_top(top);
}

pub(crate) fn take_out(lua: &mut Lua) {
    let older = OLDER.read().unwrap_or_else(PoisonError::into_inner);

    for path in older.iter().flat_map(|older| &older.missing) {
        remove(lua, path);
    }
}
