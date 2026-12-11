use std::collections::BTreeSet;

use astral_tools_build::{problems, repo};

const ASTRAL_IMAGE_PREFIX: &str = "astral_";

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

pub fn check_plugins() -> Result<(), String> {
    let list = repo::read(&repo::path(&["packages", "sdk", "res-images.txt"]))?;
    let known: BTreeSet<String> = list.lines().map(str::to_owned).collect();
    let mut problems = Vec::new();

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
