use astral_lua::api::{self as lua, LuaState};
use astral_lua::host::heap::{TableSize, child_path, grouped_path, largest, snapshot_state};

const SOURCE: &[u8] = b"cache = { users = {}, names = {} }
for index = 1, 500 do
  cache.users[index] = { id = tostring(index), name = string.rep(\"x\", 40) }
end
cache.names[\"a b\"] = cache.users
cache.self = cache
setmetatable(cache, { __pairs = function() error(\"never called\") end })
";

#[test]
fn a_snapshot_finds_the_largest_tables_by_path() {
    let snapshot = unsafe {
        let state: *mut LuaState = lua::luaL_newstate();
        for (name, open) in [
            (c"_G", lua::luaopen_base as lua::CFunction),
            (c"string", lua::luaopen_string),
        ] {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, -2);
        }
        assert_eq!(
            lua::luaL_loadbufferx(
                state,
                SOURCE.as_ptr().cast(),
                SOURCE.len(),
                c"heap".as_ptr(),
                c"t".as_ptr()
            ),
            0
        );
        assert_eq!(lua::lua_pcallk(state, 0, 0, 0, 0, std::ptr::null()), 0);
        let snapshot = snapshot_state(state);
        lua::lua_close(state);
        snapshot
    };

    let tables = snapshot["tables"].as_array().unwrap();
    let paths: Vec<&str> = tables
        .iter()
        .filter_map(|table| table["path"].as_str())
        .collect();
    assert_eq!(paths[..2], ["cache.users[*]", "cache.users"], "{paths:?}");
    assert_eq!(tables[0]["count"], 500);
    let users = tables
        .iter()
        .find(|table| table["path"] == "cache.users")
        .unwrap();
    assert_eq!(users["entries"], 500);
    assert!(snapshot["heap_bytes"].as_u64().unwrap() > 40 * 500);
    let kinds = snapshot["kinds"].as_array().unwrap();
    let table_count = kinds.iter().find(|kind| kind["kind"] == "table").unwrap()["count"]
        .as_u64()
        .unwrap();
    assert!(table_count > 500);
    assert_eq!(snapshot["truncated"], false);
}

#[test]
fn paths_quote_keys_that_are_not_names() {
    assert_eq!(child_path("", "cache"), "cache");
    assert_eq!(child_path("cache", "users"), "cache.users");
    assert_eq!(child_path("cache", "a b"), "cache[\"a b\"]");
    assert_eq!(child_path("list", "[3]"), "list[3]");
    let sizes = vec![
        TableSize {
            path: "b".into(),
            entries: 1,
            bytes: 10,
            count: 1,
        },
        TableSize {
            path: "a".into(),
            entries: 9,
            bytes: 90,
            count: 1,
        },
    ];
    assert_eq!(largest(sizes, 1)[0].path, "a");
    assert_eq!(grouped_path("rows[12].tags[3]"), "rows[*].tags[*]");
    assert_eq!(grouped_path("names[\"a\"]"), "names[\"a\"]");
}
