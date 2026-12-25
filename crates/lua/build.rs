use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::ZlibEncoder;

const LIBRARY: &str = "../../packages/sdk/library/astral.lua";
const INTERNAL: &str = "../../packages/addons/internal";

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .expect("the internal plugins")
        .map(|entry| entry.expect("an internal plugin").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();

    names
}

fn compiled_internal_plugins() -> String {
    let folder = Path::new(INTERNAL);
    let mut table = String::from("&[");

    for plugin in names_in(folder)
        .iter()
        .filter(|name| folder.join(name).is_dir())
    {
        println!("cargo::rerun-if-changed={INTERNAL}/{plugin}");
        table.push_str(&format!("(\"astral.{plugin}\", &["));

        for file in names_in(&folder.join(plugin))
            .iter()
            .filter(|name| name.ends_with(".luac"))
        {
            table.push_str(&format!(
                "(\"{file}\", include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{INTERNAL}/{plugin}/{file}\"))),"
            ));
        }

        table.push_str("]),");
    }

    table.push(']');

    table
}

fn main() {
    println!("cargo::rerun-if-changed={LIBRARY}");
    println!("cargo::rerun-if-changed=build.rs");

    println!("cargo::rerun-if-changed={INTERNAL}");

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("an output folder"));
    let library = fs::read(LIBRARY).expect("the SDK library");
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&library).expect("the compressed library");
    fs::write(
        out.join("astral.lua.z"),
        encoder.finish().expect("the compressed library"),
    )
    .expect("the compressed library");
    fs::write(
        out.join("internal_bytecode.rs"),
        compiled_internal_plugins(),
    )
    .expect("the compiled internal plugins");
}
