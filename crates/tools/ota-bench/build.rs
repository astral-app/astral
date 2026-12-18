use std::env;
use std::path::PathBuf;

const SOURCES: &str = "crates/lua/src/pluto/sources.txt";
const INCLUDE: &str = "vendor/pluto/src";

fn repository() -> PathBuf {
    PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repository root")
}

fn cross_compiling() -> bool {
    env::var("TARGET").ok() != env::var("HOST").ok()
}

fn main() {
    if env::var_os("CARGO_FEATURE_NATIVE").is_none() || !cross_compiling() {
        return;
    }

    let root = repository();
    let sources = std::fs::read_to_string(root.join(SOURCES)).expect("Pluto source list");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .flag("-std=c++20")
        .flag("-w")
        .define("PLUTO_SAFE_DEBUG_LIB", None)
        .include(root.join(INCLUDE))
        .opt_level(2);

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        build.cpp_link_stdlib("c++_static");
        println!("cargo:rustc-link-lib=static=c++abi");
    }

    for source in sources.split_whitespace() {
        build.file(root.join(source));
    }

    build.compile("lua_host");
}
