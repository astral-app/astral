use std::env;
use std::process::Command;

const VERSION_FILE: &str = "../../../version.txt";

fn target_variable(name: &str) -> Option<String> {
    let target = env::var("TARGET").ok()?;

    env::var(format!("{name}_{}", target.replace('-', "_"))).ok()
}

fn tool_variable(name: &str) -> Option<String> {
    target_variable(name).or_else(|| env::var(name).ok())
}

fn tool(name: &str, fallback: &str) -> String {
    tool_variable(name).unwrap_or_else(|| fallback.to_owned())
}

fn embed_dependencies() {
    println!("cargo:rerun-if-env-changed=ASTRAL_DEPENDENCIES");
    println!("cargo::rustc-check-cfg=cfg(astral_dependencies)");

    if let Ok(list) = env::var("ASTRAL_DEPENDENCIES") {
        println!("cargo:rerun-if-changed={list}");
        println!("cargo:rustc-env=ASTRAL_DEPENDENCIES={list}");
        println!("cargo:rustc-cfg=astral_dependencies");
    }
}

fn main() {
    embed_dependencies();
    println!("cargo:rerun-if-env-changed=CC");

    if let Ok(target) = env::var("TARGET") {
        println!("cargo:rerun-if-env-changed=CC_{}", target.replace('-', "_"));
    }

    println!("cargo:rerun-if-env-changed=ASTRAL_VERSION");
    println!("cargo:rerun-if-env-changed=ASTRAL_COMMIT");
    let compiler = tool("CC", "cc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let builtins = Command::new(&compiler)
            .arg("--print-libgcc-file-name")
            .output()
            .expect("locate compiler runtime");
        assert!(
            builtins.status.success(),
            "could not locate compiler runtime"
        );
        let builtins = String::from_utf8(builtins.stdout).expect("compiler runtime path");
        println!("cargo:rustc-link-arg={}", builtins.trim());
        println!("cargo:rustc-link-lib=log");

        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
        link_compactly();
    }

    println!("cargo:rerun-if-changed={VERSION_FILE}");
    let version = std::fs::read_to_string(VERSION_FILE).expect("version.txt");
    println!(
        "cargo:rustc-env=ASTRAL_VERSION={}",
        tool("ASTRAL_VERSION", version.trim())
    );
    println!(
        "cargo:rustc-env=ASTRAL_COMMIT={}",
        tool("ASTRAL_COMMIT", "unknown")
    );
}

fn link_compactly() {
    println!("cargo:rustc-link-arg=-Wl,--pack-dyn-relocs=android+relr");
    println!("cargo:rustc-link-arg=-Wl,--use-android-relr-tags");
    println!("cargo:rustc-link-arg=-Wl,--icf=safe");
    println!("cargo:rustc-link-arg=-Wl,--build-id=sha1");
}
