use core::ffi::c_int;

use serde_json::{Value, json};

use crate::api::Type;
use crate::handle::Lua;

const MOST_ENTRIES: usize = 40;
const DEEPEST: u32 = 3;

fn kind_name(kind: Type) -> &'static str {
    match kind {
        Type::Nil => "nil",
        Type::Boolean => "boolean",
        Type::Number => "number",
        Type::String => "string",
        Type::Table => "table",
        Type::Function => "function",
        _ => "userdata",
    }
}

fn table_entries(lua: &mut Lua, index: c_int, depth: u32) -> (Vec<Value>, usize) {
    let mut entries = Vec::new();
    let mut more = 0;

    lua.push_nil();

    while lua.next(index) {
        if entries.len() < MOST_ENTRIES {
            let key = lua.display(-2);
            entries.push(json!([key, shape(lua, -1, depth + 1)]));
        } else {
            more += 1;
        }

        lua.pop(1);
    }

    (entries, more)
}

/// Describes the value at `index` for the studio: its type, its text, and a table's entries a few levels deep.
pub fn shape(lua: &mut Lua, index: c_int, depth: u32) -> Value {
    let index = lua.absolute(index);
    let kind = lua.kind(index);
    let text = lua.display(index);

    if kind != Type::Table || depth >= DEEPEST {
        return json!({ "type": kind_name(kind), "text": text });
    }

    let (entries, more) = table_entries(lua, index, depth);

    json!({ "type": "table", "text": text, "entries": entries, "more": more })
}
