use core::ffi::c_int;
use std::collections::HashSet;

use astral_lint::syntax::concrete::{Node, parse};

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;

const MARK: &str = "__astral_origin";
const MARK_GLOBAL: &str = "__astral_origin";
const FOLLOW: &str = "keep_origin";
const PLACES: &str = "astral.origins";
const WEAK_KEYS: &str = "k";

pub(crate) struct Insertion {
    pub at: usize,
    pub text: String,
}

pub(crate) fn splice(source: &str, mut insertions: Vec<Insertion>) -> String {
    insertions.sort_by_key(|insertion| insertion.at);
    let mut spliced = String::with_capacity(source.len() + insertions.len() * MARK.len());
    let mut from = 0;

    for insertion in insertions {
        spliced.push_str(&source[from..insertion.at]);
        spliced.push_str(&insertion.text);
        from = insertion.at;
    }

    spliced.push_str(&source[from..]);

    spliced
}

fn record_names<'s>(node: Node, source: &'s str, names: &mut HashSet<&'s str>) {
    if node.kind() == "record_declaration"
        && let Some(name) = node.child_by_field_name("name")
    {
        names.insert(&source[name.start_byte()..name.end_byte()]);
    }

    for child in node.children() {
        record_names(child, source, names);
    }
}

/// Whether the table is what a record is built from, which has to stay a plain constructor.
fn builds_a_record(table: Node, source: &str, records: &HashSet<&str>) -> bool {
    table
        .parent()
        .filter(|arguments| arguments.kind() == "arguments")
        .filter(|arguments| arguments.start_byte() == table.start_byte())
        .and_then(|arguments| arguments.parent()?.child_by_field_name("name"))
        .is_some_and(|name| records.contains(&source[name.start_byte()..name.end_byte()]))
}

fn collect(node: Node, source: &str, records: &HashSet<&str>, insertions: &mut Vec<Insertion>) {
    if node.is_constant() {
        return;
    }

    if node.kind() == "table_constructor" && !builds_a_record(node, source, records) {
        let bare_argument = node.parent().is_some_and(|parent| {
            parent.kind() == "arguments" && parent.start_byte() == node.start_byte()
        });

        let (open, close) = if bare_argument {
            ("(", "))")
        } else {
            ("", ")")
        };

        let start = node.start_byte();
        insertions.push(Insertion {
            at: start,
            text: format!("{open}{MARK}({start},"),
        });
        insertions.push(Insertion {
            at: node.end_byte(),
            text: close.to_owned(),
        });
    }

    for child in node.children() {
        collect(child, source, records, insertions);
    }
}

pub(crate) fn insertions(source: &str) -> Vec<Insertion> {
    let tree = parse(source);
    let root = tree.root_node();
    let mut insertions = Vec::new();

    if !root.has_error() {
        let mut records = HashSet::new();
        record_names(root, source, &mut records);
        collect(root, source, &records, &mut insertions);
    }

    insertions
}

/// `source` with every table constructor telling [`offset_of`] where it was written. Lines stay the same.
pub fn mark(source: &str) -> String {
    splice(source, insertions(source))
}

fn remember(lua: &mut Lua) -> Outcome {
    lua.set_top(2);
    lua.get_field(lua::REGISTRYINDEX, PLACES);
    lua.push_value(2);
    lua.push_value(1);
    lua.raw_set(3);
    lua.set_top(2);

    Ok(1)
}

/// What every mark answers with: the value it was put around.
pub(crate) fn last_argument(_lua: &mut Lua) -> Outcome {
    Ok(1)
}

fn follow(lua: &mut Lua) -> Outcome {
    lua.set_top(2);

    if lua.is_table(1) && lua.is_table(2) {
        lua.get_field(lua::REGISTRYINDEX, PLACES);
        lua.push_value(1);
        lua.push_value(2);
        lua.raw_get(3);
        lua.raw_set(3);
    }

    Ok(0)
}

/// Lets marked source run in this state without remembering anything.
pub fn ignore(lua: &mut Lua) {
    lua.push_function(last_argument);
    lua.set_global(MARK_GLOBAL);
}

/// Lets marked source run in this state, and the prelude carry a table's origin over to its copy.
pub fn install(lua: &mut Lua) {
    lua.new_table();
    lua.new_table();
    lua.push_str(WEAK_KEYS);
    lua.set_field(-2, "__mode");
    lua.set_metatable(-2);
    lua.set_field(lua::REGISTRYINDEX, PLACES);
    lua.push_function(remember);
    lua.set_global(MARK_GLOBAL);
    lua.get_global("astral");

    if lua.is_table(-1) {
        lua.get_field(-1, "ui");

        if lua.is_table(-1) {
            lua.push_function(follow);
            lua.set_field(-2, FOLLOW);
        }

        lua.pop(1);
    }

    lua.pop(1);
}

/// Where the table at `index` was written, in bytes from the start of the unmarked source.
pub fn offset_of(lua: &mut Lua, index: c_int) -> Option<usize> {
    if !lua.is_table(index) {
        return None;
    }

    lua.push_value(index);

    if lua.get_field(lua::REGISTRYINDEX, PLACES) != lua::Type::Table {
        lua.pop(2);
        return None;
    }

    lua.insert(-2);
    lua.raw_get(-2);
    let offset = lua
        .is_integer(-1)
        .then(|| usize::try_from(lua.to_integer(-1)).ok())
        .flatten();
    lua.pop(2);

    offset
}
