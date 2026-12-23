use astral_pluto_vm::Kind;
use astral_pluto_vm::Str;
use core::ffi::{c_char, c_int, c_uint, c_void};
use std::cell::RefCell;
use std::ffi::CStr;
use std::rc::Rc;

use astral_pluto_vm::{
    Error, Pausable, SharedCode, Trace, Userdata, Value, Vm, float_to_int, marks, parse_number,
};

use crate::state::{Frame, FrameKind, LuaState, Upvalues, state};
use crate::{Alloc, CFunction, ERRRUN, ERRSYNTAX, Integer, MULTRET, Number, OK, Writer};

const TNONE: c_int = -1;
const TNIL: c_int = 0;
const TBOOLEAN: c_int = 1;
const TLIGHTUSERDATA: c_int = 2;
const TNUMBER: c_int = 3;
const TSTRING: c_int = 4;
const TTABLE: c_int = 5;
const TFUNCTION: c_int = 6;
const TUSERDATA: c_int = 7;
const TTHREAD: c_int = 8;
const BYTECODE_SIGNATURE: &[u8] = b"\x1bLua";
const C_FUNCTION_NAME: &str = "?";

pub fn type_code(value: &Value) -> c_int {
    match value.kind() {
        Kind::Nil => TNIL,
        Kind::Bool(_) => TBOOLEAN,
        Kind::LightUserdata(_) => TLIGHTUSERDATA,
        Kind::Int(_) | Kind::Float(_) => TNUMBER,
        Kind::Str(_) => TSTRING,
        Kind::Table(_) => TTABLE,
        Kind::Lua(_) | Kind::Native(_) => TFUNCTION,
        Kind::Userdata(_) => TUSERDATA,
        Kind::Thread(_) => TTHREAD,
    }
}

fn bytes_from<'a>(text: *const c_char, length: usize) -> &'a [u8] {
    if text.is_null() || length == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) }
    }
}

