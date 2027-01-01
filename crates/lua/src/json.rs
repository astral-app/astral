use core::ffi::c_int;

use astral_pluto_vm::marks::{self, Marks};
use astral_pluto_vm::origins;
use serde_json::{Map, Number, Value};

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;

pub const MAXIMUM_TABLE_DEPTH: i32 = 32;
const VALUE_STEPS: usize = 8;
const BYTES_PER_STEP: usize = 8;
const ARRAY_MARKER: &str = "astral.json.array";
pub const LAZY_METATABLE: &str = "astral.json.lazy";
pub const LAZY_MATERIALIZE: &str = "astral.json.lazy.materialize";
pub const RESPONSE_METATABLE: &str = "astral.response";
pub const LAZY_NEW: &str = "astral.json.lazy.new";

pub(crate) fn push_array_metatable(lua: &mut Lua) {
    if lua.get_field(lua::REGISTRYINDEX, ARRAY_MARKER) == lua::Type::Table {
        return;
    }

    lua.pop(1);
    lua.new_table();
    lua.push_value(-1);
    lua.set_field(lua::REGISTRYINDEX, ARRAY_MARKER);
}

fn marked_array(lua: &mut Lua, index: c_int) -> bool {
    if !lua.get_metatable(index) {
        return false;
    }

    push_array_metatable(lua);
    let marked = lua.raw_equal(-1, -2);
    lua.pop(2);

    marked
}

fn lazy_proxy(lua: &mut Lua, index: c_int) -> bool {
    if !lua.get_metatable(index) {
        return false;
    }

    let lazy = [LAZY_METATABLE, RESPONSE_METATABLE].iter().any(|key| {
        lua.get_field(lua::REGISTRYINDEX, key);
        let is_same = lua.raw_equal(-1, -2);
        lua.pop(1);

        is_same
    });
    lua.pop(1);

    lazy
}

fn push_materialized(lua: &mut Lua, index: c_int) -> bool {
    if lua.get_field(lua::REGISTRYINDEX, LAZY_MATERIALIZE) != lua::Type::Function {
        lua.pop(1);
        return false;
    }

    lua.push_value(index);

    if !lua.pcall(1, 1) || !lua.is_table(-1) {
        lua.pop(1);
        return false;
    }

    true
}

fn array_length(lua: &mut Lua, index: c_int, border: lua::Integer) -> Option<lua::Integer> {
    let mut highest: lua::Integer = 0;
    let mut count: lua::Integer = 0;

    lua.push_nil();

    while lua.next(index) {
        let position = lua.is_integer(-2).then(|| lua.to_integer(-2));
        lua.pop(1);

        let Some(position) = position.filter(|position| *position >= 1) else {
            lua.pop(1);
            return None;
        };

        highest = highest.max(position);
        count += 1;
    }

    (highest <= border.max(count.saturating_mul(2))).then_some(highest)
}

struct Counted(usize);

impl std::io::Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// How many bytes a value takes as JSON, without writing it anywhere.
pub fn encoded_length(value: &Value) -> usize {
    let mut counted = Counted(0);

    serde_json::to_writer(&mut counted, value).map_or(usize::MAX, |()| counted.0)
}

pub(crate) fn to_json(lua: &mut Lua, index: c_int, depth: i32) -> Option<Value> {
    read(lua, index, depth, false)
}

/// Reads any value, naming what JSON cannot hold, such as `<function>`.
pub(crate) fn loose_json(lua: &mut Lua, index: c_int) -> Value {
    read(lua, index, 0, true).unwrap_or_else(|| Value::String("<table>".to_owned()))
}

