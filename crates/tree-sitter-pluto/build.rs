use std::env;
use std::path::PathBuf;

const SOURCES: [&str; 2] = ["src/parser.c", "src/scanner.c"];
const SDK_VARIABLE: &str = "WASI_SDK_PATH";
const WASM_HEADERS: &str = "DEP_TREE_SITTER_LANGUAGE_WASM_HEADERS";

fn wasm_compiler(build: &mut cc::Build, target: &str) {
    println!("cargo:rerun-if-env-changed={SDK_VARIABLE}");

    if let Ok(sdk) = env::var(SDK_VARIABLE).map(PathBuf::from) {
        build
            .compiler(sdk.join("bin/clang"))
            .archiver(sdk.join("bin/llvm-ar"));

        if target.starts_with("wasm32-wasi") {
            build.flag(format!(
                "--sysroot={}",
                sdk.join("share/wasi-sysroot").display()
            ));
        }
    }

    if target.starts_with("wasm32-unknown") {
        build.include(env::var(WASM_HEADERS).expect("tree-sitter-language wasm headers"));
    }
}

fn main() {
    let target = env::var("TARGET").unwrap_or_default();
    let mut build = cc::Build::new();
    build
        .std("c11")
        .include("src")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-unused-but-set-variable")
        .flag_if_supported("-Wno-trigraphs");

    if target.starts_with("wasm32") {
        wasm_compiler(&mut build, &target);
    }

    for source in SOURCES {
        println!("cargo:rerun-if-changed={source}");
        build.file(source);
    }

    build.compile("tree-sitter-pluto");
}
