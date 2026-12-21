use crate::repo;

const USAGE: &str = "usage: astral site-wasm";
const TARGET: &str = "wasm32-unknown-unknown";

struct SiteWasm {
    folder: &'static str,
    built: &'static str,
    output: &'static str,
}

const MODULES: [SiteWasm; 2] = [
    SiteWasm {
        folder: "site",
        built: "astral_site.wasm",
        output: "site.wasm",
    },
    SiteWasm {
        folder: "catalog",
        built: "astral_catalog.wasm",
        output: "catalog.wasm",
    },
];

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err(USAGE.into());
    }

    MODULES.iter().try_for_each(build)
}

fn build(module: &SiteWasm) -> Result<(), String> {
    let directory = repo::path(&["crates", module.folder]);
    let sdk = astral_tools_checks::studio::wasi_sdk()?;
    let status = std::process::Command::new("cargo")
        .args(["build", "--quiet", "--release", "--target", TARGET])
        .current_dir(&directory)
        .env("WASI_SDK_PATH", &sdk)
        .env("CC_wasm32_unknown_unknown", sdk.join("bin/clang"))
        .env("AR_wasm32_unknown_unknown", sdk.join("bin/llvm-ar"))
        .status()
        .map_err(|error| format!("Failed to run cargo for crates/{}: {error}", module.folder))?;

    if !status.success() {
        return Err(format!("Failed to build crates/{}", module.folder));
    }
    let built = directory
        .join("target")
        .join(TARGET)
        .join("release")
        .join(module.built);
    let output = repo::path(&["target", "studio", module.output]);

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    astral_tools_checks::wasm_artifact::copy(&built, &output)?;
    println!("wrote {}", repo::relative(&output));

    Ok(())
}
