use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::ZlibEncoder;

const LIBRARY: &str = "../../packages/sdk/library/astral.lua";
const INTERNAL: &str = "../../packages/addons/internal";
const BYTECODE: &str = "luac";

fn main() {
    println!("cargo::rerun-if-changed={LIBRARY}");
    println!("cargo::rerun-if-changed=build.rs");

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("an output folder"));
    let library = fs::read(LIBRARY).expect("the SDK library");
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&library).expect("the compressed library");
    fs::write(
        out.join("astral.lua.z"),
        encoder.finish().expect("the compressed library"),
    )
    .expect("the compressed library");
    fs::write(out.join("internal_bytecode.rs"), internal_bytecode())
        .expect("the internal addons' bytecode");
}

fn sorted_entries(folder: &Path) -> Vec<PathBuf> {
    println!("cargo::rerun-if-changed={}", folder.display());

    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .expect("a readable addon folder")
        .map(|entry| entry.expect("a readable addon folder").path())
        .collect();
    entries.sort();
    entries
}

fn is_bytecode(file: &Path) -> bool {
    file.extension()
        .is_some_and(|extension| extension == BYTECODE)
}

fn internal_bytecode() -> String {
    let root = fs::canonicalize(INTERNAL).expect("the internal addons");

    let addons: String = sorted_entries(&root)
        .iter()
        .filter(|addon| addon.is_dir())
        .map(|addon| {
            let files: String = sorted_entries(addon)
                .iter()
                .filter(|file| is_bytecode(file))
                .map(|file| {
                    let name = file.file_name().expect("a file name").to_string_lossy();
                    format!("({name:?}, include_bytes!({file:?})),")
                })
                .collect();
            let name = addon.file_name().expect("a folder name").to_string_lossy();

            format!("({name:?}, &[{files}]),")
        })
        .collect();

    format!("&[{addons}]")
}
