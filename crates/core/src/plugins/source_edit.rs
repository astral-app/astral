use std::path::{Path, PathBuf};

pub const MAX_SOURCE_BYTES: usize = 512 * 1024;
const DEFAULT_MAIN: &str = "main.lua";

pub fn main_path(directory: &Path) -> Option<PathBuf> {
    let manifest: toml::Table = std::fs::read_to_string(directory.join("manifest.toml"))
        .ok()?
        .parse()
        .ok()?;
    let main = manifest
        .get("main")
        .and_then(toml::Value::as_str)
        .unwrap_or(DEFAULT_MAIN);

    if main.contains('/') || main.contains("..") || !main.ends_with(".lua") {
        return None;
    }

    Some(directory.join(main))
}

pub fn read_main(directory: &Path) -> Option<String> {
    std::fs::read_to_string(main_path(directory)?).ok()
}

pub fn save_main(directory: &Path, source: &str) -> Result<(), String> {
    let path = main_path(directory)
        .ok_or_else(|| format!("Failed to find the main file of {}", directory.display()))?;

    if source.len() > MAX_SOURCE_BYTES {
        return Err(format!(
            "{} is over {MAX_SOURCE_BYTES} bytes",
            path.display()
        ));
    }

    std::fs::write(&path, source)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    let _ = std::fs::remove_file(path.with_extension("luac"));
    let _ = std::fs::remove_file(directory.join("signature"));

    Ok(())
}
