use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::ZlibEncoder;

const ENGLISH: &str = "en-US";
const REVIEW: &str = "review";
const SEPARATOR: &str = "\0";

fn messages(path: &Path) -> toml::Table {
    fs::read_to_string(path)
        .expect("a language file")
        .parse()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn compress(parts: &[&str], target: &Path) {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(parts.join(SEPARATOR).as_bytes())
        .expect("compressed text");
    fs::write(target, encoder.finish().expect("compressed text")).expect("a table");
}

fn main() {
    let folder = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("a crate")).join("i18n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("an output folder"));
    println!("cargo::rerun-if-changed=i18n");
    println!("cargo::rerun-if-changed=build.rs");

    let mut locales: Vec<String> = fs::read_dir(&folder)
        .expect("the language folder")
        .filter_map(|entry| {
            let path = entry.expect("a language file").path();
            let toml = path.extension()? == "toml";
            toml.then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .filter(|name| name != REVIEW)
        .collect();
    locales.sort_unstable();

    let english = messages(&folder.join(format!("{ENGLISH}.toml")));
    let mut keys: Vec<&str> = english.keys().map(String::as_str).collect();
    keys.sort_unstable();
    compress(&keys, &out.join("keys.bin"));

    let mut listed = String::new();

    for locale in &locales {
        let table = messages(&folder.join(format!("{locale}.toml")));
        let texts: Vec<&str> = keys
            .iter()
            .map(|key| table.get(*key).and_then(toml::Value::as_str).unwrap_or(""))
            .collect();
        compress(&texts, &out.join(format!("{locale}.bin")));
        listed.push_str(&format!(
            "    ({locale:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{locale}.bin\"))),\n"
        ));
    }

    let source = format!(
        "const KEYS: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/keys.bin\"));\n\
         const LOCALES: [(&str, &[u8]); {}] = [\n{listed}];\n",
        locales.len()
    );
    fs::write(out.join("locales.rs"), source).expect("the language list");
}
