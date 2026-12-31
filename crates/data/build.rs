use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use astral_supply::repository;
use flate2::Compression;
use flate2::write::ZlibEncoder;

fn compress(text: &str, target: &Path) {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(text.as_bytes()).expect("compressed text");
    fs::write(target, encoder.finish().expect("compressed text")).expect("a compressed file");
}

fn internal_addons() -> String {
    let addons: String = repository::internal_addon_files()
        .into_iter()
        .map(|(name, files)| {
            let files: String = files
                .iter()
                .map(|(name, path)| {
                    let path = path.canonicalize().expect("an addon's file");
                    format!("({name:?}, include_bytes!({path:?})),")
                })
                .collect();

            format!("InternalAddon {{ name: {name:?}, files: &[{files}] }},")
        })
        .collect();

    format!("&[{addons}]")
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("an output folder"));
    println!("cargo::rerun-if-changed=build.rs");

    for source in repository::sources() {
        println!("cargo::rerun-if-changed={}", source.display());
    }

    compress(&repository::keys(), &out.join("keys.z"));
    compress(&repository::api(), &out.join("astral.lua.z"));

    let locales = repository::locales();
    let mut listed = String::new();

    for locale in &locales {
        let texts = repository::texts(locale).expect("a language");
        compress(&texts, &out.join(format!("{locale}.z")));
        writeln!(
            listed,
            "({locale:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{locale}.z\"))),"
        )
        .expect("the language list");
    }

    fs::write(out.join("names.rs"), format!("&{locales:?}")).expect("the language names");
    fs::write(out.join("languages.rs"), format!("&[{listed}]")).expect("the languages");
    fs::write(out.join("internal_addons.rs"), internal_addons()).expect("the internal addons");
}
