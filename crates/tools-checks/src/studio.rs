use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use astral_devices::android_module::tools_cache;
use astral_tools_build::repo;
use astral_tools_build::wasm_glue::{Target, generate};

const WASI_SDK_VERSION: &str = "34.0";
const WASI_SDK_TAG: &str = "wasi-sdk-34";

const WASI_SDK_DIGESTS: [(&str, &str); 4] = [
    (
        "arm64-macos",
        "9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9",
    ),
    (
        "x86_64-macos",
        "87d27fa8adc68dee59bfbf2e22a6d34ef717c34d6bf1d8af2a56fc929d9ce0eb",
    ),
    (
        "arm64-linux",
        "f7e243dff54d60bcc576e94d6166b69f410f2500ae4a9ceef34315be10e77971",
    ),
    (
        "x86_64-linux",
        "b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4",
    ),
];

const TARGET: &str = "wasm32-wasip1";
const PACKAGE: &str = "astral-studio";
const PROFILE: &str = "wasm";
const SELECTED_FEATURES: &str = "resolver.feature-unification=\"selected\"";
const ORDERED_LINT: &str = "astral-lint/ordered";
const ENGINE_OUTPUT: [&str; 3] = ["target", "studio", "preview.wasm"];
const PAINTER_PACKAGE: &str = "astral-paint-web";
const PAINTER_TARGET: &str = "wasm32-unknown-unknown";
const PAINTER_ARTIFACT: &str = "astral_paint_web.wasm";
const PAINTER_OUTPUT: [&str; 2] = ["target", "studio"];
const PAINTER_NAME: &str = "painter";
const ARTIFACT: &str = "astral_studio.wasm";
const WASM_RUSTFLAGS: &str = "-C target-feature=+simd128,+tail-call";
const LANGUAGE_SERVER: &str = "astral-lsp";
const LANGUAGE_SERVER_ARTIFACT: &str = "astral-lsp.wasm";
const LANGUAGE_SERVER_OUTPUT: [&str; 4] = ["apps", "vscode", "server", "astral-lsp.wasm"];

pub fn host() -> String {
    let architecture = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    };

    let system = if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };

    format!("{architecture}-{system}")
}

pub fn wasi_sdk_name(host: &str) -> String {
    format!("wasi-sdk-{WASI_SDK_VERSION}-{host}")
}

pub fn wasi_sdk_url(host: &str) -> String {
    format!(
        "https://github.com/WebAssembly/wasi-sdk/releases/download/{WASI_SDK_TAG}/{}.tar.gz",
        wasi_sdk_name(host)
    )
}

pub fn wasi_sdk_digest(host: &str) -> Option<&'static str> {
    WASI_SDK_DIGESTS
        .iter()
        .find(|(name, _)| *name == host)
        .map(|(_, digest)| *digest)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("{}: {error}", path.display()))?;

        if read == 0 {
            return Ok(astral_tools_build::hex::lower(&hasher.finalize()));
        }

        hasher.update(&buffer[..read]);
    }
}

fn download(url: &str, destination: &Path) -> Result<(), String> {
    eprintln!("downloading {url}");
    let response = ureq::get(url)
        .call()
        .map_err(|error| format!("Failed to download {url}: {error}"))?;
    let mut file = File::create(destination)
        .map_err(|error| format!("Failed to create {}: {error}", destination.display()))?;
    std::io::copy(&mut response.into_body().into_reader(), &mut file)
        .map_err(|error| format!("Failed to download {url}: {error}"))?;

    Ok(())
}

pub fn wasi_sdk() -> Result<PathBuf, String> {
    let explicit = astral_tools_build::flags::environment("WASI_SDK_PATH");

    if !explicit.is_empty() {
        return Ok(PathBuf::from(explicit));
    }

    let host = host();
    let tools = tools_cache();
    let directory = tools.join(wasi_sdk_name(&host));

    if directory.join("bin/clang++").is_file() {
        return Ok(directory);
    }

    let digest = wasi_sdk_digest(&host).ok_or_else(|| format!("no wasi-sdk build for {host}"))?;
    std::fs::create_dir_all(&tools).map_err(|error| error.to_string())?;
    let archive = tools.join(format!("{}.tar.gz", wasi_sdk_name(&host)));
    let url = wasi_sdk_url(&host);
    download(&url, &archive)?;

    if sha256_file(&archive)? != digest {
        let _ = std::fs::remove_file(&archive);
        return Err(format!("{url} does not match its pinned SHA-256"));
    }

    let unpacked = astral_tools_build::archives::unpack_tar_gz(&archive, &tools);
    let _ = std::fs::remove_file(&archive);
    unpacked?;

    if !directory.join("bin/clang++").is_file() {
        return Err(format!(
            "wasi-sdk did not unpack to {}",
            directory.display()
        ));
    }

    Ok(directory)
}

