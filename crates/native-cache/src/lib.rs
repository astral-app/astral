use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

const CACHE_VARIABLE: &str = "ASTRAL_NATIVE_CACHE";
const DISABLE_VARIABLE: &str = "ASTRAL_NATIVE_CACHE_OFF";
const MINIMUM_OPT_FLAG: &str = "-O2";

pub fn opt_flag() -> &'static str {
    println!("cargo:rerun-if-env-changed=OPT_LEVEL");

    match std::env::var("OPT_LEVEL").as_deref() {
        Ok("3") => "-O3",
        Ok("s") => "-Os",
        Ok("z") => "-Oz",
        _ => MINIMUM_OPT_FLAG,
    }
}

pub struct Inputs<'a> {
    pub name: &'a str,
    pub compiler: &'a str,
    pub flags: &'a [String],
    pub sources: &'a [PathBuf],
    pub headers: &'a [PathBuf],
}

fn compiler_identity(compiler: &str) -> String {
    Command::new(compiler)
        .arg("--version")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_else(|_| compiler.to_owned())
}

fn collect_headers(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_headers(&path, found);
        } else if path.extension().is_some_and(|extension| {
            ["h", "hpp", "hh", "inc"]
                .iter()
                .any(|kind| extension == *kind)
        }) {
            found.push(path);
        }
    }
}

pub fn headers_under(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect_headers(directory, &mut found);
    found.sort();
    found
}

fn feed_file(hasher: &mut Sha256, path: &Path) {
    hasher.update(path.file_name().unwrap_or_default().as_encoded_bytes());
    hasher.update(std::fs::read(path).unwrap_or_default());
}

pub fn key(inputs: &Inputs<'_>) -> String {
    let mut hasher = Sha256::new();
    hasher.update(inputs.name);
    hasher.update(std::env::var("TARGET").unwrap_or_default());
    hasher.update(compiler_identity(inputs.compiler));

    for flag in inputs.flags {
        hasher.update(flag);
        hasher.update([0]);
    }

    for path in inputs.sources.iter().chain(inputs.headers) {
        feed_file(&mut hasher, path);
    }

    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn directory() -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed={CACHE_VARIABLE}");
    println!("cargo:rerun-if-env-changed={DISABLE_VARIABLE}");

    if std::env::var_os(DISABLE_VARIABLE).is_some() {
        return None;
    }

    std::env::var_os(CACHE_VARIABLE)
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache/astral/native"))
        })
}

pub fn archive(inputs: &Inputs<'_>, destination: &Path, build: impl FnOnce(&Path)) {
    let Some(cache) = directory() else {
        build(destination);
        return;
    };
    let cached = cache.join(format!("{}-{}.a", inputs.name, key(inputs)));

    if std::fs::copy(&cached, destination).is_ok() {
        return;
    }

    build(destination);

    let partial = cached.with_extension(format!("{}.partial", std::process::id()));

    if std::fs::create_dir_all(&cache).is_ok() && std::fs::copy(destination, &partial).is_ok() {
        let _ = std::fs::rename(&partial, &cached);
    }
}
