use core::ffi::{CStr, c_int};

use astral_lint::syntax::concrete::{Node, parse};

use crate::api::{self as lua, LuaState};
use crate::handle::Lua;

const MARK: &str = "__astral_origin";
const MARK_GLOBAL: &CStr = c"__astral_origin";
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

fn collect(node: Node, insertions: &mut Vec<Insertion>) {
    if node.kind() == "table_constructor" {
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
        collect(child, insertions);
    }
}

pub(crate) fn insertions(source: &str) -> Vec<Insertion> {
    let tree = parse(source);
    let root = tree.root_node();
    let mut insertions = Vec::new();

    if !root.has_error() {
        collect(root, &mut insertions);
    }

    insertions
}

/// `source` with every table constructor telling [`offset_of`] where it was written. Lines stay the same.
pub fn mark(source: &str) -> String {
    splice(source, insertions(source))
}

unsafe extern "C" fn remember(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    lua.set_top(2);
    lua.get_field(lua::REGISTRYINDEX, PLACES);
    lua.push_value(2);
    lua.push_value(1);
    lua.raw_set(3);
    lua.set_top(2);

    1
}

unsafe extern "C" fn follow(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    lua.set_top(2);

    if lua.is_table(1) && lua.is_table(2) {
        lua.get_field(lua::REGISTRYINDEX, PLACES);
        lua.push_value(1);
        lua.push_value(2);
        lua.raw_get(3);
        lua.raw_set(3);
    }

    0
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
    lua.get_global(c"astral");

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

    if lua.get_field(lua::REGISTRYINDEX, PLACES) != lua::TTABLE {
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
