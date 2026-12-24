use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use astral_lua::handle::{Lua, OwnedLua};
use astral_lua::plugins::bytecode_cache::{configure, file_for, load_source};

const SOURCE: &[u8] = b"return 40 + 2";
const NAME: &str = "=astral.bytecode-test";

fn state_folder() -> PathBuf {
    let root = std::env::temp_dir().join(format!("astral-bytecode-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn written(path: &Path) -> bool {
    (0..300).any(|_| {
        if path.exists() {
            return true;
        }

        std::thread::sleep(Duration::from_millis(10));
        false
    })
}

fn run(lua: &mut Lua) -> Option<i64> {
    assert!(load_source(lua, SOURCE, NAME));
    assert!(lua.pcall(0, 1));
    let result = lua.integer(-1);
    lua.pop(1);
    result
}

#[test]
fn compiled_chunks_come_back_from_the_cache_and_survive_corruption() {
    configure(&state_folder());
    let mut lua = OwnedLua::new();
    let file = file_for(SOURCE, NAME).expect("configured");

    assert_eq!(run(&mut lua), Some(42));
    assert!(written(&file));
    assert_eq!(&fs::read(&file).unwrap()[..4], b"\x1bLua");
    assert_eq!(run(&mut lua), Some(42));

    fs::write(&file, b"\x1bLua not bytecode").unwrap();
    assert_eq!(run(&mut lua), Some(42));
    assert!(written(&file));
    assert_eq!(&fs::read(&file).unwrap()[..4], b"\x1bLua");
    assert_ne!(fs::read(&file).unwrap(), b"\x1bLua not bytecode");
}

#[test]
fn the_key_follows_the_chunk_name_and_source() {
    configure(&state_folder());
    let first = file_for(SOURCE, NAME);

    assert_ne!(first, file_for(b"return 1", NAME));
    assert_ne!(first, file_for(SOURCE, "=astral.other"));
}

#[test]
fn an_included_file_is_read_again_after_it_changed() {
    let addon = std::env::temp_dir().join(format!("astral-included-{}", std::process::id()));
    fs::create_dir_all(&addon).unwrap();
    configure(&state_folder());
    let mut lua = OwnedLua::new();

    let mut answer = |included: &str| {
        fs::write(addon.join("part.lua"), included).unwrap();

        astral_lua::compiler::from_folder(&addon, || {
            assert!(load_source(
                &mut lua,
                b"$include \"part.lua\" return answer()",
                NAME
            ));
        });
        assert!(lua.pcall(0, 1));
        let result = lua.integer(-1);
        lua.pop(1);
        result
    };

    assert_eq!(answer("local fn answer() return 1 end"), Some(1));
    assert_eq!(answer("local fn answer() return 2 end"), Some(2));
    fs::remove_dir_all(&addon).unwrap();
}
