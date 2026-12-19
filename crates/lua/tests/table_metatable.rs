const CHURN: &[u8] = br#"
local function fill()
    local out = {}
    for i = 1, 40 do out[i] = "a" end
end
for round = 1, 3000 do
    fill()
    local text = tostring(round)
end
local list = {}
list:insert("kept")
return list[1]
"#;

fn run_in_sandbox(source: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let sandbox = astral_lua::sandbox::astral_lua_sandbox_new(64 << 20, 100_000, 1_000);
    let sandbox_ref = unsafe { &mut *sandbox };
    let loaded = unsafe { sandbox_ref.load(source, b"=churn\0", b"t\0") };
    let called = unsafe { sandbox_ref.call(0, 1) };
    unsafe { astral_lua::sandbox::astral_lua_sandbox_free(sandbox) };
    (loaded, called)
}

#[test]
fn table_metatable_survives_collection() {
    assert_eq!(run_in_sandbox(CHURN), (None, None));
}
