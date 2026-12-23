use core::ffi::{c_char, c_int, c_void};
use std::ffi::CStr;

use astral_pluto_vm::Kind;
use astral_pluto_vm::Value;

use crate::stack::{c_closure, push_text, string_at};
use crate::state::{LuaState, state};
use crate::{CFunction, Integer, REGISTRYINDEX};

const NOREF: c_int = -2;
const REFNIL: c_int = -1;
const LOADED: &str = "_LOADED";
const GCCOLLECT: c_int = 2;
const GCCOUNT: c_int = 3;
const GCCOUNTB: c_int = 4;
const KIBIBYTE: usize = 1024;
const GCSTEP: c_int = 5;
const EMPTY: &CStr = c"";

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_ref(pointer: *mut LuaState, table: c_int) -> c_int {
    let lua = state(pointer);
    let target = lua.get(table);
    let value = lua.pop();
    if value.is_nil() {
        return REFNIL;
    }
    let Kind::Table(target) = target.kind() else {
        return NOREF;
    };
    let reference = if table == REGISTRYINDEX {
        lua.reference()
    } else {
        target.borrow().length() as c_int + 1
    };
    let _ = target
        .borrow_mut()
        .set(Value::Int(Integer::from(reference)), value);
    reference
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_unref(pointer: *mut LuaState, table: c_int, reference: c_int) {
    let lua = state(pointer);
    if reference < 0 {
        return;
    }
    if let Kind::Table(target) = lua.get(table).kind() {
        let _ = target
            .borrow_mut()
            .set(Value::Int(Integer::from(reference)), Value::Nil);
    }
    if table == REGISTRYINDEX {
        lua.release_reference(reference);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_len(pointer: *mut LuaState, index: c_int) -> Integer {
    let lua = state(pointer);
    let value = lua.get(index);
    let length = match lua.vm().length(&value) {
        Ok(length) => length,
        Err(error) => {
            lua.raise(error);
            return 0;
        }
    };
    match length.kind() {
        Kind::Int(length) => length,
        Kind::Float(length) => length as Integer,
        _ => {
            lua.raise_text("object length is not an integer");
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_tolstring(
    pointer: *mut LuaState,
    index: c_int,
    length: *mut usize,
) -> *const c_char {
    let lua = state(pointer);
    let value = lua.get(index);
    let text = match lua.vm().tostring(&value) {
        Ok(text) => text,
        Err(error) => {
            lua.raise(error);
            Value::str("")
        }
    };
    let text = match text.kind() {
        Kind::Str(_) => text,
        _ => Value::str("'__tostring' must return a string"),
    };
    lua.push(text);
    string_at(lua, -1, length)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_checklstring(
    pointer: *mut LuaState,
    index: c_int,
    length: *mut usize,
) -> *const c_char {
    let lua = state(pointer);
    let found = string_at(lua, index, length);
    if !found.is_null() {
        return found;
    }

    let got = if lua.exists(index) {
        lua.get(index).type_name()
    } else {
        "no value"
    };
    lua.raise_text(&format!(
        "bad argument #{index} (string expected, got {got})"
    ));
    if !length.is_null() {
        unsafe { *length = 0 };
    }
    EMPTY.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_newmetatable(pointer: *mut LuaState, name: *const c_char) -> c_int {
    let lua = state(pointer);
    let registry = lua.registry.clone();
    let name = lua.key(unsafe { CStr::from_ptr(name) });
    let existing = lua.vm().index(&registry, &name).unwrap_or_default();
    if !existing.is_nil() {
        lua.push(existing);
        return 0;
    }

    let meta = lua.vm().new_table();
    meta.borrow_mut().set_str("__name", name.clone());
    if let Some(table) = lua.registry_table() {
        let _ = table.borrow_mut().set(name, Value::Table(meta.clone()));
    }
    lua.push(Value::Table(meta));
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_testudata(
    pointer: *mut LuaState,
    index: c_int,
    name: *const c_char,
) -> *mut c_void {
    let lua = state(pointer);
    let object = lua.get(index);
    let Kind::Userdata(userdata) = object.kind() else {
        return core::ptr::null_mut();
    };
    let wanted = lua
        .registry_table()
        .map(|table| {
            table
                .borrow()
                .get(&lua.key(unsafe { CStr::from_ptr(name) }))
        })
        .unwrap_or_default();
    let meta = userdata.meta.borrow().clone();
    let matches = match (wanted.kind(), meta.as_ref()) {
        (Kind::Table(wanted), Some(meta)) => std::rc::Rc::ptr_eq(&wanted, meta),
        _ => false,
    };
    if matches {
        userdata.data().cast()
    } else {
        core::ptr::null_mut()
    }
}

fn loaded_table(lua: &mut LuaState) -> Value {
    let Some(registry) = lua.registry_table() else {
        return Value::Nil;
    };
    let existing = registry.borrow().get_str(LOADED);
    if !existing.is_nil() {
        return existing;
    }
    let loaded = Value::Table(lua.vm().new_table());
    registry.borrow_mut().set_str(LOADED, loaded.clone());
    loaded
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_requiref(
    pointer: *mut LuaState,
    name: *const c_char,
    open: CFunction,
    global: c_int,
) {
    let lua = state(pointer);
    let loaded = loaded_table(lua);
    let module_name = lua.key(unsafe { CStr::from_ptr(name) });
    let Kind::Table(loaded_modules) = loaded.kind() else {
        return;
    };
    let mut module = loaded_modules.borrow().get(&module_name);

    if !module.truthy() {
        let opener = c_closure(pointer, open, Vec::new());
        let lua = state(pointer);
        module = match lua.vm().call(opener, vec![module_name.clone()]) {
            Ok(results) => results.into_iter().next().unwrap_or_default(),
            Err(error) => {
                lua.raise(error);
                Value::Nil
            }
        };
        let stored = if module.is_nil() {
            Value::Bool(true)
        } else {
            module.clone()
        };
        let _ = loaded_modules.borrow_mut().set(module_name.clone(), stored);
    }

    let lua = state(pointer);
    if global != 0 {
        let globals = lua.vm().globals.clone();
        let _ = globals.borrow_mut().set(module_name, module.clone());
    }
    lua.push(module);
}

pub fn collect(lua: &mut LuaState, what: c_int) -> c_int {
    match what {
        GCCOLLECT | GCSTEP => {
            lua.vm().collect_garbage();
            0
        }
        GCCOUNT => (lua.vm().memory() / KIBIBYTE) as c_int,
        GCCOUNTB => (lua.vm().memory() % KIBIBYTE) as c_int,
        _ => 0,
    }
}

pub fn raise_message(lua: &mut LuaState, message: &[u8]) -> c_int {
    push_text(lua, message);
    let error = lua.pop();
    lua.pending = Some(error);
    0
}
