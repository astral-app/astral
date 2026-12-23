use astral_lua::api as lua;

use astral_lua::sandbox::{
    astral_lua_sandbox_free, astral_lua_sandbox_new, astral_lua_sandbox_state,
};

use astral_lua::shared_text::SharedText;

fn read_top(state: *mut lua::LuaState) -> Vec<u8> {
    let mut length = 0;
    let pointer = unsafe { lua::lua_tolstring(state, -1, &raw mut length) };
    unsafe { core::slice::from_raw_parts(pointer.cast::<u8>(), length) }.to_vec()
}

#[test]
fn every_state_reads_the_same_text() {
    let content = "a message long enough to skip Lua's short string table: ".repeat(4);
    let shared = SharedText::new(&content);
    let sandboxes: Vec<_> = (0..3)
        .map(|_| astral_lua_sandbox_new(8 << 20, 40, 5000))
        .collect();

    for sandbox in &sandboxes {
        let state = unsafe { astral_lua_sandbox_state(*sandbox) };
        unsafe { shared.push(state) };
        assert_eq!(read_top(state), content.as_bytes());
    }

    for sandbox in sandboxes {
        unsafe { astral_lua_sandbox_free(sandbox) };
    }
}

const GC_COLLECT: core::ffi::c_int = 2;

fn memory(sandbox: *const astral_lua::sandbox::Sandbox) -> usize {
    unsafe { astral_lua::sandbox::astral_lua_sandbox_memory(sandbox) }
}

#[test]
fn text_counts_against_the_sandbox_until_collected() {
    let sandbox = astral_lua_sandbox_new(8 << 20, 40, 5000);
    let state = unsafe { astral_lua_sandbox_state(sandbox) };
    let before = memory(sandbox);

    unsafe { lua::push_bytes(state, &vec![b'x'; 1 << 20]) };
    assert_eq!(read_top(state).len(), 1 << 20);
    assert!(memory(sandbox) >= before + (1 << 20));

    unsafe { lua::lua_settop(state, 0) };
    unsafe { lua::lua_gc(state, GC_COLLECT) };
    assert!(memory(sandbox) < before + (1 << 10));
    unsafe { astral_lua_sandbox_free(sandbox) };
}
