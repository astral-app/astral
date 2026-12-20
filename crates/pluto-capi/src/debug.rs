use core::ffi::{c_char, c_int, c_void};
use std::ffi::CStr;
use std::rc::Rc;

use astral_pluto_vm::Kind;
use astral_pluto_vm::{Error, HookEvent, HookMask, Value};

use crate::Hook;
use crate::state::{FrameKind, LuaState, state};

const ID_SIZE: usize = 60;
const MASKLINE: c_int = 1 << 2;
const MASKCOUNT: c_int = 1 << 3;
const HOOKLINE: c_int = 2;
const HOOKCOUNT: c_int = 3;
const C_LEVEL: usize = usize::MAX;
const ELLIPSIS: &[u8] = b"...";

#[repr(C)]
pub struct DebugRecord {
    event: c_int,
    name: *const c_char,
    namewhat: *const c_char,
    what: *const c_char,
    source: *const c_char,
    srclen: usize,
    currentline: c_int,
    linedefined: c_int,
    lastlinedefined: c_int,
    nups: u8,
    nparams: u8,
    isvararg: c_char,
    extraargs: u8,
    istailcall: c_char,
    ftransfer: c_int,
    ntransfer: c_int,
    short_src: [c_char; ID_SIZE],
    i_ci: *mut c_void,
}

fn record<'a>(pointer: *mut c_void) -> Option<&'a mut DebugRecord> {
    unsafe { pointer.cast::<DebugRecord>().as_mut() }
}

fn level_pointer(level: usize) -> *mut c_void {
    (level + 1) as *mut c_void
}

fn level_of(record: &DebugRecord) -> Option<usize> {
    (record.i_ci as usize).checked_sub(1)
}

fn short_source(source: &[u8]) -> [c_char; ID_SIZE] {
    let mut out = [0; ID_SIZE];
    let room = ID_SIZE - 1;
    let text: Vec<u8> = match source.first() {
        Some(b'=') | Some(b'@') => {
            let body = &source[1..];
            if body.len() <= room || source[0] == b'=' {
                body[..body.len().min(room)].to_vec()
            } else {
                let keep = room - ELLIPSIS.len();
                [ELLIPSIS, &body[body.len() - keep..]].concat()
            }
        }
        _ => {
            let line = source
                .split(|byte| *byte == b'\n')
                .next()
                .unwrap_or_default();
            let budget = room - b"[string \"\"]".len() - ELLIPSIS.len();
            let cut = line.len() > budget || line.len() < source.len();
            let shown = &line[..line.len().min(budget)];
            let tail: &[u8] = if cut { ELLIPSIS } else { b"" };
            [b"[string \"", shown, tail, b"\"]"].concat()
        }
    };

    for (slot, byte) in out.iter_mut().zip(text.iter().take(room)) {
        *slot = *byte as c_char;
    }
    out
}

fn fill_c_record(record: &mut DebugRecord) {
    record.what = c"C".as_ptr();
    record.source = c"=[C]".as_ptr();
    record.srclen = 4;
    record.short_src = short_source(b"=[C]");
    record.currentline = -1;
    record.linedefined = -1;
    record.lastlinedefined = -1;
    record.isvararg = 1;
}

fn fill_lua_record(lua: &mut LuaState, record: &mut DebugRecord, level: usize) -> bool {
    let Some(info) = lua.vm().frame_info(level) else {
        return false;
    };
    record.source = lua.c_string(&info.source);
    record.srclen = info.source.len();
    record.short_src = short_source(&info.source);
    record.what = if info.is_main { c"main" } else { c"Lua" }.as_ptr();
    record.currentline = info.current_line;
    record.linedefined = info.line_defined;
    record.lastlinedefined = -1;
    record.nups = info.upvalues.min(u8::MAX as usize) as u8;
    record.nparams = info.params.min(u8::MAX as usize) as u8;
    record.isvararg = c_char::from(info.is_vararg);
    true
}

fn fill_function_record(lua: &mut LuaState, record: &mut DebugRecord, function: &Value) {
    match function.kind() {
        Kind::Lua(closure) => {
            let proto = &closure.proto;
            record.source = lua.c_string(&proto.source);
            record.srclen = proto.source.len();
            record.short_src = short_source(&proto.source);
            record.what = if proto.line_defined == 0 {
                c"main"
            } else {
                c"Lua"
            }
            .as_ptr();
            record.currentline = -1;
            record.linedefined = proto.line_defined;
            record.lastlinedefined = -1;
            record.nups = closure.upvalues.len().min(u8::MAX as usize) as u8;
            record.nparams = proto.params.min(u8::MAX as usize) as u8;
        }
        _ => fill_c_record(record),
    }
}

