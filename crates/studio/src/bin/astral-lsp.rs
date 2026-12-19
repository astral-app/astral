use std::ffi::{CStr, c_char, c_int, c_void};
use std::io::BufReader;
use std::ptr;

type State = *mut c_void;

const LUA_OK: c_int = 0;
const CHUNK_NAME: &CStr = c"=main.lua";
const TEXT_MODE: &CStr = c"t";

#[link(name = "c++", kind = "static")]
unsafe extern "C" {}

#[link(name = "c++abi", kind = "static")]
unsafe extern "C" {}

#[link(name = "unwind", kind = "static")]
unsafe extern "C" {}

#[link(name = "wasi-emulated-signal", kind = "static")]
unsafe extern "C" {}

#[link(name = "wasi-emulated-process-clocks", kind = "static")]
unsafe extern "C" {}

#[link(name = "pluto", kind = "static")]
unsafe extern "C-unwind" {
    fn luaL_newstate() -> State;
    fn lua_close(state: State);
    #[link_name = "luaL_loadbufferx"]
    fn pluto_loadbufferx(
        state: State,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_tolstring(state: State, index: c_int, length: *mut usize) -> *const c_char;
}

#[allow(non_snake_case)]
unsafe fn luaL_loadbufferx(
    state: State,
    buffer: *const c_char,
    size: usize,
    name: *const c_char,
    mode: *const c_char,
) -> c_int {
    let source = unsafe { core::slice::from_raw_parts(buffer.cast::<u8>(), size) };
    let desugared = astral_lua::fn_keyword::desugar(source);

    unsafe {
        pluto_loadbufferx(
            state,
            desugared.as_ptr().cast(),
            desugared.len(),
            name,
            mode,
        )
    }
}

fn compile_error(source: &str) -> Option<String> {
    unsafe {
        let state = luaL_newstate();

        if state.is_null() {
            return None;
        }

        let status = luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            CHUNK_NAME.as_ptr(),
            TEXT_MODE.as_ptr(),
        );
        let error = (status != LUA_OK).then(|| {
            let text = lua_tolstring(state, -1, ptr::null_mut());

            if text.is_null() {
                return "syntax error".to_owned();
            }

            astral_lua::fn_keyword::restore_message(
                &CStr::from_ptr(text).to_string_lossy(),
                source.as_bytes(),
            )
        });
        lua_close(state);

        error
    }
}

fn main() {
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();
    astral_lsp::serve(
        compile_error,
        env!("CARGO_PKG_VERSION"),
        &mut input,
        &mut output,
    );
}
