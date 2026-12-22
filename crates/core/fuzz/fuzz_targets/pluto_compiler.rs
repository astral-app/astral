#![no_main]

use std::ffi::{c_int, c_void};

use astral_core::lua::api as lua;
use astral_core::lua::fn_keyword;
use libfuzzer_sys::fuzz_target;

const CHUNK: &std::ffi::CStr = c"=fuzz";
const INCLUDE: &[u8] = b"include";
const ALIAS: &[u8] = b"alias";

unsafe extern "C" fn collect(
    _: *mut lua::LuaState,
    chunk: *const c_void,
    length: usize,
    data: *mut c_void,
) -> c_int {
    if length > 0 {
        let bytecode = unsafe { &mut *data.cast::<Vec<u8>>() };
        bytecode.extend_from_slice(unsafe { std::slice::from_raw_parts(chunk.cast(), length) });
    }

    0
}

fn compile_with_c(source: &[u8]) -> Option<Vec<u8>> {
    let state = unsafe { lua::luaL_newstate() };
    if state.is_null() {
        return None;
    }
    let status = unsafe {
        lua::luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            CHUNK.as_ptr(),
            c"t".as_ptr(),
        )
    };
    let mut bytecode = Vec::new();
    if status == lua::OK {
        unsafe { lua::lua_dump(state, collect, (&mut bytecode as *mut Vec<u8>).cast(), 0) };
    }
    unsafe { lua::lua_close(state) };
    (status == lua::OK).then_some(bytecode)
}

fn contains(source: &[u8], word: &[u8]) -> bool {
    source.windows(word.len()).any(|window| window == word)
}

fuzz_target!(|source: &[u8]| {
    if contains(source, INCLUDE) {
        return;
    }
    let rust = astral_pluto::compile(&fn_keyword::desugar(source), "=fuzz");
    if let Ok(bytecode) = &rust {
        assert_eq!(
            astral_pluto::verify(bytecode),
            Ok(()),
            "Rust output failed verification"
        );
    }
    if contains(source, ALIAS) {
        return;
    }
    let Some(expected) = compile_with_c(source) else {
        return;
    };
    assert_eq!(
        astral_pluto::verify(&expected),
        Ok(()),
        "C output failed verification"
    );
    match rust {
        Ok(actual) => assert!(actual == expected, "Rust and C bytecode differ"),
        Err(error) => panic!("C compiled what Rust rejected: {error}"),
    }
});
