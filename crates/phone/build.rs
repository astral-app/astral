use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const DATA: &str = "../../apps/web/src/playground/discord-data";

fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

fn table(root: &Path, name: &str) -> String {
    let path = root.join(DATA).join(name);
    println!("cargo:rerun-if-changed={}", path.display());

    std::fs::read_to_string(&path).expect("a data table")
}

fn emoji(table: &str) -> (String, String) {
    let mut names = String::new();
    let mut shelves = String::new();
    let mut shown = "";
    let mut name = "";

    for line in table.lines() {
        if line.starts_with("surrogates") {
            shown = quoted(line).next().unwrap_or_default();
            let _ = write!(names, "\n{shown}");
        } else if line.starts_with("names") {
            name = quoted(line).next().unwrap_or_default();

            for name in quoted(line) {
                let _ = write!(names, " {name}");
            }
        } else if line.starts_with("category") {
            let category = quoted(line).next().unwrap_or_default();
            let _ = writeln!(shelves, "{category} {shown} {name}");
        }
    }

    (names.trim_start().to_owned(), shelves)
}

fn stickers(table: &str) -> String {
    let mut lines = String::new();
    let mut id = "";
    let mut name = "";

    for line in table.lines() {
        let value = || quoted(line).next().unwrap_or_default();

        if line.starts_with("id") {
            id = value();
        } else if line.starts_with("name") {
            name = value();
        } else if line.starts_with("cover") {
            let _ = writeln!(lines, "pack\t{id}\t{name}\t{}", value());
        } else if let Some(format) = line.strip_prefix("format = ") {
            let _ = writeln!(lines, "sticker\t{id}\t{name}\t{format}");
        }
    }

    lines
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("a manifest"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("an output folder"));
    let (names, shelves) = emoji(&table(&root, "emoji.toml"));

    std::fs::write(out.join("emoji.txt"), names).expect("the names");
    std::fs::write(out.join("shelves.txt"), shelves).expect("the shelves");
    std::fs::write(
        out.join("stickers.txt"),
        stickers(&table(&root, "stickers.toml")),
    )
    .expect("the stickers");
}
