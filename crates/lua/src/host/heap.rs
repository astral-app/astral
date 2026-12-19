use std::collections::{BTreeMap, HashSet};
use std::ffi::{c_int, c_void};

use serde_json::{Value, json};

use crate::api::{self as lua, LuaState};

const MOST_OBJECTS: usize = 200_000;
const DEEPEST_PATH: usize = 8;
const LARGEST_TABLES: usize = 20;
const TABLE_BYTES: u64 = 56;
const SLOT_BYTES: u64 = 32;
const STRING_BYTES: u64 = 24;
const FUNCTION_BYTES: u64 = 40;
const USERDATA_BYTES: u64 = 40;
const STACK_SLOTS: c_int = 8;
const GCCOUNT: c_int = 3;
const GCCOUNTB: c_int = 4;
const BYTES_PER_KIB: u64 = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSize {
    pub path: String,
    pub entries: u64,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Default)]
struct Walk {
    seen: HashSet<*const c_void>,
    kinds: BTreeMap<&'static str, (u64, u64)>,
    tables: Vec<TableSize>,
    truncated: bool,
}

impl Walk {
    fn count(&mut self, kind: &'static str, bytes: u64) {
        let entry = self.kinds.entry(kind).or_default();
        entry.0 += 1;
        entry.1 += bytes;
    }

    fn first_visit(&mut self, pointer: *const c_void) -> bool {
        if self.seen.len() >= MOST_OBJECTS {
            self.truncated = true;
            return false;
        }

        self.seen.insert(pointer)
    }
}

pub fn grouped_path(path: &str) -> String {
    let mut grouped = String::with_capacity(path.len());
    let mut rest = path;

    while let Some(open) = rest.find('[') {
        grouped.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();

        if digits > 0 && rest[digits..].starts_with(']') {
            grouped.push('*');
            rest = &rest[digits..];
        }
    }

    grouped.push_str(rest);
    grouped
}

