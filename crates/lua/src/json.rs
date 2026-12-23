use core::ffi::{c_char, c_int};

use astral_pluto_capi::marks::{self, Marks};
use serde_json::{Map, Number, Value};

use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::support::bridge::{AstralRustString, bytes};

pub const MAXIMUM_TABLE_DEPTH: i32 = 32;
const SLOTS_PER_LEVEL: c_int = 6;
const ARRAY_MARKER: &str = "astral.json.array";
pub const LAZY_METATABLE: &str = "astral.json.lazy";
pub const LAZY_MATERIALIZE: &str = "astral.json.lazy.materialize";
pub const LAZY_NEW: &str = "astral.json.lazy.new";

/// # Safety
///
/// `state` must be a live Lua state the caller owns for the duration of the call.
pub unsafe fn push_array_metatable(state: *mut LuaState) {
    array_metatable(&mut unsafe { Lua::from_raw(state) });
}

fn array_metatable(lua: &mut Lua) {
    if lua.get_field(lua::REGISTRYINDEX, ARRAY_MARKER) == lua::TTABLE {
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

    array_metatable(lua);
    let marked = lua.raw_equal(-1, -2);
    lua.pop(2);

    marked
}

fn lazy_proxy(lua: &mut Lua, index: c_int) -> bool {
    if !lua.get_metatable(index) {
        return false;
    }

    lua.get_field(lua::REGISTRYINDEX, LAZY_METATABLE);
    let lazy = lua.raw_equal(-1, -2);
    lua.pop(2);

    lazy
}

fn push_materialized(lua: &mut Lua, index: c_int) -> bool {
    if lua.get_field(lua::REGISTRYINDEX, LAZY_MATERIALIZE) != lua::TFUNCTION {
        lua.pop(1);
        return false;
    }

    lua.push_value(index);

    if lua.pcall(1, 1) != lua::OK || !lua.is_table(-1) {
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

/// # Safety
///
/// `state` must be a live Lua state the caller owns for the duration of the call.
pub unsafe fn to_json(state: *mut LuaState, index: c_int, depth: i32) -> Option<Value> {
    read(&mut unsafe { Lua::from_raw(state) }, index, depth, false)
}

/// Reads any value, naming what JSON cannot hold, such as `<function>`.
pub(crate) fn loose_json(lua: &mut Lua, index: c_int) -> Value {
    read(lua, index, 0, true).unwrap_or_else(|| Value::String("<table>".to_owned()))
}

fn read(lua: &mut Lua, index: c_int, depth: i32, loose: bool) -> Option<Value> {
    let index = lua.absolute(index);

    match lua.kind(index) {
        lua::TNIL => Some(Value::Null),
        lua::TBOOLEAN => Some(Value::Bool(lua.to_bool(index))),
        lua::TNUMBER if lua.is_integer(index) => Some(Value::from(lua.to_integer(index))),
        lua::TNUMBER => {
            Some(Number::from_f64(lua.to_number(index)).map_or(Value::Null, Value::Number))
        }
        lua::TSTRING => lua.text(index).map(Value::String),
        lua::TTABLE => {
            if depth > MAXIMUM_TABLE_DEPTH || !lua.check_stack(SLOTS_PER_LEVEL) {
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
                    lua::TSTRING => lua.text(-2),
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
        lua::TFUNCTION if loose => Some(Value::String("<function>".to_owned())),
        _ if loose => Some(Value::String("<userdata>".to_owned())),
        _ => None,
    }
}

/// # Safety
///
/// `state` must be a live Lua state the caller owns for the duration of the call.
pub unsafe fn push_json(state: *mut LuaState, value: &Value, depth: i32) {
    write(&mut unsafe { Lua::from_raw(state) }, value, depth);
}

fn write(lua: &mut Lua, value: &Value, depth: i32) {
    match value {
        _ if depth > MAXIMUM_TABLE_DEPTH || !lua.check_stack(SLOTS_PER_LEVEL) => lua.push_nil(),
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
                write(lua, item, depth + 1);
                lua.raw_set_index(-2, position as lua::Integer + 1);
            }

            array_metatable(lua);
            lua.set_metatable(-2);
        }
        Value::Object(object) => {
            lua.create_table(0, object.len() as c_int);

            for (key, item) in object {
                if key.contains('\0') {
                    continue;
                }

                write(lua, item, depth + 1);
                lua.set_field(-2, key);
            }
        }
    }
}

struct PendingPush<'a> {
    value: &'a Value,
    depth: i32,
    marks: Marks,
}

unsafe extern "C" fn push_pending(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    let pending = unsafe { &*lua::lua_touserdata(state, 1).cast::<PendingPush>() };
    marks::add(pending.marks);
    write(&mut lua, pending.value, pending.depth);

    1
}

/// # Safety
///
/// `state` must be a live Lua state the caller owns for the duration of the call.
pub unsafe fn push_json_protected(state: *mut LuaState, value: &Value, depth: i32) -> bool {
    let mut lua = unsafe { Lua::from_raw(state) };
    let mut pending = PendingPush {
        value,
        depth,
        marks: marks::current(),
    };
    lua.push_function(push_pending);
    lua.push_light_userdata(&mut pending);

    if lua.pcall(1, 1) == lua::OK {
        return true;
    }

    lua.pop(1);

    false
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_to_json(
    state: *mut LuaState,
    index: c_int,
    depth: c_int,
) -> AstralRustString {
    match unsafe { to_json(state, index, depth) } {
        Some(value) => AstralRustString::new(value.to_string().into_bytes()),
        None => AstralRustString {
            bytes: core::ptr::null_mut(),
            length: 0,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_push_json(
    state: *mut LuaState,
    json: *const c_char,
    length: usize,
    depth: c_int,
) {
    let value: Value = serde_json::from_slice(bytes(json, length)).unwrap_or(Value::Null);
    unsafe { push_json(state, &value, depth) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_push_array_metatable(state: *mut LuaState) {
    unsafe { push_array_metatable(state) };
}
