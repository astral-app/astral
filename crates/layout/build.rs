use std::env;
use std::path::{Path, PathBuf};

const YOGA: &str = "vendor/yoga";
const SDK_VARIABLE: &str = "WASI_SDK_PATH";

fn repository() -> PathBuf {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    manifest
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .expect("Yoga sources; run git submodule update --init vendor/yoga");

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "cpp") {
            found.push(path);
        }
    }
}

fn wasm_compiler(build: &mut cc::Build) {
    println!("cargo:rerun-if-env-changed={SDK_VARIABLE}");
    let sdk =
        PathBuf::from(env::var(SDK_VARIABLE).expect("set WASI_SDK_PATH; astral studio build does"));
    build
        .compiler(sdk.join("bin/clang++"))
        .archiver(sdk.join("bin/llvm-ar"))
        .flag(format!(
            "--sysroot={}",
            sdk.join("share/wasi-sysroot").display()
        ))
        .flag("-fwasm-exceptions")
        .flag("-mllvm")
        .flag("-wasm-use-legacy-eh=false")
        .cpp_link_stdlib(None);
}

fn main() {
    let root = repository().join(YOGA);
    let mut found = Vec::new();
    sources(&root.join("yoga"), &mut found);
    found.sort();
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .flag_if_supported("-w")
        .include(&root)
        .opt_level_str(astral_native_cache::opt_flag().trim_start_matches("-O"));

    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        wasm_compiler(&mut build);
    }

    for path in &found {
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }

    build.compile("yoga");
}
