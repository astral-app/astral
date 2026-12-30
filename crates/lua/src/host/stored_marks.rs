use astral_pluto_vm::marks::{self, Marks};

use super::api;
use crate::handle::Lua;
use crate::plugins::database::Touched;
use crate::plugins::package::STORED_MARKS_API;
use crate::plugins::storage::Place;

/// Stands for every table once a marked one was renamed or changed.
const EVERY_TABLE: &str = "*";

const SCHEMA_PREFIX: &str = "sqlite_";
const SETTING: &str = ".setting.";

fn identifier(lua: &Lua) -> String {
    api::identifier(lua)
}

/// Whether text the plugin reads back has its marks again.
pub fn returns_marks(lua: &Lua) -> bool {
    unsafe { super::plugin_of(lua).as_ref() }
        .is_some_and(|plugin| plugin.package.min_api_version >= STORED_MARKS_API)
}

/// Remembers next to a saved value what it was made from.
pub fn keep(lua: &Lua, place: Place, name: &str, marks: Marks) {
    api::storage().set_marks(&identifier(lua), place, name, marks);
}

/// Marks what the running call makes like the value it reads.
pub fn give_back(lua: &Lua, place: Place, name: &str) {
    if returns_marks(lua) {
        marks::add(api::storage().marks(&identifier(lua), place, name));
    }
}

/// The marks of a storage key, for text that lists the keys.
pub fn of_key(lua: &Lua, stored: &str) -> Marks {
    if !returns_marks(lua) {
        return Marks::NONE;
    }

    api::storage().marks(&identifier(lua), Place::StorageKey, stored)
}

/// Forgets the marks of a setting that got its value from somewhere else, such as its owner.
pub fn forget_setting(key: &str) {
    if let Some(storage) = api::opened_storage()
        && let Some((plugin, name)) = key.split_once(SETTING)
    {
        storage.set_marks(plugin, Place::Setting, name, Marks::NONE);
    }
}

/// Marks the tables a statement wrote to like its values and the tables it read, and what the
/// running call makes like those it read.
pub fn follow_tables(lua: &Lua, given: Marks, touched: &Touched) {
    let storage = api::storage();
    let plugin = identifier(lua);
    let of_table = |table: &str| storage.marks(&plugin, Place::Table, table);
    let mut read = of_table(EVERY_TABLE);

    for table in &touched.read {
        read = read
            | if table.starts_with(SCHEMA_PREFIX) {
                storage.all_marks(&plugin, Place::Table)
            } else {
                of_table(table)
            };
    }

    for table in &touched.altered {
        let marks = of_table(EVERY_TABLE) | of_table(table) | given;
        storage.set_marks(&plugin, Place::Table, EVERY_TABLE, marks);
    }

    for table in &touched.written {
        if !table.starts_with(SCHEMA_PREFIX) {
            storage.set_marks(&plugin, Place::Table, table, of_table(table) | given | read);
        }
    }

    if returns_marks(lua) {
        marks::add(read);
    }
}
