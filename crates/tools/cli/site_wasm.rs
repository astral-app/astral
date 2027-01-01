use crate::repo;

const USAGE: &str = "usage: astral site-wasm [site|catalog|projects|app-check|shader-check]";
const TARGET: &str = "wasm32-unknown-unknown";

struct SiteWasm {
    name: &'static str,
    folder: &'static str,
    needs_c: bool,
    arguments: &'static [&'static str],
    built: &'static str,
    output: &'static str,
}

const SHADER_CHECK: [&str; 10] = [
    "--features",
    "checker",
    "--target-dir",
    "target",
    "--config",
    "resolver.feature-unification=\"selected\"",
    "--config",
    "profile.release.opt-level=\"z\"",
    "--config",
    "profile.release.strip=true",
];

const MODULES: [SiteWasm; 5] = [
    SiteWasm {
        name: "site",
        folder: "site",
        needs_c: true,
        arguments: &[],
        built: "astral_site.wasm",
        output: "site.wasm",
    },
    SiteWasm {
        name: "catalog",
        folder: "catalog",
        needs_c: false,
        arguments: &[],
        built: "astral_catalog.wasm",
        output: "catalog.wasm",
    },
    SiteWasm {
        name: "projects",
        folder: "studio-projects",
        needs_c: false,
        arguments: &[],
        built: "astral_studio_projects.wasm",
        output: "projects.wasm",
    },
    SiteWasm {
        name: "app-check",
        folder: "signed-app",
        needs_c: false,
        arguments: &[],
        built: "astral_signed_app.wasm",
        output: "app-check.wasm",
    },
    SiteWasm {
        name: "shader-check",
        folder: "shader",
        needs_c: false,
        arguments: &SHADER_CHECK,
        built: "astral_shader.wasm",
        output: "shader-check.wasm",
    },
];

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [] => build_all(),
        [wanted] => MODULES
            .iter()
            .find(|module| module.name == wanted)
            .ok_or_else(|| USAGE.to_owned())
            .and_then(build),
        _ => Err(USAGE.into()),
    }
}

/// Builds every module side by side, as each has a target folder of its own.
pub fn build_all() -> Result<(), String> {
    std::thread::scope(|scope| {
        let builds: Vec<_> = MODULES
            .iter()
            .map(|module| scope.spawn(move || build(module)))
            .collect();

        builds
            .into_iter()
            .try_for_each(|build| {
                build
                    .join()
                    .unwrap_or_else(|_| Err("a module's build panicked".to_owned()))
            })
    })
}

fn build(module: &SiteWasm) -> Result<(), String> {
    let directory = repo::path(&["crates", module.folder]);
    let mut command = repo::cached_command("cargo");
    command
        .args(["rustc", "--quiet", "--lib", "--release", "--target", TARGET])
        .args(["--crate-type", "cdylib"])
        .args(module.arguments)
        .current_dir(&directory);

    if module.needs_c {
        let sdk = astral_tools_checks::studio::wasi_sdk()?;
        command
            .env("WASI_SDK_PATH", &sdk)
            .env("CC_wasm32_unknown_unknown", sdk.join("bin/clang"))
            .env("AR_wasm32_unknown_unknown", sdk.join("bin/llvm-ar"));
    }

    let status = command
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
