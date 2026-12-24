use astral_lua::api::Mode;
use astral_lua::handle::OwnedLua;
use astral_lua::host::heap::{TableSize, child_path, grouped_path, largest, snapshot_state};
use astral_lua::libraries;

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
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);
    assert!(lua.load(SOURCE, "heap", Mode::Text));
    assert!(lua.pcall(0, 0));
    let snapshot = snapshot_state(&mut lua);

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