fn copy_built(built: &std::path::Path, output: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    crate::wasm_artifact::copy(built, output)?;
    println!("wrote {}", repo::relative(output));

    Ok(())
}

fn c_toolchain(command: &mut std::process::Command) -> Result<(), String> {
    let sdk = wasi_sdk()?;
    command
        .env("WASI_SDK_PATH", &sdk)
        .env("CC_wasm32_wasip1", sdk.join("bin/clang"))
        .env("AR_wasm32_wasip1", sdk.join("bin/llvm-ar"))
        .env("CXXFLAGS_wasm32_wasip1", "-msimd128")
        .env(
            "CFLAGS_wasm32_wasip1",
            format!(
                "--sysroot={} -msimd128",
                sdk.join("share/wasi-sysroot").display()
            ),
        );
    Ok(())
}

#[derive(Clone, Copy)]
enum Output {
    Engine,
    LanguageServer,
}

fn build(output: Output) -> Result<(), String> {
    let root = repo::root()?;
    let mut arguments = vec![
        "build",
        "--config",
        SELECTED_FEATURES,
        "--features",
        ORDERED_LINT,
        "--package",
        PACKAGE,
        "--profile",
        PROFILE,
        "--target",
        TARGET,
    ];

    arguments.extend(match output {
        Output::Engine => ["--features", "preview", "--lib"].as_slice(),
        Output::LanguageServer => ["--bin", LANGUAGE_SERVER].as_slice(),
    });

    let mut command = std::process::Command::new("cargo");
    command
        .args(&arguments)
        .current_dir(&root)
        .env("CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS", WASM_RUSTFLAGS);
    c_toolchain(&mut command)?;

    let status = command
        .status()
        .map_err(|error| format!("Failed to run cargo for {PACKAGE}: {error}"))?;

    if !status.success() {
        return Err(format!("Failed to build {PACKAGE}"));
    }

    let release = root.join("target").join(TARGET).join(PROFILE);

    match output {
        Output::Engine => copy_built(&release.join(ARTIFACT), &repo::path(&ENGINE_OUTPUT)),
        Output::LanguageServer => copy_built(
            &release.join(LANGUAGE_SERVER_ARTIFACT),
            &repo::path(&LANGUAGE_SERVER_OUTPUT),
        ),
    }
}

fn build_painter() -> Result<(), String> {
    let root = repo::root()?;
    let status = std::process::Command::new("cargo")
        .args([
            "build",
            "--config",
            SELECTED_FEATURES,
            "--package",
            PAINTER_PACKAGE,
            "--profile",
            PROFILE,
            "--target",
            PAINTER_TARGET,
        ])
        .current_dir(&root)
        .status()
        .map_err(|error| format!("Failed to run cargo for {PAINTER_PACKAGE}: {error}"))?;

    if !status.success() {
        return Err(format!("Failed to build {PAINTER_PACKAGE}"));
    }

    let output = repo::path(&PAINTER_OUTPUT);

    generate(
        &root
            .join("target")
            .join(PAINTER_TARGET)
            .join(PROFILE)
            .join(PAINTER_ARTIFACT),
        &output,
        PAINTER_NAME,
        Target::Web,
    )?;
    println!("wrote {}/{PAINTER_NAME}.js", repo::relative(&output));

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("build") => match arguments.get(1).map(String::as_str) {
            Some("--painter") => build_painter(),
            Some("--preview") => build(Output::Engine),
            _ => build(Output::LanguageServer),
        },
        Some("icons") => crate::icon_pack::run(),
        Some("screen") => crate::studio_screens::run(&arguments[1..]),
        Some("defaults") => crate::phoenix_defaults::run(&arguments[1..]),
        Some("types") => crate::studio_types::run(&arguments[1..]),
        Some("data") if arguments.len() == 2 => {
            crate::phoenix_data::run(std::path::Path::new(&arguments[1]))
        }
        _ => Err("usage: studio phone [--port <port>] [--scene <scene>] [plugin folder]... | open <target> | build [--preview | --painter] | icons | screen <capture directory> <name> | data <PhoenixFatClient Data directory> | defaults [--check] | types [--check]".into()),
    }
}