/// Runs a host function on arguments `enter` puts on the host stack, then hands its results to
/// `leave`.
unsafe fn run_c<R>(
    pointer: *mut LuaState,
    function: CFunction,
    upvalues: Option<Upvalues>,
    kind: FrameKind,
    enter: impl FnOnce(&mut Vec<Value>),
    leave: impl FnOnce(std::vec::Drain<'_, Value>) -> Result<R, Error>,
) -> Result<R, Error> {
    let lua = state(pointer);
    let raised_before = lua.pending.take();
    let base = lua.stack.len();
    lua.frames.push(Frame {
        base,
        upvalues,
        kind,
    });
    enter(&mut lua.stack);
    let returned = unsafe { function(pointer) };
    let lua = state(pointer);
    lua.frames.pop();
    let outcome = match lua.pending.take() {
        Some(error) => Err(Error::Runtime(error)),
        None => {
            let wanted = usize::try_from(returned).unwrap_or(0);
            let start = lua.stack.len().saturating_sub(wanted).max(base);
            leave(lua.stack.drain(start..))
        }
    };
    lua.stack.truncate(base);
    lua.pending = raised_before;
    outcome
}

pub unsafe fn call_c(
    pointer: *mut LuaState,
    function: CFunction,
    upvalues: Option<Upvalues>,
    kind: FrameKind,
    arguments: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    unsafe {
        run_c(
            pointer,
            function,
            upvalues,
            kind,
            |stack| stack.extend(arguments),
            |results| Ok(results.collect()),
        )
    }
}

pub fn c_closure(pointer: *mut LuaState, function: CFunction, upvalues: Vec<Value>) -> Value {
    let upvalues: Upvalues = Rc::new(RefCell::new(upvalues));
    let shared = upvalues.clone();
    Value::native_from_host(
        C_FUNCTION_NAME,
        move |_, arguments| unsafe {
            call_c(
                pointer,
                function,
                Some(upvalues.clone()),
                FrameKind::Function,
                arguments,
            )
        },
        move |vm, base, count| {
            let vm: *mut Vm = vm;
            unsafe {
                run_c(
                    pointer,
                    function,
                    Some(shared.clone()),
                    FrameKind::Function,
                    |stack| (*vm).take_arguments(base, count, stack),
                    |results| (*vm).leave_results(base, results),
                )
            }
        },
    )
}

fn push_results(lua: &mut LuaState, results: Vec<Value>, wanted: c_int) {
    if wanted == MULTRET {
        lua.stack.extend(results);
        return;
    }

    let wanted = usize::try_from(wanted).unwrap_or(0);
    let mut results = results.into_iter();
    for _ in 0..wanted {
        let value = results.next().unwrap_or_default();
        lua.push(value);
    }
}

fn take_call(lua: &mut LuaState, arguments: c_int) -> (Value, Vec<Value>) {
    let count = usize::try_from(arguments).unwrap_or(0);
    let start = lua.stack.len().saturating_sub(count).max(lua.base());
    let arguments = lua.stack.split_off(start);
    let function = lua.pop();
    (function, arguments)
}

fn to_integer(value: &Value) -> Option<Integer> {
    match value.kind() {
        Kind::Int(int) => Some(int),
        Kind::Float(float) => float_to_int(float),
        Kind::Str(text) => match parse_number(&text)?.kind() {
            Kind::Int(int) => Some(int),
            Kind::Float(float) => float_to_int(float),
            _ => None,
        },
        _ => None,
    }
}

fn to_number(value: &Value) -> Option<Number> {
    match value.kind() {
        Kind::Int(int) => Some(int as Number),
        Kind::Float(float) => Some(float),
        Kind::Str(text) => match parse_number(&text)?.kind() {
            Kind::Int(int) => Some(int as Number),
            Kind::Float(float) => Some(float),
            _ => None,
        },
        _ => None,
    }
}

fn report(is_number: *mut c_int, found: bool) {
    if !is_number.is_null() {
        unsafe { *is_number = c_int::from(found) };
    }
}

pub fn string_at(lua: &mut LuaState, index: c_int, length: *mut usize) -> *const c_char {
    let value = lua.get(index);
    let text = match value.kind() {
        Kind::Str(text) => {
            marks::add(Str::marks(&text));
            text.clone()
        }
        Kind::Int(_) | Kind::Float(_) => {
            let text = value.as_bytes().unwrap_or_else(|| Str::from(&b""[..]));
            lua.set(index, Value::Str(text.clone()));
            text
        }
        _ => {
            if !length.is_null() {
                unsafe { *length = 0 };
            }
            return core::ptr::null();
        }
    };

    if !length.is_null() {
        unsafe { *length = text.len() };
    }
    crate::state::c_string(&text)
}

pub fn push_text(lua: &mut LuaState, bytes: &[u8]) -> *const c_char {
    let text = lua.text(bytes);
    let pointer = crate::state::c_string(&text);
    lua.vm().adopt(bytes.len());
    lua.push(Value::Str(text));
    pointer
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_newstate(
    allocate: Option<Alloc>,
    user: *mut c_void,
    _seed: c_uint,
) -> *mut LuaState {
    LuaState::create(Vm::new(), allocate, user)
}

/// Makes a state that finds the strings of `code` before it makes its own.
pub fn new_sharing_state(
    code: &'static SharedCode,
    allocate: Alloc,
    user: *mut c_void,
) -> *mut LuaState {
    LuaState::create(Vm::sharing(code), Some(allocate), user)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_newstate() -> *mut LuaState {
    LuaState::create(Vm::new(), None, core::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_close(pointer: *mut LuaState) {
    if !pointer.is_null() {
        unsafe { LuaState::destroy(pointer) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getallocf(pointer: *mut LuaState, user: *mut *mut c_void) -> Alloc {
    let lua = state(pointer);
    if !user.is_null() {
        unsafe { *user = lua.user };
    }
    lua.allocate
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_gettop(pointer: *mut LuaState) -> c_int {
    state(pointer).top()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_settop(pointer: *mut LuaState, index: c_int) {
    let lua = state(pointer);
    let base = lua.base();
    let length = if index >= 0 {
        base + index as usize
    } else {
        (lua.stack.len() as isize + index as isize + 1).max(base as isize) as usize
    };
    lua.stack.resize(length, Value::Nil);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_absindex(pointer: *mut LuaState, index: c_int) -> c_int {
    state(pointer).absolute(index)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_checkstack(_: *mut LuaState, _: c_int) -> c_int {
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rotate(pointer: *mut LuaState, index: c_int, count: c_int) {
    let lua = state(pointer);
    let crate::state::Slot::Stack(start) = lua.slot(index) else {
        return;
    };
    let window = &mut lua.stack[start..];
    if window.is_empty() {
        return;
    }
    let shift = count.unsigned_abs() as usize % window.len();
    if count >= 0 {
        window.rotate_right(shift);
    } else {
        window.rotate_left(shift);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_copy(pointer: *mut LuaState, from: c_int, to: c_int) {
    let lua = state(pointer);
    let value = lua.get(from);
    lua.set(to, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushvalue(pointer: *mut LuaState, index: c_int) {
    let lua = state(pointer);
    let value = lua.get(index);
    lua.push(value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_type(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    if lua.exists(index) {
        type_code(&lua.get(index))
    } else {
        TNONE
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_typename(_: *mut LuaState, code: c_int) -> *const c_char {
    let name: &CStr = match code {
        TNIL => c"nil",
        TBOOLEAN => c"boolean",
        TLIGHTUSERDATA | TUSERDATA => c"userdata",
        TNUMBER => c"number",
        TSTRING => c"string",
        TTABLE => c"table",
        TFUNCTION => c"function",
        TTHREAD => c"thread",
        _ => c"no value",
    };
    name.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_toboolean(pointer: *mut LuaState, index: c_int) -> c_int {
    c_int::from(state(pointer).get(index).truthy())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_tointegerx(
    pointer: *mut LuaState,
    index: c_int,
    is_number: *mut c_int,
) -> Integer {
    let found = to_integer(&state(pointer).get(index));
    report(is_number, found.is_some());
    found.unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_tonumberx(
    pointer: *mut LuaState,
    index: c_int,
    is_number: *mut c_int,
) -> Number {
    let found = to_number(&state(pointer).get(index));
    report(is_number, found.is_some());
    found.unwrap_or(0.0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_isinteger(pointer: *mut LuaState, index: c_int) -> c_int {
    c_int::from(matches!(state(pointer).get(index).kind(), Kind::Int(_)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_isnumber(pointer: *mut LuaState, index: c_int) -> c_int {
    c_int::from(to_number(&state(pointer).get(index)).is_some())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_isstring(pointer: *mut LuaState, index: c_int) -> c_int {
    c_int::from(matches!(
        state(pointer).get(index).kind(),
        Kind::Str(_) | Kind::Int(_) | Kind::Float(_)
    ))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_tolstring(
    pointer: *mut LuaState,
    index: c_int,
    length: *mut usize,
) -> *const c_char {
    string_at(state(pointer), index, length)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawlen(pointer: *mut LuaState, index: c_int) -> u64 {
    match state(pointer).get(index).kind() {
        Kind::Str(text) => text.len() as u64,
        Kind::Table(table) => table.borrow().length().max(0) as u64,
        Kind::Userdata(userdata) => userdata.size() as u64,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_touserdata(pointer: *mut LuaState, index: c_int) -> *mut c_void {
    match state(pointer).get(index).kind() {
        Kind::Userdata(userdata) => userdata.data().cast(),
        Kind::LightUserdata(address) => address as *mut c_void,
        _ => core::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_topointer(pointer: *mut LuaState, index: c_int) -> *const c_void {
    state(pointer).get(index).identity() as *const c_void
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawequal(pointer: *mut LuaState, left: c_int, right: c_int) -> c_int {
    let lua = state(pointer);
    let equal = lua.exists(left) && lua.exists(right) && lua.get(left).raw_equals(&lua.get(right));
    c_int::from(equal)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushnil(pointer: *mut LuaState) {
    state(pointer).push(Value::Nil);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushboolean(pointer: *mut LuaState, value: c_int) {
    state(pointer).push(Value::Bool(value != 0));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushinteger(pointer: *mut LuaState, value: Integer) {
    state(pointer).push(Value::Int(value));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushnumber(pointer: *mut LuaState, value: Number) {
    state(pointer).push(Value::Float(value));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushlstring(
    pointer: *mut LuaState,
    text: *const c_char,
    length: usize,
) -> *const c_char {
    push_text(state(pointer), bytes_from(text, length))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushstring(
    pointer: *mut LuaState,
    text: *const c_char,
) -> *const c_char {
    let lua = state(pointer);
    if text.is_null() {
        lua.push(Value::Nil);
        return core::ptr::null();
    }
    push_text(lua, unsafe { CStr::from_ptr(text) }.to_bytes())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushexternalstring(
    pointer: *mut LuaState,
    text: *const c_char,
    length: usize,
    release: Option<Alloc>,
    owner: *mut c_void,
) -> *const c_char {
    let copied = push_text(state(pointer), bytes_from(text, length));
    if let Some(release) = release {
        unsafe { release(owner, text.cast_mut().cast(), length + 1, 0) };
    }
    copied
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushlightuserdata(pointer: *mut LuaState, address: *mut c_void) {
    state(pointer).push(Value::LightUserdata(address as usize));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pushcclosure(
    pointer: *mut LuaState,
    function: CFunction,
    upvalues: c_int,
) {
    let lua = state(pointer);
    let count = usize::try_from(upvalues).unwrap_or(0);
    let start = lua.stack.len().saturating_sub(count).max(lua.base());
    let captured = lua.stack.split_off(start);
    let closure = c_closure(pointer, function, captured);
    state(pointer).push(closure);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_createtable(pointer: *mut LuaState, array: c_int, record: c_int) {
    let lua = state(pointer);
    let table = lua.vm().fresh_table(
        usize::try_from(array).unwrap_or(0),
        usize::try_from(record).unwrap_or(0),
    );
    lua.push(Value::Table(table));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_newuserdatauv(
    pointer: *mut LuaState,
    size: usize,
    user_values: c_int,
) -> *mut c_void {
    let userdata = Rc::new(Userdata::new(
        size,
        usize::try_from(user_values).unwrap_or(0),
    ));
    let data = userdata.data();
    state(pointer).push(Value::Userdata(userdata));
    data.cast()
}

fn index_value(lua: &mut LuaState, object: &Value, key: &Value) -> c_int {
    let value = match lua.vm().index(object, key) {
        Ok(value) => value,
        Err(error) => {
            lua.raise(error);
            Value::Nil
        }
    };
    let code = type_code(&value);
    lua.push(value);
    code
}

fn assign(lua: &mut LuaState, object: &Value, key: Value, value: Value) {
    if let Err(error) = lua.vm().set_index(object, key, value) {
        lua.raise(error);
    }
}

/// # Safety
///
/// `pointer` must be a live state with a value at `index`.
pub unsafe fn get_field(pointer: *mut LuaState, index: c_int, name: &str) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let key = Value::Str(lua.name(name.as_bytes()));
    index_value(lua, &object, &key)
}

/// # Safety
///
/// `pointer` must be a live state with a value on top and another at `index`.
pub unsafe fn set_field(pointer: *mut LuaState, index: c_int, name: &str) {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = lua.pop();
    let key = Value::Str(lua.name(name.as_bytes()));
    assign(lua, &object, key, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getfield(
    pointer: *mut LuaState,
    index: c_int,
    name: *const c_char,
) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let key = lua.key(unsafe { CStr::from_ptr(name) });
    index_value(lua, &object, &key)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_setfield(pointer: *mut LuaState, index: c_int, name: *const c_char) {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = lua.pop();
    let key = lua.key(unsafe { CStr::from_ptr(name) });
    assign(lua, &object, key, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_gettable(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let key = lua.pop();
    index_value(lua, &object, &key)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_settable(pointer: *mut LuaState, index: c_int) {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = lua.pop();
    let key = lua.pop();
    assign(lua, &object, key, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getglobal(pointer: *mut LuaState, name: *const c_char) -> c_int {
    let lua = state(pointer);
    let globals = Value::Table(lua.vm().globals.clone());
    let key = lua.key(unsafe { CStr::from_ptr(name) });
    index_value(lua, &globals, &key)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_setglobal(pointer: *mut LuaState, name: *const c_char) {
    let lua = state(pointer);
    let globals = Value::Table(lua.vm().globals.clone());
    let value = lua.pop();
    let key = lua.key(unsafe { CStr::from_ptr(name) });
    assign(lua, &globals, key, value);
}

fn raw_get(object: &Value, key: &Value) -> Value {
    match object.kind() {
        Kind::Table(table) => table.borrow().get(key),
        _ => Value::Nil,
    }
}

fn raw_set(lua: &mut LuaState, object: &Value, key: Value, value: Value) {
    if let Kind::Table(table) = object.kind()
        && let Err(message) = table.borrow_mut().set(key, value)
    {
        lua.raise_text(message);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawget(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let key = lua.pop();
    let value = raw_get(&object, &key);
    let code = type_code(&value);
    lua.push(value);
    code
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawset(pointer: *mut LuaState, index: c_int) {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = lua.pop();
    let key = lua.pop();
    raw_set(lua, &object, key, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawgeti(
    pointer: *mut LuaState,
    index: c_int,
    position: Integer,
) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = raw_get(&object, &Value::Int(position));
    let code = type_code(&value);
    lua.push(value);
    code
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_rawseti(pointer: *mut LuaState, index: c_int, position: Integer) {
    let lua = state(pointer);
    let object = lua.get(index);
    let value = lua.pop();
    raw_set(lua, &object, Value::Int(position), value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_next(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let key = lua.pop();
    let Kind::Table(table) = object.kind() else {
        return 0;
    };
    let next = table.borrow().next(&key);
    match next {
        Ok(Some((key, value))) => {
            lua.push(key);
            lua.push(value);
            1
        }
        Ok(None) => 0,
        Err(message) => {
            lua.raise_text(message);
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getmetatable(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    let value = lua.get(index);
    match lua.vm().metatable(&value) {
        Some(meta) => {
            lua.push(Value::Table(meta));
            1
        }
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_setmetatable(pointer: *mut LuaState, index: c_int) -> c_int {
    let lua = state(pointer);
    let object = lua.get(index);
    let meta = match lua.pop().kind() {
        Kind::Table(meta) => Some((*meta).clone()),
        _ => None,
    };
    match object.kind() {
        Kind::Table(table) => lua.vm().set_metatable(&table, meta),
        Kind::Userdata(userdata) => lua.vm().set_userdata_metatable(&userdata, meta),
        _ => {}
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_callk(
    pointer: *mut LuaState,
    arguments: c_int,
    results: c_int,
    _context: isize,
    _continuation: *const c_void,
) {
    let lua = state(pointer);
    let (function, arguments) = take_call(lua, arguments);
    let outcome = lua.vm().call(function, arguments);
    let lua = state(pointer);
    match outcome {
        Ok(values) => push_results(lua, values, results),
        Err(error) => {
            lua.raise(error);
            push_results(lua, Vec::new(), results);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_pcallk(
    pointer: *mut LuaState,
    arguments: c_int,
    results: c_int,
    handler: c_int,
    _context: isize,
    _continuation: *const c_void,
) -> c_int {
    let lua = state(pointer);
    let handler = (handler != 0).then(|| lua.get(handler));
    let (function, arguments) = take_call(lua, arguments);
    let outcome = lua.vm().call(function, arguments);
    let lua = state(pointer);
    match outcome {
        Ok(values) => {
            push_results(lua, values, results);
            OK
        }
        Err(error) => {
            let mut message = error.value();
            if let Some(handler) = handler
                && let Ok(handled) = lua.vm().call(handler, vec![message.clone()])
            {
                message = handled.into_iter().next().unwrap_or_default();
            }
            state(pointer).push(message);
            ERRRUN
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_error(pointer: *mut LuaState) -> c_int {
    let lua = state(pointer);
    let error = lua.pop();
    lua.pending = Some(error);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_tothread(_: *mut LuaState, _: c_int) -> *mut LuaState {
    core::ptr::null_mut()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_isyieldable(pointer: *mut LuaState) -> c_int {
    c_int::from(state(pointer).vm().is_yieldable())
}

/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn mark_task(pointer: *mut LuaState, index: c_int) {
    let lua = state(pointer);
    let coroutine = lua.get(index);
    lua.vm().mark_task(&coroutine);
}

/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn set_memory_limit(pointer: *mut LuaState, bytes: usize) {
    state(pointer).vm().set_memory_limit(bytes);
}

/// # Safety
///
/// `pointer` must be a live state or null.
pub unsafe fn memory(pointer: *mut LuaState) -> usize {
    if pointer.is_null() {
        return 0;
    }

    state(pointer).vm().memory()
}

/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn can_preempt(pointer: *mut LuaState) -> bool {
    state(pointer).vm().can_preempt()
}

/// What a pausable call returns, beside `OK` and `ERRRUN`, when a hook paused it.
pub const PAUSED: c_int = 1;

fn push_outcome(lua: &mut LuaState, outcome: Result<Pausable, Error>, results: c_int) -> c_int {
    match outcome {
        Ok(Pausable::Finished(values)) => {
            push_results(lua, values, results);
            OK
        }
        Ok(Pausable::Paused(rest)) => {
            lua.push(rest);
            PAUSED
        }
        Err(error) => {
            lua.push(error.value());
            ERRRUN
        }
    }
}

/// Calls like `lua_pcall`, but a hook may pause it with `lua_yield`. The rest of the call is then on
/// top of the stack.
///
/// # Safety
///
/// `pointer` must be a live state with a function and its `arguments` on the stack.
pub unsafe fn call_pausable(pointer: *mut LuaState, arguments: c_int, results: c_int) -> c_int {
    let lua = state(pointer);
    let (function, arguments) = take_call(lua, arguments);
    let outcome = lua.vm().call_pausable(function, arguments);

    push_outcome(state(pointer), outcome, results)
}

/// Takes the rest of a paused call off the stack and goes on with it.
///
/// # Safety
///
/// `pointer` must be a live state with the rest of a paused call on top of the stack.
pub unsafe fn resume_paused(pointer: *mut LuaState, results: c_int) -> c_int {
    let lua = state(pointer);
    let rest = lua.pop();
    let outcome = lua.vm().resume_paused(&rest);

    push_outcome(state(pointer), outcome, results)
}

/// Where the error on top of the stack was raised, once.
///
/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn take_trace(pointer: *mut LuaState) -> Option<Trace> {
    let lua = state(pointer);
    let error = lua.get(-1);

    lua.vm().take_trace(&error)
}

/// The chunk and line that is running.
///
/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn running_place(pointer: *mut LuaState) -> Option<(Str, i32)> {
    state(pointer).vm().running_place()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_yieldk(
    pointer: *mut LuaState,
    _: c_int,
    _: isize,
    _: *const c_void,
) -> c_int {
    let lua = state(pointer);

    if lua.frame_kind() == FrameKind::Hook && lua.vm().can_preempt() {
        lua.preempting = true;
    } else {
        lua.pending = Some(Value::str("attempt to yield from outside a coroutine"));
    }

    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_loadbufferx(
    pointer: *mut LuaState,
    buffer: *const c_char,
    size: usize,
    name: *const c_char,
    mode: *const c_char,
) -> c_int {
    let lua = state(pointer);
    let source = bytes_from(buffer, size);
    let mode = if mode.is_null() {
        &b"bt"[..]
    } else {
        unsafe { CStr::from_ptr(mode) }.to_bytes()
    };
    let binary = source.starts_with(BYTECODE_SIGNATURE);
    let wanted = if binary { b'b' } else { b't' };

    if !mode.contains(&wanted) {
        let kind = if binary { "binary" } else { "text" };
        let mode = String::from_utf8_lossy(mode);
        push_text(
            lua,
            format!("attempt to load a {kind} chunk (mode is '{mode}')").as_bytes(),
        );
        return ERRSYNTAX;
    }

    let name = if name.is_null() {
        "?".to_owned()
    } else {
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    };
    let loaded = if binary {
        lua.vm().load_bytecode(source)
    } else {
        lua.vm().load(source, &name)
    };

    match loaded {
        Ok(function) => {
            lua.push(function);
            OK
        }
        Err(error) => {
            lua.push(error.value());
            ERRSYNTAX
        }
    }
}

/// Pushes the main function of code that every state runs from one copy.
///
/// # Safety
///
/// `pointer` must be a live state.
pub unsafe fn load_shared(pointer: *mut LuaState, code: &'static SharedCode) {
    let lua = state(pointer);
    let function = lua.vm().load_shared(code);
    lua.push(function);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_dump(
    pointer: *mut LuaState,
    writer: Writer,
    data: *mut c_void,
    strip: c_int,
) -> c_int {
    let lua = state(pointer);
    let function = lua.get(-1);
    let Kind::Lua(closure) = function.kind() else {
        return 1;
    };
    let chunk = astral_pluto_vm::dump(&closure.proto, strip != 0);
    unsafe { writer(pointer, chunk.as_ptr().cast(), chunk.len(), data) }
}
