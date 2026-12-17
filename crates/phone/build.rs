use std::fmt::Write;
use std::path::{Path, PathBuf};

const TABLE: &str = "../../apps/web/src/playground/discord-data/emoji.toml";

fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

fn main() {
    println!("cargo:rerun-if-changed={TABLE}");
    println!("cargo:rerun-if-changed=build.rs");

    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("a manifest"));
    let table = std::fs::read_to_string(root.join(TABLE)).expect("the emoji table");
    let mut lines = String::new();

    for line in table.lines() {
        if line.starts_with("surrogates") {
            let _ = write!(lines, "\n{}", quoted(line).next().unwrap_or_default());
        } else if line.starts_with("names") {
            for name in quoted(line) {
                let _ = write!(lines, " {name}");
            }
        }
    }

    let out = std::env::var_os("OUT_DIR").expect("an output folder");
    std::fs::write(Path::new(&out).join("emoji.txt"), lines.trim_start()).expect("the names");
}
