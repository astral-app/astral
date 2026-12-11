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
fn long_text_is_shared_by_every_state_until_they_close() {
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

    assert_eq!(shared.holders(), 4);

    for sandbox in sandboxes {
        unsafe { astral_lua_sandbox_free(sandbox) };
    }

    assert_eq!(shared.holders(), 1);
}

#[test]
fn short_text_is_copied() {
    let shared = SharedText::new("hi");
    let sandbox = astral_lua_sandbox_new(8 << 20, 40, 5000);
    let state = unsafe { astral_lua_sandbox_state(sandbox) };
    unsafe { shared.push(state) };
    assert_eq!(read_top(state), b"hi");
    assert_eq!(shared.holders(), 1);
    unsafe { astral_lua_sandbox_free(sandbox) };
}
