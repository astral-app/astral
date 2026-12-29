use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const PACK_KINDS: [&str; 6] = [
    "icon-packs",
    "emoji-packs",
    "font-packs",
    "sound-packs",
    "shaders",
    "bundles",
];

pub const CATALOG: &str = "packages/catalog/index.toml";
const BUILT_VERSION: &str = include_str!("../../../version.txt").trim_ascii();

pub fn root() -> Result<PathBuf, String> {
    let mut directory = std::env::current_dir().map_err(|error| error.to_string())?;

    loop {
        if directory.join("crates/core/Cargo.toml").is_file() && directory.join("apps/ios").is_dir()
        {
            return Ok(directory);
        }

        if !directory.pop() {
            return Err("not inside the astral repository".into());
        }
    }
}

pub fn path(parts: &[&str]) -> PathBuf {
    let mut path = root().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1)
    });

    for part in parts {
        path.push(part);
    }

    path
}

/// The checkout's version, so one build of the tools serves every release, or the built one outside a checkout.
pub fn version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        root()
            .and_then(|root| read(&root.join("version.txt")))
            .map_or_else(
                |_| BUILT_VERSION.to_owned(),
                |version| version.trim().to_owned(),
            )
    })
}

const TOOLCHAIN_FILE: &str = "rust-toolchain.toml";

/// The compiler `rust-toolchain.toml` pins, the one place that names it.
pub fn toolchain() -> Result<String, String> {
    let text = read(&path(&[TOOLCHAIN_FILE]))?;
    let document: toml::Value =
        toml::from_str(&text).map_err(|error| format!("{TOOLCHAIN_FILE}: {error}"))?;

    document
        .get("toolchain")
        .and_then(|section| section.get("channel"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{TOOLCHAIN_FILE} names no channel"))
}

pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn describe(name: &str, arguments: &[String]) -> String {
    let text = format!("{name} {}", arguments.join(" "));

    if text.chars().count() > 160 {
        format!("{}…", text.chars().take(160).collect::<String>())
    } else {
        text
    }
}

pub fn strings<S: AsRef<str>>(arguments: &[S]) -> Vec<String> {
    arguments
        .iter()
        .map(|argument| argument.as_ref().to_owned())
        .collect()
}

pub const AUDITABLE_VARIABLE: &str = "ASTRAL_AUDITABLE";

pub fn auditable() -> bool {
    std::env::var(AUDITABLE_VARIABLE).is_ok_and(|value| value == "1")
}

pub fn has_command(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Compiles a phone library with only the features its own crates ask for, not the ones the
/// workspace's developer tools and website add to shared dependencies.
pub const PHONE_FEATURES: (&str, &str) = ("CARGO_RESOLVER_FEATURE_UNIFICATION", "selected");

pub const RELEASE_PROFILE: &str = "release";
pub const RELEASE_STD: &str = "-Zbuild-std=std,panic_abort";
pub const RELEASE_FLAGS: &str = "-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none";

pub fn release_std(profile: &str) -> Option<(&'static str, &'static str)> {
    (profile == RELEASE_PROFILE && std::env::var("ASTRAL_PREBUILT_STD").as_deref() != Ok("1"))
        .then_some((RELEASE_STD, RELEASE_FLAGS))
}

pub const TPDE_FLAGS: &str = "-Zllvm-tpde=try";
const TPDE_PLUGIN_NAMES: [&str; 2] = ["libtpde-plugin.dylib", "libtpde-plugin.so"];

pub fn tpde_plugin_in(sysroot: &Path) -> Option<PathBuf> {
    TPDE_PLUGIN_NAMES
        .iter()
        .map(|name| sysroot.join("lib").join(name))
        .find(|candidate| candidate.is_file())
}

pub fn tpde_plugin() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let sysroot = Command::new("rustc")
                .args(["--print", "sysroot"])
                .output()
                .ok()?;
            let sysroot = String::from_utf8(sysroot.stdout).ok()?;
            tpde_plugin_in(Path::new(sysroot.trim()))
        })
        .clone()
}

pub fn tpde_targets_supported<S: AsRef<str>>(triples: &[S]) -> bool {
    !triples.is_empty()
        && triples.iter().all(|triple| {
            let triple = triple.as_ref();
            (triple.starts_with("aarch64-") || triple.starts_with("x86_64-"))
                && (triple.contains("-linux-") || triple.ends_with("-android"))
        })
}

pub fn tpde_flags<S: AsRef<str>>(
    profile: &str,
    triples: &[S],
    plugin: Option<&Path>,
) -> Option<&'static str> {
    (profile != RELEASE_PROFILE && plugin.is_some() && tpde_targets_supported(triples))
        .then_some(TPDE_FLAGS)
}

pub fn add_rustflags(variables: &mut Vec<(String, String)>, extra: &str) {
    match variables.iter_mut().find(|(name, _)| name == "RUSTFLAGS") {
        Some((_, flags)) => {
            flags.push(' ');
            flags.push_str(extra);
        }
        None => {
            let inherited = std::env::var("RUSTFLAGS").unwrap_or_default();
            let flags = format!("{inherited} {extra}").trim().to_owned();
            variables.push(("RUSTFLAGS".into(), flags));
        }
    }
}

