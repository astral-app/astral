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

fn cpp_runtime(target: &str) -> Option<&'static str> {
    if target.contains("msvc") || target.starts_with("wasm32") {
        None
    } else if target.contains("apple") || target.contains("bsd") {
        Some("c++")
    } else if target.contains("android") {
        Some("c++_shared")
    } else {
        Some("stdc++")
    }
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
        .opt_level_str(astral_native_cache::opt_flag().trim_start_matches("-O"))
        .cargo_metadata(false);

    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        wasm_compiler(&mut build);
    }

    for path in &found {
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }

    let directory = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let compiler = build.get_compiler();
    let compiler_path = compiler.path().to_string_lossy().into_owned();
    let flags: Vec<String> = compiler
        .args()
        .iter()
        .map(|flag| flag.to_string_lossy().into_owned())
        .collect();
    let headers = astral_native_cache::headers_under(&root.join("yoga"));
    let inputs = astral_native_cache::Inputs {
        name: "yoga",
        compiler: &compiler_path,
        flags: &flags,
        sources: &found,
        headers: &headers,
    };
    astral_native_cache::archive(&inputs, &directory.join("libyoga.a"), |_| {
        build.compile("yoga");
    });
    println!("cargo:rustc-link-search=native={}", directory.display());
    println!("cargo:rustc-link-lib=static=yoga");

    if let Some(runtime) = cpp_runtime(&env::var("TARGET").expect("TARGET")) {
        println!("cargo:rustc-link-lib={runtime}");
    }
}
