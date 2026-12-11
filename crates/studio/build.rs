use std::env;
use std::path::{Path, PathBuf};

const SOURCES: &str = "crates/lua/src/pluto/sources.txt";
const INCLUDE: &str = "vendor/pluto/src";
const SDK_VARIABLE: &str = "WASI_SDK_PATH";
const TRACE_DEBUG_LIBRARY: &str = "vendor/pluto/src/ldblib.cpp";
const TARGET: &str = "wasm32-wasip1";

fn repository() -> PathBuf {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    manifest
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn sysroot_libraries(sdk: &Path) -> PathBuf {
    sdk.join("share/wasi-sysroot/lib").join(TARGET).join("eh")
}

fn main() {
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }

    let root = repository();
    let sources = std::fs::read_to_string(root.join(SOURCES)).expect("Pluto source list");
    println!("cargo:rerun-if-changed={}", root.join(SOURCES).display());
    println!("cargo:rerun-if-env-changed={SDK_VARIABLE}");
    let sdk =
        PathBuf::from(env::var(SDK_VARIABLE).expect("set WASI_SDK_PATH; astral studio build does"));
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .compiler(sdk.join("bin/clang++"))
        .archiver(sdk.join("bin/llvm-ar"))
        .flag(format!(
            "--sysroot={}",
            sdk.join("share/wasi-sysroot").display()
        ))
        .flag("-std=c++20")
        .flag("-w")
        .define("_WASI_EMULATED_SIGNAL", None)
        .define("_WASI_EMULATED_PROCESS_CLOCKS", None)
        .flag("-fwasm-exceptions")
        .flag("-mllvm")
        .flag("-wasm-use-legacy-eh=false")
        .flag("-include")
        .flag("exception")
        .flag("-include")
        .flag("cstdlib")
        .include(root.join(INCLUDE))
        .opt_level(2)
        .cpp_link_stdlib(None);
    let mut trace = build.clone();

    for source in sources.split_whitespace() {
        let path = root.join(source);
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }

    build.compile("pluto");
    let trace_source = root.join(TRACE_DEBUG_LIBRARY);
    println!("cargo:rerun-if-changed={}", trace_source.display());
    trace
        .define("luaopen_debug", "luaopen_trace_debug")
        .file(trace_source)
        .compile("pluto-trace-debug");
    let libraries = sysroot_libraries(&sdk);
    println!("cargo:rustc-link-search=native={}", libraries.display());

    if let Some(parent) = libraries.parent() {
        println!("cargo:rustc-link-search=native={}", parent.display());
    }

    for library in [
        "c++",
        "c++abi",
        "unwind",
        "wasi-emulated-signal",
        "wasi-emulated-process-clocks",
    ] {
        println!("cargo:rustc-link-lib=static={library}");
    }
}