pub fn rust_profile() -> String {
    Some(std::env::var("ASTRAL_RUST_PROFILE").unwrap_or_default())
        .filter(|profile| !profile.is_empty())
        .unwrap_or_else(|| "device".to_owned())
}

fn has_build_cache() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| has_command("mbx"))
}

pub fn cache_prefix(name: &str, build_cache: bool) -> Option<&'static [&'static str]> {
    match name {
        _ if !build_cache => None,
        "cargo" => Some(&[]),
        "clang" | "clang++" | "cc" | "c++" | "make" | "gmake" => Some(&["exec"]),
        _ => None,
    }
}

/// Whizzler, the compiler this repository builds with. It refuses to fall back to LLVM.
pub fn whizzler() -> Command {
    let mut command = Command::new(WHIZZLER);
    command
        .env_remove("CARGO")
        .env_remove("RUSTC_WRAPPER")
        .envs(WHIZZLER_SETTINGS);
    command
}

const WHIZZLER: &str = "whizzler";
const WHIZZLER_SETTINGS: [(&str, &str); 3] = [
    ("WHIZZLER_STRICT", "1"),
    ("WHIZZLER_LTO", "off"),
    ("WHIZZLER_LAZY_LIBS", "0"),
];

pub fn cached_command(name: &str) -> Command {
    if name == WHIZZLER {
        return whizzler();
    }

    let Some(prefix) = cache_prefix(name, has_build_cache()) else {
        return Command::new(name);
    };

    let mut command = Command::new("mbx");
    command.args(prefix);

    if name == "cargo" {
        command.env_remove("CARGO");
    } else {
        command.arg(name);
    }

    command
}

pub fn run(directory: &Path, name: &str, arguments: &[String]) -> Result<(), String> {
    run_with_env(directory, &[], name, arguments)
}

pub fn run_with_env(
    directory: &Path,
    environment: &[(&str, &str)],
    name: &str,
    arguments: &[String],
) -> Result<(), String> {
    let status = cached_command(name)
        .args(arguments)
        .current_dir(directory)
        .envs(environment.iter().copied())
        .status()
        .map_err(|error| format!("{}: {error}", describe(name, arguments)))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("{}: {status}", describe(name, arguments)))
    }
}

pub fn output(directory: &Path, name: &str, arguments: &[String]) -> Result<String, String> {
    let result = cached_command(name)
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{}: {error}", describe(name, arguments)))?;
    let stdout = String::from_utf8_lossy(&result.stdout).into_owned();

    if result.status.success() {
        Ok(stdout)
    } else {
        Err(format!(
            "{}: {}: {}",
            describe(name, arguments),
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        ))
    }
}

pub fn tracked_files(patterns: &[&str]) -> Result<Vec<String>, String> {
    let mut arguments = strings(&[
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
    ]);
    arguments.extend(strings(patterns));

    Ok(output(&path(&[]), "git", &arguments)?
        .split_whitespace()
        .map(str::to_owned)
        .collect())
}

pub fn plugin_folders() -> Result<Vec<PathBuf>, String> {
    folders_with_manifest(&path(&["packages", "addons", "plugins"]))
}

pub fn internal_plugin_folders() -> Result<Vec<PathBuf>, String> {
    folders_with_manifest(&path(&["packages", "addons", "internal"]))
}

pub fn all_plugin_folders() -> Result<Vec<PathBuf>, String> {
    let mut folders = plugin_folders()?;
    folders.extend(internal_plugin_folders()?);

    Ok(folders)
}

fn folders_with_manifest(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| folder.join("manifest.toml").is_file())
        .collect();
    folders.sort();

    Ok(folders)
}

pub fn pack_folders() -> Result<Vec<PathBuf>, String> {
    let mut folders = Vec::new();

    for kind in PACK_KINDS {
        folders.extend(folders_with_manifest(&path(&["packages", "addons", kind]))?);
    }

    folders.sort();

    Ok(folders)
}

pub fn exists(relative: &str) -> bool {
    path(&[relative]).exists()
}

pub fn git(arguments: &[&str]) -> Result<String, String> {
    output(&path(&[]), "git", &strings(arguments))
}

pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static SCRATCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn scratch() -> Result<Scratch, String> {
    let index = SCRATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "astral-{}-{index}-{}",
        std::process::id(),
        std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |elapsed| elapsed.as_nanos())
    ));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;

    Ok(Scratch(directory))
}

pub fn relative(path: &Path) -> String {
    path.strip_prefix(self::path(&[]))
        .map_or_else(|_| text(path), text)
}

pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn under(path: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| path.starts_with(prefix))
}

pub fn extension(path: &str) -> &str {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
}

pub fn output_bytes(directory: &Path, name: &str, arguments: &[String]) -> Result<Vec<u8>, String> {
    let result = Command::new(name)
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{}: {error}", describe(name, arguments)))?;

    if result.status.success() {
        Ok(result.stdout)
    } else {
        Err(format!(
            "{}: {}: {}",
            describe(name, arguments),
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        ))
    }
}
