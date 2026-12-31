use std::path::{Path, PathBuf};

#[path = "../../../.github/actions/cli-key/closure.rs"]
#[allow(dead_code)]
mod closure;

const HANDS_OVER: &str = "astral_data::give_to_";

fn table(folder: &Path) -> toml::Table {
    std::fs::read_to_string(folder.join("Cargo.toml"))
        .expect("Cargo.toml")
        .parse()
        .expect("a manifest")
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository")
}

fn members(root: &Path) -> Vec<String> {
    table(root)["workspace"]["members"]
        .as_array()
        .expect("members")
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The source files a crate's programs and loaded libraries begin in.
fn starts(folder: &Path) -> Vec<PathBuf> {
    let manifest = table(folder);

    let is_loaded = manifest
        .get("lib")
        .and_then(|library| library.get("crate-type"))
        .and_then(toml::Value::as_array)
        .is_some_and(|kinds| kinds.iter().any(|kind| kind.as_str() == Some("cdylib")));

    let named = manifest
        .get("bin")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|program| program.get("path")?.as_str());

    let mut starts: Vec<PathBuf> = named.map(|path| folder.join(path)).collect();
    starts.extend(Some(folder.join("src/main.rs")).filter(|main| main.is_file()));

    if is_loaded {
        starts.push(folder.join("src"));
    }

    starts
}

fn hands_over(start: &Path) -> bool {
    let files = if start.is_dir() {
        astral_tools::files::glob(&start.join("**/*.rs"))
    } else {
        vec![start.to_owned()]
    };

    files
        .iter()
        .any(|file| std::fs::read_to_string(file).is_ok_and(|text| text.contains(HANDS_OVER)))
}

#[test]
fn every_program_hands_over_what_astral_says() {
    let root = repository();
    let supply = root.join("crates/supply");
    let mut programs = Vec::new();

    for member in members(&root) {
        if !closure::closure(&root, &[member.clone()]).contains(&supply) {
            continue;
        }

        for start in starts(&root.join(&member)) {
            assert!(
                hands_over(&start),
                "{} never hands over astral's texts and API; call astral_data first",
                start.display()
            );
            programs.push(member.clone());
        }
    }

    assert_eq!(
        programs,
        [
            "crates/tools",
            "crates/tools",
            "apps/ios",
            "apps/android/native",
            "crates/studio",
            "crates/studio",
        ]
    );
}

#[test]
fn only_programs_contain_what_astral_says() {
    let root = repository();
    let data = root.join("crates/data");

    let mut users: Vec<String> = members(&root)
        .into_iter()
        .filter(|member| {
            closure::local_dependencies(&root.join(&member))
                .iter()
                .any(|dependency| dependency.canonicalize().is_ok_and(|path| path == data))
        })
        .collect();
    users.sort();

    assert_eq!(
        users,
        [
            "apps/android/native",
            "apps/ios",
            "crates/studio",
            "crates/tools"
        ]
    );
}