fn read(lua: &mut Lua, index: c_int, depth: i32, loose: bool) -> Option<Value> {
    let index = lua.absolute(index);

    if !lua.can_afford(VALUE_STEPS + lua.text_length(index) / BYTES_PER_STEP) {
        return None;
    }

    match lua.kind(index) {
        lua::Type::Nil => Some(Value::Null),
        lua::Type::Boolean => Some(Value::Bool(lua.to_bool(index))),
        lua::Type::Number if lua.is_integer(index) => Some(Value::from(lua.to_integer(index))),
        lua::Type::Number => {
            Some(Number::from_f64(lua.to_number(index)).map_or(Value::Null, Value::Number))
        }
        lua::Type::String => lua.text(index).map(Value::String),
        lua::Type::Table => {
            if depth > MAXIMUM_TABLE_DEPTH {
                return None;
            }

            if lazy_proxy(lua, index) {
                if !push_materialized(lua, index) {
                    return None;
                }

                let materialized = read(lua, -1, depth, loose);
                lua.pop(1);
                return materialized;
            }

            let border = lua.raw_len(index) as lua::Integer;
            let length = array_length(lua, index, border);

            if let Some(length) = length.filter(|length| *length > 0 || marked_array(lua, index)) {
                let mut items = Vec::with_capacity(length as usize);

                for position in 1..=length {
                    lua.raw_get_index(index, position);
                    let item = read(lua, -1, depth + 1, loose);
                    lua.pop(1);
                    items.push(item?);
                }

                return Some(Value::Array(items));
            }

            let mut object = Map::new();
            lua.push_nil();

            while lua.next(index) {
                let key = match lua.kind(-2) {
                    lua::Type::String => lua.text(-2),
                    _ if loose => Some(lua.display(-2)),
                    _ => None,
                };

                let item = key.as_ref().and_then(|_| read(lua, -1, depth + 1, loose));

                let (Some(key), Some(item)) = (key, item) else {
                    lua.pop(2);
                    return None;
                };

                object.insert(key, item);
                lua.pop(1);
            }

            Some(Value::Object(object))
        }
        lua::Type::LightUserdata if lua.is_json_null(index) => Some(Value::Null),
        lua::Type::Function if loose => Some(Value::String("<function>".to_owned())),
        _ if loose => Some(Value::String("<userdata>".to_owned())),
        _ => None,
    }
}

pub(crate) fn push_json(lua: &mut Lua, value: &Value, depth: i32) {
    match value {
        _ if depth > MAXIMUM_TABLE_DEPTH => lua.push_nil(),
        Value::Null => lua.push_nil(),
        Value::Bool(flag) => lua.push_bool(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => lua.push_integer(integer),
            None => lua.push_number(number.as_f64().unwrap_or(0.0)),
        },
        Value::String(text) => lua.push_str(text),
        Value::Array(items) => {
            lua.create_table(items.len() as c_int, 0);

            for (position, item) in items.iter().enumerate() {
                let _within = origins::within(|| (position + 1).to_string().into());
                push_json(lua, item, depth + 1);
                lua.raw_set_index(-2, position as lua::Integer + 1);
            }

            push_array_metatable(lua);
            lua.set_metatable(-2);
        }
        Value::Object(object) => {
            lua.create_table(0, object.len() as c_int);

            for (key, item) in object {
                if key.contains('\0') {
                    continue;
                }

                let _within = origins::within(|| key.as_str().into());
                push_json(lua, item, depth + 1);
                lua.set_field(-2, key);
            }
        }
    }
}

fn is_same_table(lua: &mut Lua, index: c_int, original: &Map<String, Value>, depth: i32) -> bool {
    let is_shown = |key: &str, value: &Value| {
        !value.is_null() && !key.contains('\0') && depth < MAXIMUM_TABLE_DEPTH
    };

    let mut left = original
        .iter()
        .filter(|(key, value)| is_shown(key, value))
        .count();
    lua.push_nil();

    while lua.next(index) {
        let before = (lua.kind(-2) == lua::Type::String)
            .then(|| lua.text(-2))
            .flatten()
            .and_then(|key| original.get(&key));

        if !before.is_some_and(|before| is_same(lua, -1, before, depth + 1)) {
            lua.pop(2);
            return false;
        }

        left = left.saturating_sub(usize::from(before.is_some_and(|before| !before.is_null())));
        lua.pop(1);
    }

    left == 0
}