pub fn largest(tables: Vec<TableSize>, limit: usize) -> Vec<TableSize> {
    let mut groups: BTreeMap<String, TableSize> = BTreeMap::new();

    for table in tables {
        let path = grouped_path(&table.path);
        let group = groups.entry(path.clone()).or_insert(TableSize {
            path,
            entries: 0,
            bytes: 0,
            count: 0,
        });
        group.entries += table.entries;
        group.bytes += table.bytes;
        group.count += table.count;
    }

    let mut tables: Vec<TableSize> = groups.into_values().collect();
    tables.sort_by(|left, right| {
        right
            .bytes
            .cmp(&left.bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    tables.truncate(limit);
    tables
}

pub fn child_path(parent: &str, key: &str) -> String {
    if key.starts_with('[') && key.ends_with(']') {
        return format!("{parent}{key}");
    }

    let plain = key
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');

    match (parent.is_empty(), plain) {
        (true, true) => key.to_owned(),
        (true, false) => format!("[{key:?}]"),
        (false, true) => format!("{parent}.{key}"),
        (false, false) => format!("{parent}[{key:?}]"),
    }
}

unsafe fn string_at(state: *mut LuaState, index: c_int) -> (String, u64) {
    let mut length = 0;
    let pointer = unsafe { lua::lua_tolstring(state, index, &mut length) };
    let bytes = if pointer.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(pointer.cast::<u8>(), length) }
    };

    (String::from_utf8_lossy(bytes).into_owned(), length as u64)
}

unsafe fn key_name(state: *mut LuaState, index: c_int) -> Option<String> {
    match unsafe { lua::lua_type(state, index) } {
        lua::TSTRING => Some(unsafe { string_at(state, index) }.0),
        lua::TNUMBER => {
            let mut is_integer = 0;
            let integer = unsafe { lua::lua_tointegerx(state, index, &mut is_integer) };

            Some(if is_integer != 0 {
                format!("[{integer}]")
            } else {
                format!("[{}]", unsafe {
                    lua::lua_tonumberx(state, index, std::ptr::null_mut())
                })
            })
        }
        _ => None,
    }
}

struct Queue {
    index: c_int,
    paths: Vec<(String, usize)>,
}

unsafe fn visit(
    walk: &mut Walk,
    queue: &mut Queue,
    state: *mut LuaState,
    index: c_int,
    path: &str,
    depth: usize,
) -> u64 {
    match unsafe { lua::lua_type(state, index) } {
        lua::TSTRING => {
            let (_, length) = unsafe { string_at(state, index) };
            walk.count("string", STRING_BYTES + length);
            STRING_BYTES + length
        }
        lua::TFUNCTION => {
            if walk.first_visit(unsafe { lua::lua_topointer(state, index) }) {
                walk.count("function", FUNCTION_BYTES);
            }
            FUNCTION_BYTES
        }
        lua::TUSERDATA => {
            let bytes = USERDATA_BYTES + unsafe { lua::lua_rawlen(state, index) };
            if walk.first_visit(unsafe { lua::lua_topointer(state, index) }) {
                walk.count("userdata", bytes);
            }
            bytes
        }
        lua::TTABLE => {
            if walk.first_visit(unsafe { lua::lua_topointer(state, index) }) {
                unsafe {
                    lua::lua_pushvalue(state, index);
                    lua::lua_rawseti(state, queue.index, queue.paths.len() as lua::Integer + 1);
                }
                queue.paths.push((path.to_owned(), depth));
            }
            0
        }
        _ => 0,
    }
}

unsafe fn table(
    walk: &mut Walk,
    queue: &mut Queue,
    state: *mut LuaState,
    index: c_int,
    path: &str,
    depth: usize,
) {
    let index = unsafe { lua::lua_absindex(state, index) };
    let mut entries = 0;
    let mut bytes = TABLE_BYTES;
    unsafe { lua::lua_pushnil(state) };

    while unsafe { lua::lua_next(state, index) } != 0 {
        entries += 1;
        bytes += SLOT_BYTES;

        if unsafe { lua::lua_type(state, -2) } == lua::TSTRING {
            bytes += unsafe { visit(walk, queue, state, -2, path, depth) };
        }

        let child = match unsafe { key_name(state, -2) } {
            Some(name) if depth < DEEPEST_PATH => child_path(path, &name),
            _ => format!("{path}[…]"),
        };
        bytes += unsafe { visit(walk, queue, state, -1, &child, depth + 1) };
        unsafe { lua::lua_settop(state, -2) };
    }

    walk.count("table", TABLE_BYTES + entries * SLOT_BYTES);
    walk.tables.push(TableSize {
        path: if path.is_empty() {
            "_G".to_owned()
        } else {
            path.to_owned()
        },
        entries,
        bytes,
        count: 1,
    });
}

unsafe fn walk_from_globals(walk: &mut Walk, state: *mut LuaState) {
    unsafe {
        if lua::lua_checkstack(state, STACK_SLOTS) == 0 {
            walk.truncated = true;
            return;
        }

        lua::lua_createtable(state, 0, 0);
        let mut queue = Queue {
            index: lua::lua_gettop(state),
            paths: Vec::new(),
        };
        lua::lua_rawgeti(state, lua::REGISTRYINDEX, lua::RIDX_GLOBALS);
        walk.first_visit(lua::lua_topointer(state, -1));
        lua::lua_rawseti(state, queue.index, 1);
        queue.paths.push((String::new(), 0));
        let mut next = 0;

        while next < queue.paths.len() {
            let (path, depth) = queue.paths[next].clone();
            next += 1;
            lua::lua_rawgeti(state, queue.index, next as lua::Integer);
            table(walk, &mut queue, state, -1, &path, depth);
            lua::lua_settop(state, -2);
        }
    }
}

unsafe fn heap_bytes(state: *mut LuaState) -> u64 {
    let kibibytes = unsafe { lua::lua_gc(state, GCCOUNT) }.max(0) as u64;
    let rest = unsafe { lua::lua_gc(state, GCCOUNTB) }.max(0) as u64;

    kibibytes * BYTES_PER_KIB + rest
}

/// # Safety
///
/// `state` must be a live Lua state that no other thread uses during the walk.
pub unsafe fn snapshot_state(state: *mut LuaState) -> Value {
    let mut walk = Walk::default();

    unsafe {
        let top = lua::lua_gettop(state);
        walk_from_globals(&mut walk, state);
        lua::lua_settop(state, top);
    }

    let tables = largest(std::mem::take(&mut walk.tables), LARGEST_TABLES);

    json!({
        "heap_bytes": unsafe { heap_bytes(state) },
        "kinds": walk.kinds.iter().map(|(kind, (count, bytes))| json!({ "kind": kind, "count": count, "bytes": bytes })).collect::<Vec<_>>(),
        "tables": tables.iter().map(|table| json!({ "path": table.path, "entries": table.entries, "bytes": table.bytes, "count": table.count })).collect::<Vec<_>>(),
        "truncated": walk.truncated,
    })
}

pub fn snapshot(identifier: &str) -> Value {
    let _held = super::lock();

    let Some(plugin) = super::find(identifier) else {
        return json!({ "error": format!("no plugin {identifier}") });
    };

    let Some(lua) = (unsafe { (*plugin).lua() }) else {
        return json!({ "error": format!("{identifier} is not running") });
    };

    unsafe { snapshot_state(lua.as_ptr()) }
}
