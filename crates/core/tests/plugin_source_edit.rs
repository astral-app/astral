use astral_core::plugins::source_edit::{MAX_SOURCE_BYTES, main_path, read_main, save_main};

struct Folder(std::path::PathBuf);

impl Folder {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn plugin(name: &str, manifest: &str) -> Folder {
    let directory =
        Folder(std::env::temp_dir().join(format!("astral-source-{name}-{}", std::process::id())));
    std::fs::create_dir_all(directory.path()).expect("directory");
    std::fs::write(directory.path().join("manifest.toml"), manifest).expect("manifest");
    std::fs::write(directory.path().join("main.lua"), "return 1").expect("main");
    std::fs::write(directory.path().join("main.luac"), "compiled").expect("compiled");
    std::fs::write(directory.path().join("signature"), "signed").expect("signature");
    directory
}

#[test]
fn saving_the_main_file_drops_the_compiled_copy_and_the_signature() {
    let directory = plugin("saved", "id = \"astral.example\"\n");

    assert_eq!(read_main(directory.path()).as_deref(), Some("return 1"));
    save_main(directory.path(), "return 2").expect("saved");

    assert_eq!(read_main(directory.path()).as_deref(), Some("return 2"));
    assert!(!directory.path().join("main.luac").exists());
    assert!(!directory.path().join("signature").exists());
}

#[test]
fn refuses_main_files_outside_the_plugin_and_oversized_sources() {
    let escaping = plugin("escaping", "main = \"../other.lua\"\n");
    assert!(main_path(escaping.path()).is_none());
    assert!(save_main(escaping.path(), "return 2").is_err());

    let directory = plugin("init", "main = \"init.lua\"\n");
    assert!(main_path(directory.path()).is_some_and(|path| path.ends_with("init.lua")));
    assert!(save_main(directory.path(), &"-".repeat(MAX_SOURCE_BYTES + 1)).is_err());
    assert!(directory.path().join("signature").exists());
}