fn is_same_list(lua: &mut Lua, index: c_int, original: &[Value], depth: i32) -> bool {
    (0..=original.len()).all(|position| {
        let before = original.get(position).unwrap_or(&Value::Null);
        lua.raw_get_index(index, position as lua::Integer + 1);
        let same = (depth >= MAXIMUM_TABLE_DEPTH && lua.is_none_or_nil(-1))
            || is_same(lua, -1, before, depth + 1);
        lua.pop(1);

        same
    })
}

/// Whether the value at `index` still is what `push_json` made of `original`.
pub(crate) fn is_same(lua: &mut Lua, index: c_int, original: &Value, depth: i32) -> bool {
    let index = lua.absolute(index);

    match (original, lua.kind(index)) {
        (Value::Null, lua::Type::Nil) => true,
        (Value::Null, _) => lua.is_json_null(index),
        (Value::Bool(before), lua::Type::Boolean) => lua.to_bool(index) == *before,
        (Value::Number(before), lua::Type::Number) => match before.as_i64() {
            Some(before) => lua.is_integer(index) && lua.to_integer(index) == before,
            None => !lua.is_integer(index) && Some(lua.to_number(index)) == before.as_f64(),
        },
        (Value::String(before), lua::Type::String) => lua
            .bytes(index)
            .is_some_and(|text| text == before.as_bytes()),
        (Value::Array(before), lua::Type::Table) => is_same_list(lua, index, before, depth),
        (Value::Object(before), lua::Type::Table) => is_same_table(lua, index, before, depth),
        _ => false,
    }
}

fn counterpart<'a>(original: &'a [Value], position: usize, item: &Value) -> Option<&'a Value> {
    let beside = original.get(position);

    let Some(id) = item.get("id") else {
        return beside;
    };

    beside
        .filter(|before| before.get("id") == Some(id))
        .or_else(|| original.iter().find(|before| before.get("id") == Some(id)))
}

fn is_empty_object(value: &Value) -> bool {
    value.as_object().is_some_and(Map::is_empty)
}

/// Puts back what a Lua table cannot hold of `original`: its nulls, and that an empty list is a list.
pub(crate) fn restore_shape(original: &Value, changed: &mut Value) {
    match (original, changed) {
        (Value::Object(original), Value::Object(changed)) => {
            for (key, before) in original {
                match changed.get_mut(key) {
                    Some(item) => restore_shape(before, item),
                    None if before.is_null() => {
                        changed.insert(key.clone(), Value::Null);
                    }
                    None => {}
                }
            }
        }
        (Value::Array(original), Value::Array(changed)) => {
            for (position, item) in changed.iter_mut().enumerate() {
                if let Some(before) = counterpart(original, position, item) {
                    restore_shape(before, item);
                }
            }
        }
        (Value::Array(_), changed) if is_empty_object(changed) => {
            *changed = Value::Array(Vec::new());
        }
        _ => {}
    }
}

struct PendingPush<'a> {
    value: &'a Value,
    depth: i32,
    marks: Marks,
}

fn push_pending(lua: &mut Lua) -> Outcome {
    let pending = lua.address_at(1).cast::<PendingPush>();
    let pending = unsafe { pending.as_ref() }.ok_or("nothing to push")?;
    marks::add(pending.marks);
    push_json(lua, pending.value, pending.depth);

    Ok(1)
}

pub(crate) fn push_json_protected(lua: &mut Lua, value: &Value, depth: i32) -> bool {
    let pending = PendingPush {
        value,
        depth,
        marks: marks::current(),
    };

    lua.push_function(push_pending);
    lua.push_address(&raw const pending);

    if lua.pcall(1, 1) {
        return true;
    }

    lua.pop(1);

    false
}
