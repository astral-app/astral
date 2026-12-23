use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use flate2::Compression;
use flate2::write::ZlibEncoder;

const LIBRARY: &str = "../../packages/sdk/library/astral.lua";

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
}
