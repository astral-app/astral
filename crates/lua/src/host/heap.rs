use std::collections::{BTreeMap, HashSet};
use std::ffi::c_int;

use serde_json::{Value, json};

use crate::api as lua;
use crate::handle::Lua;

const MOST_OBJECTS: usize = 200_000;
const DEEPEST_PATH: usize = 8;
const LARGEST_TABLES: usize = 20;
const TABLE_BYTES: u64 = 56;
const SLOT_BYTES: u64 = 32;
const STRING_BYTES: u64 = 24;
const FUNCTION_BYTES: u64 = 40;
const USERDATA_BYTES: u64 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSize {
    pub path: String,
    pub entries: u64,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Default)]
struct Walk {
    seen: HashSet<usize>,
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

    fn first_visit(&mut self, identity: usize) -> bool {
        if self.seen.len() >= MOST_OBJECTS {
            self.truncated = true;
            return false;
        }

        self.seen.insert(identity)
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

fn key_name(lua: &Lua, index: c_int) -> Option<String> {
    match lua.kind(index) {
        lua::Type::String => lua.text(index),
        lua::Type::Number => Some(lua.integer(index).map_or_else(
            || format!("[{}]", lua.to_number(index)),
            |integer| format!("[{integer}]"),
        )),
        _ => None,
    }
}

struct Queue {
    index: c_int,
    paths: Vec<(String, usize)>,
}

fn visit(
    walk: &mut Walk,
    queue: &mut Queue,
    lua: &mut Lua,
    index: c_int,
    path: &str,
    depth: usize,
) -> u64 {
    match lua.kind(index) {
        lua::Type::String => {
            let bytes = STRING_BYTES + lua.raw_len(index);
            walk.count("string", bytes);
            bytes
        }
        lua::Type::Function => {
            if walk.first_visit(lua.identity(index)) {
                walk.count("function", FUNCTION_BYTES);
            }

            FUNCTION_BYTES
        }
        lua::Type::Userdata => {
            let bytes = USERDATA_BYTES + lua.raw_len(index);

            if walk.first_visit(lua.identity(index)) {
                walk.count("userdata", bytes);
            }

            bytes
        }
        lua::Type::Table => {
            if walk.first_visit(lua.identity(index)) {
                lua.push_value(index);
                lua.raw_set_index(queue.index, queue.paths.len() as lua::Integer + 1);
                queue.paths.push((path.to_owned(), depth));
            }

            0
        }
        _ => 0,
    }
}

fn table(
    walk: &mut Walk,
    queue: &mut Queue,
    lua: &mut Lua,
    index: c_int,
    path: &str,
    depth: usize,
) {
    let index = lua.absolute(index);
    let mut entries = 0;
    let mut bytes = TABLE_BYTES;
    lua.push_nil();

    while lua.next(index) {
        entries += 1;
        bytes += SLOT_BYTES;

        if lua.kind(-2) == lua::Type::String {
            bytes += visit(walk, queue, lua, -2, path, depth);
        }

        let child = match key_name(lua, -2) {
            Some(name) if depth < DEEPEST_PATH => child_path(path, &name),
            _ => format!("{path}[…]"),
        };

        bytes += visit(walk, queue, lua, -1, &child, depth + 1);
        lua.pop(1);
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

fn walk_from_globals(walk: &mut Walk, lua: &mut Lua) {
    lua.new_table();

    let mut queue = Queue {
        index: lua.top(),
        paths: Vec::new(),
    };

    lua.raw_get_index(lua::REGISTRYINDEX, lua::GLOBALS);
    walk.first_visit(lua.identity(-1));
    lua.raw_set_index(queue.index, 1);
    queue.paths.push((String::new(), 0));
    let mut next = 0;

    while next < queue.paths.len() {
        let (path, depth) = queue.paths[next].clone();
        next += 1;
        lua.raw_get_index(queue.index, next as lua::Integer);
        table(walk, &mut queue, lua, -1, &path, depth);
        lua.pop(1);
    }
}

pub fn snapshot_state(lua: &mut Lua) -> Value {
    let mut walk = Walk::default();
    let top = lua.top();
    walk_from_globals(&mut walk, lua);
    lua.set_top(top);

    let tables = largest(std::mem::take(&mut walk.tables), LARGEST_TABLES);

    json!({
        "heap_bytes": lua.memory(),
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

    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return json!({ "error": format!("{identifier} is not running") });
    };

    snapshot_state(&mut lua)
}
