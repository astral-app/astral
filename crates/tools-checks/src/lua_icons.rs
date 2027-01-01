use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use astral_tools_build::{problems, repo};

const ASTRAL_IMAGE_PREFIX: &str = "astral_";
const NAME_START: &str = "ic_mana";

pub fn unknown_images(known: &BTreeSet<String>, source: &str) -> BTreeSet<String> {
    let reference = regex::Regex::new(r"res://([a-z0-9_]+)").expect("image pattern");

    reference
        .captures_iter(source)
        .map(|found| found[1].to_owned())
        .filter(|name| !name.starts_with(ASTRAL_IMAGE_PREFIX) && !is_known(known, name))
        .collect()
}

fn is_known(known: &BTreeSet<String>, name: &str) -> bool {
    known.contains(name)
        || name.ends_with('_')
            && known
                .range(name.to_owned()..)
                .next()
                .is_some_and(|image| image.starts_with(name))
}

/// Images a build of Discord names, on top of those in the list plugins choose from.
fn images_of_discord(compat: &str) -> BTreeSet<String> {
    let image = regex::Regex::new(r"\b(?:ic|rn)_[a-z0-9_]+").expect("image name");

    image
        .find_iter(compat)
        .map(|name| name.as_str().to_owned())
        .collect()
}

fn rust_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", folder.display());

    for entry in std::fs::read_dir(folder).map_err(problem)? {
        let path = entry.map_err(problem)?.path();

        if path.is_dir() {
            rust_files(&path, files)?;
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            files.push(path);
        }
    }

    Ok(())
}

/// The images astral's own pages name that Discord does not have, which would leave a hole.
fn check_own(known: &BTreeSet<String>, problems: &mut Vec<String>) -> Result<(), String> {
    let compat = repo::read(&repo::path(&["docs", "compat", "ios-stable.toml"]))?;
    let known: BTreeSet<String> = known.union(&images_of_discord(&compat)).cloned().collect();
    let mut files = Vec::new();

    for name in ["core", "lua", "wire"] {
        rust_files(&repo::path(&["crates", name, "src"]), &mut files)?;
    }

    for file in files {
        let named = unknown_images(&known, &repo::read(&file)?);

        for image in named.iter().filter(|name| *name != NAME_START) {
            problems.push(format!(
                "{}: res://{image} is not one of Phoenix's images",
                file.display()
            ));
        }
    }

    Ok(())
}

pub fn check_plugins() -> Result<(), String> {
    let list = repo::read(&repo::path(&["packages", "sdk", "res-images.txt"]))?;
    let known: BTreeSet<String> = list.lines().map(str::to_owned).collect();
    let mut problems = Vec::new();
    check_own(&known, &mut problems)?;

    for folder in repo::all_plugin_folders()? {
        let mut source = String::new();
        crate::lua_permissions::plugin_sources(&folder, &mut source)?;
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        for image in unknown_images(&known, &source) {
            problems.push(format!(
                "{name}: res://{image} is not one of Phoenix's images"
            ));
        }
    }

    problems::report("plugin images", &problems)
}
