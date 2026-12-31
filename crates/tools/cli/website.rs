use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{hex, repo};

#[path = "../../../.github/actions/cli-key/closure.rs"]
#[allow(dead_code)]
mod closure;

const USAGE: &str = "usage: astral website <simulator digest | simulator check | bundle <directory> | pictures served | pictures store>";
const BUILT_CRATES: [&str; 2] = ["crates/studio", "crates/paint-web"];

const SOURCES: [&str; 17] = [
    ".cargo",
    ".github/actions/cli-key/closure.rs",
    "Cargo.lock",
    "Cargo.toml",
    "apps/web/public/discord-fonts",
    "apps/web/public/discord-icons",
    "apps/web/src/studio/discord-data",
    "crates/tools-build/src/wasm_glue.rs",
    "crates/tools-checks/src/icon_pack.rs",
    "crates/tools-checks/src/studio.rs",
    "crates/tools/cli/website.rs",
    "docs/themes/palettes",
    "keys",
    "packages/addons/internal",
    "packages/sdk",
    "rust-toolchain.toml",
    "vendor",
];

const COMPILED: [&str; 2] = [
    "target/wasm32-wasip1/wasm/astral_studio.d",
    "target/wasm32-unknown-unknown/wasm/astral_paint_web.d",
];

fn digest_of(bytes: &[u8]) -> String {
    hex::lower(&Sha256::digest(bytes))
}

fn simulator_sources(root: &Path) -> BTreeSet<String> {
    let starts: Vec<String> = BUILT_CRATES.map(str::to_owned).to_vec();
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());

    closure::closure(&root, &starts)
        .iter()
        .filter_map(|folder| folder.strip_prefix(&root).ok()?.to_str().map(str::to_owned))
        .chain(SOURCES.map(str::to_owned))
        .collect()
}

fn names_astrals_version(file: &str) -> bool {
    file == "Cargo.lock" || (file.starts_with("crates/") && file.ends_with("/Cargo.toml"))
}

/// A manifest or lockfile without the release version astral's own crates carry.
pub fn without_release(text: &str, release: &str) -> String {
    let stamped = format!("version = \"{release}\"");

    text.split("\n\n")
        .map(|section| {
            let ours = section.starts_with("[package]")
                || (section.starts_with("[[package]]") && !section.contains("\nsource = "));

            section
                .lines()
                .filter(|line| !ours || *line != stamped)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn simulator_digest() -> Result<(), String> {
    let root = repo::root()?;
    let safe = format!("safe.directory={}", root.display());
    let mut arguments = vec!["-c", &safe, "ls-files", "--stage", "--"];
    let sources = simulator_sources(&root);
    arguments.extend(sources.iter().map(String::as_str));
    let listed = repo::output(&root, "git", &repo::strings(&arguments))?;
    let release = repo::read(&root.join("version.txt"))?;
    let mut hashed = String::new();

    for line in listed.lines() {
        let file = line.rsplit('\t').next().unwrap_or_default();

        if names_astrals_version(file) {
            hashed.push_str(file);
            hashed.push('\n');
            hashed.push_str(&without_release(
                &repo::read(&root.join(file))?,
                release.trim(),
            ));
        } else {
            hashed.push_str(line);
        }

        hashed.push('\n');
    }

    println!("{}", digest_of(hashed.as_bytes()));

    Ok(())
}

fn within(root: &Path, file: &str) -> Option<String> {
    let path = root.join(file);
    let mut plain = PathBuf::new();

    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            other => plain.push(other),
        }
    }

    let relative = plain.strip_prefix(root).ok()?.to_str()?.to_owned();
    (!relative.is_empty() && !relative.starts_with("target/")).then_some(relative)
}

/// The files of this repository a compiler's dependency file names.
pub fn compiled_from(root: &Path, listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .map(|line| line.split_once(": ").map_or(line, |(_, files)| files))
        .flat_map(str::split_whitespace)
        .filter_map(|file| within(root, file))
        .collect()
}

/// The compiled files no listed source covers.
pub fn unlisted(files: &BTreeSet<String>, sources: &BTreeSet<String>) -> Vec<String> {
    files
        .iter()
        .filter(|file| {
            !sources.iter().any(|source| {
                file.strip_prefix(source.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        })
        .cloned()
        .collect()
}

fn simulator_check() -> Result<(), String> {
    let root = repo::root()?;
    let mut files = BTreeSet::new();

    for listing in COMPILED {
        files.extend(compiled_from(&root, &repo::read(&root.join(listing))?));
    }

    let missing = unlisted(&files, &simulator_sources(&root));

    if missing.is_empty() {
        return Ok(());
    }

    Err(format!(
        "The simulator is also made of these files, which crates/tools/cli/website.rs does not list:\n{}",
        missing.join("\n")
    ))
}

fn remove_folder(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Failed to remove {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

fn step(directory: &Path, command: &[&str]) -> Result<(), String> {
    let [name, arguments @ ..] = command else {
        return Ok(());
    };

    repo::run(directory, name, &repo::strings(arguments))
}

fn bundle(output: &str) -> Result<(), String> {
    let root = repo::root()?;
    let website = root.join("apps/web");
    let output = std::path::absolute(output).map_err(|error| format!("{output}: {error}"))?;
    let scripts = output.join("scripts");
    remove_folder(&root.join("target/studio"))?;

    if let Some(simulator) = std::env::var("SIMULATOR")
        .ok()
        .filter(|path| !path.is_empty())
    {
        let target = root.join("target");
        std::fs::create_dir_all(&target)
            .map_err(|error| format!("{}: {error}", target.display()))?;
        step(&target, &["tar", "--zstd", "-xf", &simulator])?;
    }

    for command in [
        &["bun", "install", "--frozen-lockfile"][..],
        &["bun", "run", "build"],
        &["bun", "scripts/boot-phone.ts"],
        &["bun", "scripts/engine-differences.ts"],
        &["bun", "scripts/cloudflare-files.ts"],
    ] {
        step(&website, command)?;
    }

    std::fs::create_dir_all(&scripts).map_err(|error| format!("{}: {error}", scripts.display()))?;
    let destination = output.to_string_lossy();
    step(
        &website,
        &[
            "cp",
            "-a",
            "dist",
            "package.json",
            "bun.lock",
            "wrangler.toml",
            &destination,
        ],
    )?;
    step(
        &website,
        &[
            "bun",
            "build",
            "worker/index.ts",
            "--outdir",
            &output.join("worker").to_string_lossy(),
        ],
    )?;
    step(
        &website,
        &[
            "bun",
            "build",
            "scripts/serve.ts",
            "--target",
            "bun",
            "--outdir",
            &scripts.to_string_lossy(),
        ],
    )?;
    std::fs::write(scripts.join("migrate.js"), "")
        .map_err(|error| format!("migrate.js: {error}"))?;
    step(
        &output,
        &["bun", "install", "--production", "--frozen-lockfile"],
    )
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();

    match words[..] {
        ["simulator", "digest"] => simulator_digest(),
        ["simulator", "check"] => simulator_check(),
        ["bundle", output] => bundle(output),
        ["pictures", "served"] => crate::pack_pictures::served(),
        ["pictures", "store"] => crate::pack_pictures::store(),
        _ => Err(USAGE.to_owned()),
    }
}
