use crate::repo;

const USAGE: &str = "usage: astral site-wasm";
const CRATE: [&str; 2] = ["crates", "site"];
const TARGET: &str = "wasm32-unknown-unknown";
const BUILT: &str = "astral_site.wasm";
const OUTPUT: [&str; 3] = ["target", "studio", "site.wasm"];

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err(USAGE.into());
    }

    let directory = repo::path(&CRATE);
    let sdk = astral_tools_checks::studio::wasi_sdk()?;
    let status = std::process::Command::new("cargo")
        .args(["build", "--quiet", "--release", "--target", TARGET])
        .current_dir(&directory)
        .env("WASI_SDK_PATH", &sdk)
        .env("CC_wasm32_unknown_unknown", sdk.join("bin/clang"))
        .env("AR_wasm32_unknown_unknown", sdk.join("bin/llvm-ar"))
        .status()
        .map_err(|error| format!("Failed to run cargo for the site crate: {error}"))?;

    if !status.success() {
        return Err("Failed to build the site crate".into());
    }
    let built = directory
        .join("target")
        .join(TARGET)
        .join("release")
        .join(BUILT);
    let output = repo::path(&OUTPUT);

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    std::fs::copy(&built, &output)
        .map_err(|error| format!("Failed to copy {}: {error}", built.display()))?;
    println!("wrote {}", repo::relative(&output));

    Ok(())
}
