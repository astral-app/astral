use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const LIBRARY: &str = "astral_swift";
const ARCHIVE: &str = "libastral_swift.a";
const MINIMUM_IOS: &str = "16.0";
const MODEL_FRAMEWORK: &str = "FoundationModels";
const MODEL_SYMBOLS: &[u8] = b"$s16FoundationModels";

pub const SOURCE: &str = "crates/ios-swift/ai.swift";
pub const BRIDGE: &str = "apps/ios/src/host/requests/ai/linked.rs";
const BRIDGE_CRATE: &str = "astral_ios";

pub struct Compiler {
    pub program: PathBuf,
    pub sdk: PathBuf,
}

struct Bridge {
    folder: PathBuf,
    header: PathBuf,
    sources: [PathBuf; 2],
}

fn write_bridge(repository: &Path, output: &Path) -> Result<Bridge, String> {
    let folder = output.join("swift-bridge");
    swift_bridge_build::parse_bridges([repository.join(BRIDGE)])
        .write_all_concatenated(&folder, BRIDGE_CRATE);
    let header = output.join("swift-bridge.h");
    fs::write(
        &header,
        format!("#include \"SwiftBridgeCore.h\"\n#include \"{BRIDGE_CRATE}/{BRIDGE_CRATE}.h\"\n"),
    )
    .map_err(|error| format!("Failed to write {}: {error}", header.display()))?;
    let crate_swift = folder
        .join(BRIDGE_CRATE)
        .join(format!("{BRIDGE_CRATE}.swift"));

    Ok(Bridge {
        header,
        sources: [folder.join("SwiftBridgeCore.swift"), crate_swift],
        folder,
    })
}

pub fn uses_models(archive: &[u8]) -> bool {
    archive
        .windows(MODEL_SYMBOLS.len())
        .any(|window| window == MODEL_SYMBOLS)
}

/// Compiles astral's Swift code and its generated bridge into a static library for iPhones.
pub fn build(repository: &Path, output: &Path, compiler: &Compiler) -> Result<PathBuf, String> {
    fs::create_dir_all(output)
        .map_err(|error| format!("Failed to create {}: {error}", output.display()))?;
    let bridge = write_bridge(repository, output)?;
    let archive = output.join(ARCHIVE);
    let status = Command::new(&compiler.program)
        .arg("-sdk")
        .arg(&compiler.sdk)
        .args([
            "-parse-as-library",
            "-emit-library",
            "-static",
            "-module-name",
            "AstralSwift",
            "-O",
            "-runtime-compatibility-version",
            "none",
            "-target",
        ])
        .arg(format!("arm64-apple-ios{MINIMUM_IOS}"))
        .args([
            "-Xfrontend",
            "-disable-autolink-framework",
            "-Xfrontend",
            MODEL_FRAMEWORK,
        ])
        .arg("-import-objc-header")
        .arg(&bridge.header)
        .arg("-I")
        .arg(&bridge.folder)
        .arg("-o")
        .arg(&archive)
        .args(&bridge.sources)
        .arg(repository.join(SOURCE))
        .status()
        .map_err(|error| format!("Failed to start {}: {error}", compiler.program.display()))?;

    if !status.success() {
        return Err(format!("{}: {status}", compiler.program.display()));
    }

    let bytes = fs::read(&archive)
        .map_err(|error| format!("Failed to read {}: {error}", archive.display()))?;

    if !uses_models(&bytes) {
        return Err(format!(
            "{} has no {MODEL_FRAMEWORK}, so this Swift part could never answer",
            compiler.sdk.display()
        ));
    }

    Ok(archive)
}
