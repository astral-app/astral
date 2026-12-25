use astral_lua::handle::Lua;
use astral_lua::sandbox::Sandbox;
use astral_lua::{origins, platform_constants};

fn with_result(source: &str, check: impl FnOnce(&mut Lua)) {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    origins::install(sandbox.lua());
    let marked = origins::mark(source);
    assert_eq!(marked.lines().count(), source.lines().count());
    let failed = sandbox
        .load_source(marked.as_bytes(), b"probe")
        .or_else(|| sandbox.call(0, 1));
    assert_eq!(
        failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
        None,
        "{marked}"
    );
    check(sandbox.lua());
}

fn with_constants(source: &str) -> Vec<u8> {
    platform_constants::source_for(source.as_bytes(), platform_constants::current()).to_vec()
}

fn offset_of_result(source: &str) -> Option<usize> {
    let mut offset = None;
    with_result(source, |lua| offset = origins::offset_of(lua, -1));

    offset
}

#[test]
fn a_table_knows_the_byte_it_was_written_at() {
    for source in [
        "return { 1 }",
        "local é = 'é' -- { not a table }\nreturn { width = 4 }",
        "local fn keep(t) return t end\nreturn keep{ width = 4 }",
        "local fn keep(t) return t end\nreturn keep({ width = 4 })",
        "local build = |x| -> { width = x }\nreturn build(2)",
    ] {
        let wanted = source
            .match_indices("{ ")
            .map(|(at, _)| at)
            .find(|at| !source[*at..].starts_with("{ not"));
        assert_eq!(offset_of_result(source), wanted, "{source}");
    }
}

#[test]
fn nested_tables_know_their_own_place() {
    let source = "return { children = { { width = 4 } } }";
    with_result(source, |lua| {
        assert_eq!(origins::offset_of(lua, -1), source.find("{ children"));
        lua.get_field(-1, "children");
        lua.raw_get_index(-1, 1);
        assert_eq!(origins::offset_of(lua, -1), source.find("{ width"));
    });
}

#[test]
fn values_without_a_place_have_none() {
    assert_eq!(offset_of_result("return 4"), None);
    assert_eq!(offset_of_result("return table.pack(1)"), None);
}

#[test]
fn code_that_does_not_parse_is_left_alone() {
    let broken = "return { width = ";
    assert_eq!(origins::mark(broken), broken);
}

#[test]
fn every_piece_of_syntax_still_compiles_when_marked() {
    for case in include_str!("../../lint/tests/syntax/accepted.pluto").split("=====\n") {
        let marked = origins::mark(case);
        let mut sandbox = Sandbox::new(64 << 20, 40, 5000);
        let failed = sandbox.load_source(marked.as_bytes(), b"probe");
        assert_eq!(
            failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
            None,
            "{marked}"
        );
    }
}

#[test]
fn every_addon_still_compiles_when_marked() {
    let addons = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/addons/plugins");
    let mut marked_addons = 0;

    for entry in std::fs::read_dir(addons).expect("the addons").flatten() {
        let Ok(source) = std::fs::read_to_string(entry.path().join("main.lua")) else {
            continue;
        };

        let marked = origins::mark(&source);
        marked_addons += usize::from(marked != source);
        let mut sandbox = Sandbox::new(64 << 20, 40, 5000);
        let failed = sandbox.load_source(&with_constants(&marked), b"probe");
        assert_eq!(
            failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
            None,
            "{}",
            entry.path().display()
        );
    }

    assert!(marked_addons > 50, "{marked_addons}");
}

#[test]
fn a_record_stays_a_plain_constructor() {
    let source = "record Point { x: number, at: ?table }\nlocal p = Point { x = 1, at = { 2 } }\nreturn f { p }";
    let marked = origins::mark(source);

    assert!(
        marked.contains("Point { x = 1, at = __astral_origin("),
        "{marked}"
    );
    assert!(marked.contains("f (__astral_origin("), "{marked}");
}