unsafe fn run_hook(pointer: *mut LuaState, hook: Hook, event: HookEvent) -> Result<(), Error> {
    let mut record: DebugRecord = unsafe { core::mem::zeroed() };
    match event {
        HookEvent::Count => record.event = HOOKCOUNT,
        HookEvent::Line(line) => {
            record.event = HOOKLINE;
            record.currentline = line;
        }
    }
    record.i_ci = level_pointer(0);
    state(pointer).pending = None;
    let lua = state(pointer);
    let base = lua.stack.len();
    lua.frames.push(crate::state::Frame {
        base,
        upvalues: None,
        kind: FrameKind::Hook,
    });
    unsafe { hook(pointer, (&raw mut record).cast::<c_void>()) };
    let lua = state(pointer);
    lua.frames.pop();
    lua.stack.truncate(base);
    match lua.pending.take() {
        Some(error) => Err(Error::Runtime(error)),
        None => Ok(()),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_sethook(
    pointer: *mut LuaState,
    hook: Option<Hook>,
    mask: c_int,
    count: c_int,
) {
    let lua = state(pointer);
    let Some(hook) = hook.filter(|_| mask != 0) else {
        lua.vm().set_hook(None, HookMask::default());
        return;
    };
    let mask = HookMask {
        count: if mask & MASKCOUNT != 0 {
            u32::try_from(count).unwrap_or(0)
        } else {
            0
        },
        lines: mask & MASKLINE != 0,
    };
    lua.vm().set_hook(
        Some(Rc::new(move |_, event| unsafe {
            run_hook(pointer, hook, event)
        })),
        mask,
    );
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getstack(
    pointer: *mut LuaState,
    level: c_int,
    raw: *mut c_void,
) -> c_int {
    let lua = state(pointer);
    let (Ok(level), Some(record)) = (usize::try_from(level), record(raw)) else {
        return 0;
    };
    let in_c_function = lua.frame_kind() == FrameKind::Function;
    let lua_level = match (in_c_function, level) {
        (true, 0) => {
            record.i_ci = C_LEVEL as *mut c_void;
            return 1;
        }
        (true, level) => level - 1,
        (false, level) => level,
    };

    if lua_level < lua.vm().frame_count() {
        record.i_ci = level_pointer(lua_level);
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getinfo(
    pointer: *mut LuaState,
    what: *const c_char,
    raw: *mut c_void,
) -> c_int {
    let lua = state(pointer);
    let Some(record) = record(raw) else {
        return 0;
    };
    let options = unsafe { CStr::from_ptr(what) }.to_bytes();
    record.name = core::ptr::null();
    record.namewhat = c"".as_ptr();
    record.istailcall = 0;

    let function = if options.first() == Some(&b'>') {
        let function = lua.pop();
        fill_function_record(lua, record, &function);
        function
    } else if record.i_ci as usize == C_LEVEL {
        fill_c_record(record);
        Value::Nil
    } else {
        let Some(level) = level_of(record) else {
            return 0;
        };
        if !fill_lua_record(lua, record, level) {
            return 0;
        }
        lua.vm().frame_function(level).unwrap_or_default()
    };

    if options.contains(&b'f') {
        lua.push(function);
    }
    if options.contains(&b'L') {
        lua.push(Value::Nil);
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getlocal(
    pointer: *mut LuaState,
    raw: *const c_void,
    number: c_int,
) -> *const c_char {
    let lua = state(pointer);
    let Some(record) = record(raw.cast_mut()) else {
        return core::ptr::null();
    };
    let (Some(level), Ok(number)) = (level_of(record), usize::try_from(number)) else {
        return core::ptr::null();
    };
    if level == C_LEVEL - 1 || number == 0 {
        return core::ptr::null();
    }
    match lua.vm().frame_local(level, number) {
        Some((name, value)) => {
            let name = lua.c_string(&name);
            lua.push(value);
            name
        }
        None => core::ptr::null(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_getupvalue(
    pointer: *mut LuaState,
    function: c_int,
    number: c_int,
) -> *const c_char {
    let lua = state(pointer);
    let function = lua.get(function);
    let Kind::Lua(closure) = function.kind() else {
        return core::ptr::null();
    };
    let Some((name, value)) = lua
        .vm()
        .upvalue(&closure, usize::try_from(number).unwrap_or(0))
    else {
        return core::ptr::null();
    };
    let name = lua.c_string(&name);
    lua.push(value);
    name
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_setupvalue(
    pointer: *mut LuaState,
    function: c_int,
    number: c_int,
) -> *const c_char {
    let lua = state(pointer);
    let function = lua.get(function);
    let Kind::Lua(closure) = function.kind() else {
        return core::ptr::null();
    };
    let number = usize::try_from(number).unwrap_or(0);
    let Some((name, _)) = lua.vm().upvalue(&closure, number) else {
        return core::ptr::null();
    };
    let value = lua.pop();
    lua.vm().set_upvalue(&closure, number, value);
    lua.c_string(&name)
}
