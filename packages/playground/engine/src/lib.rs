use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

type State = *mut c_void;
type OpenLibrary = unsafe extern "C-unwind" fn(State) -> c_int;
type Hook = unsafe extern "C-unwind" fn(State, *mut c_void);

const LUA_OK: c_int = 0;
const LUA_MASKCOUNT: c_int = 1 << 3;
const INSTRUCTION_BUDGET: c_int = 50_000_000;
const RUNAWAY: &CStr = c"stopped after 50000000 instructions; does the plugin loop forever?";
const CHUNK_NAME: &CStr = c"=playground";
const TEXT_MODE: &CStr = c"t";

unsafe extern "C-unwind" {
    fn luaL_newstate() -> State;
    fn lua_close(state: State);
    fn luaL_requiref(state: State, name: *const c_char, open: OpenLibrary, global: c_int);
    fn lua_settop(state: State, index: c_int);
    fn lua_sethook(state: State, hook: Hook, mask: c_int, count: c_int);
    fn luaL_loadbufferx(
        state: State,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_pushstring(state: State, text: *const c_char) -> *const c_char;
    fn lua_pcallk(
        state: State,
        arguments: c_int,
        results: c_int,
        handler: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    fn lua_tolstring(state: State, index: c_int, length: *mut usize) -> *const c_char;
    fn lua_error(state: State) -> c_int;
    fn luaopen_base(state: State) -> c_int;
    fn luaopen_table(state: State) -> c_int;
    fn luaopen_string(state: State) -> c_int;
    fn luaopen_math(state: State) -> c_int;
    fn luaopen_utf8(state: State) -> c_int;
    fn luaopen_coroutine(state: State) -> c_int;
    fn luaopen_base64(state: State) -> c_int;
    fn luaopen_base32(state: State) -> c_int;
    fn luaopen_crypto(state: State) -> c_int;
    fn luaopen_url(state: State) -> c_int;
    fn luaopen_xml(state: State) -> c_int;
    fn luaopen_bigint(state: State) -> c_int;
    fn luaopen_buffer(state: State) -> c_int;
}

const LIBRARIES: [(&CStr, OpenLibrary); 13] = [
    (c"_G", luaopen_base),
    (c"table", luaopen_table),
    (c"string", luaopen_string),
    (c"math", luaopen_math),
    (c"utf8", luaopen_utf8),
    (c"coroutine", luaopen_coroutine),
    (c"base64", luaopen_base64),
    (c"base32", luaopen_base32),
    (c"crypto", luaopen_crypto),
    (c"url", luaopen_url),
    (c"xml", luaopen_xml),
    (c"bigint", luaopen_bigint),
    (c"buffer", luaopen_buffer),
];

static mut REPLY: Option<CString> = None;

unsafe extern "C-unwind" fn stop_runaway(state: State, _: *mut c_void) {
    unsafe {
        lua_pushstring(state, RUNAWAY.as_ptr());
        lua_error(state);
    }
}

fn escape(message: &str) -> String {
    message.chars().fold(
        String::with_capacity(message.len()),
        |mut escaped, character| {
            match character {
                '"' => escaped.push_str("\\\""),
                '\\' => escaped.push_str("\\\\"),
                '\n' => escaped.push_str("\\n"),
                _ => escaped.push(character),
            }
            escaped
        },
    )
}

unsafe fn top_text(state: State) -> Option<String> {
    let text = unsafe { lua_tolstring(state, -1, ptr::null_mut()) };
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

unsafe fn error_reply(state: State) -> String {
    let message = unsafe { top_text(state) }.unwrap_or_else(|| "unknown error".to_owned());
    format!("{{\"error\":\"{}\"}}", escape(&message))
}

unsafe fn run(state: State, harness: &CStr, source: *const c_char) -> String {
    unsafe {
        for (name, open) in LIBRARIES {
            luaL_requiref(state, name.as_ptr(), open, 1);
            lua_settop(state, -2);
        }
        lua_sethook(state, stop_runaway, LUA_MASKCOUNT, INSTRUCTION_BUDGET);
        let bytes = harness.to_bytes();
        if luaL_loadbufferx(
            state,
            harness.as_ptr(),
            bytes.len(),
            CHUNK_NAME.as_ptr(),
            TEXT_MODE.as_ptr(),
        ) != LUA_OK
        {
            return error_reply(state);
        }
        lua_pushstring(state, source);
        if lua_pcallk(state, 1, 1, 0, 0, ptr::null()) != LUA_OK {
            return error_reply(state);
        }
        top_text(state).unwrap_or_else(|| "{}".to_owned())
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_run(
    harness: *const c_char,
    source: *const c_char,
) -> *const c_char {
    let reply = unsafe {
        let state = luaL_newstate();
        if state.is_null() {
            "{\"error\":\"out of memory\"}".to_owned()
        } else {
            let reply = run(state, CStr::from_ptr(harness), source);
            lua_close(state);
            reply
        }
    };
    let reply = CString::new(reply.replace('\0', "")).unwrap_or_default();
    let pointer = reply.as_ptr();
    unsafe { *ptr::addr_of_mut!(REPLY) = Some(reply) };
    pointer
}

#[unsafe(no_mangle)]
extern "C" fn playground_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_free(pointer: *mut u8, size: usize) {
    unsafe { drop(Vec::from_raw_parts(pointer, 0, size)) };
}
