use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use astral_tools::changes::{SelectedTests, affected_packages, affected_tests};
use astral_tools::repo;

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn core_change_reaches_its_dependents() {
    let packages = affected_packages(&files(&["crates/lua/src/enums.rs"]))
        .expect("metadata")
        .expect("scoped");

    for name in [
        "astral-core",
        "astral-tools",
        "astral-ios",
        "astral-android",
    ] {
        assert!(
            packages.iter().any(|package| package == name),
            "{name} missing"
        );
    }
}

#[test]
fn leaf_change_stays_local() {
    let packages = affected_packages(&files(&["crates/tools/cli/lint.rs"]))
        .expect("metadata")
        .expect("scoped");
    assert_eq!(packages, ["astral-tools"]);
}

#[test]
fn docs_change_skips_clippy() {
    let packages = affected_packages(&files(&["docs/plugins.md"]))
        .expect("metadata")
        .expect("scoped");
    assert!(packages.is_empty());
}

#[test]
fn workspace_files_widen_to_everything() {
    assert!(
        affected_packages(&files(&["Cargo.toml"]))
            .expect("metadata")
            .is_none()
    );
    assert!(
        affected_packages(&files(&[".cargo/config.toml"]))
            .expect("metadata")
            .is_none()
    );
}

fn selected(paths: &[&str]) -> SelectedTests {
    affected_tests(&files(paths))
        .expect("metadata")
        .expect("scoped")
}

fn tests_of(selected: &SelectedTests, package: &str) -> Vec<String> {
    selected
        .scope
        .get(package)
        .cloned()
        .flatten()
        .unwrap_or_default()
}

#[test]
fn addon_change_runs_every_test_that_reads_the_addon() {
    let declutter = selected(&[
        "packages/addons/plugins/declutter/main.lua",
        "packages/addons/plugins/declutter/manifest.toml",
        "packages/addons/plugins/declutter/tests/declutter-test.lua",
        "packages/catalog/index.toml",
    ]);

    assert_eq!(declutter.scope["astral-tools"], None);
    assert!(tests_of(&declutter, "astral-core").contains(&"addon_targets".to_owned()));
    assert!(tests_of(&declutter, "astral-core").contains(&"lua_host".to_owned()));
    assert!(!tests_of(&declutter, "astral-core").contains(&"captured_screen".to_owned()));
    assert_eq!(tests_of(&declutter, "astral-lsp"), ["coverage", "patterns"]);
    assert!(!declutter.scope.contains_key("astral-wire"));

    assert_eq!(
        tests_of(&declutter, "astral-tools-checks"),
        ["plugin_replay"]
    );

    let filter = declutter.filterset.expect("some packages run a part");
    assert!(filter.contains("package(=astral-tools)"), "{filter}");
    assert!(
        filter.contains("(package(=astral-core) & (test(/^(addon_targets|"),
        "{filter}"
    );
}

#[test]
fn an_addon_compiled_into_the_app_tests_everything_made_of_it() {
    let internal = selected(&["packages/addons/internal/debug/main.lua"]);

    assert_eq!(internal.scope["astral-lua"], None);
    assert_eq!(internal.scope["astral-core"], None);
}

#[test]
fn a_changed_crate_runs_all_its_tests() {
    let both = selected(&[
        "crates/core/src/lib.rs",
        "packages/addons/plugins/valid-user/main.lua",
    ]);

    assert_eq!(both.scope["astral-core"], None);
    assert_eq!(tests_of(&both, "astral-lsp"), ["coverage", "patterns"]);

    let code = selected(&["crates/tools/cli/lint.rs"]);
    assert_eq!(code.packages(), ["astral-tools"]);
    assert_eq!(code.filterset, None);
}

#[test]
fn docs_change_skips_the_tests() {
    assert!(
        selected(&["docs/plugins.md", "README.md"])
            .packages()
            .is_empty()
    );
}

#[test]
fn studio_tests_wait_for_studio_changes() {
    let tested = |path: &str| selected(&[path]).scope.contains_key("astral-studio");

    assert!(!tested("crates/lua/src/enums.rs"));
    assert!(tested("crates/studio/src/lib.rs"));
}

const NO_TESTS_OF_THE_CRATE: [&str; 4] = ["benches/", "examples/", "fuzz/", "proofs/"];

/// What crates read through `astral-supply`, and the files that decide it.
const SUPPLIED: [(&str, &str); 5] = [
    ("LANGUAGES", "crates/base/i18n"),
    ("INTERNAL_ADDONS", "packages/addons/internal"),
    (
        "API|kept_api|astral_supply::api",
        "packages/sdk/library/astral.lua",
    ),
    ("PERMISSIONS", "packages/sdk/permissions.toml"),
    ("INTRODUCED", "packages/sdk/introduced.toml"),
];

type Listed = (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>);

fn existing(path: &str) -> Option<String> {
    let known = match path.split_once('{') {
        Some((start, _)) => start.rsplit_once('/')?.0,
        None => path,
    }
    .trim_end_matches('/');

    repo::exists(known).then(|| known.to_owned())
}

fn without_nested(paths: &BTreeSet<String>) -> BTreeSet<String> {
    paths
        .iter()
        .filter(|path| {
            !paths
                .iter()
                .any(|outer| path.starts_with(&format!("{outer}/")))
        })
        .cloned()
        .collect()
}

fn supplied<'a>(source: &'a str, folder: &'a str) -> impl Iterator<Item = String> + 'a {
    SUPPLIED
        .iter()
        .filter(move |(names, path)| {
            source.contains("astral_supply")
                && !path.starts_with(folder)
                && regex::Regex::new(&format!(r"\b(?:{names})\b"))
                    .expect("pattern")
                    .is_match(source)
        })
        .map(|(_, path)| (*path).to_owned())
}

#[test]
fn a_crate_reads_what_it_takes_from_the_supply() {
    let read = |source: &str| supplied(source, "crates/lua/").collect::<Vec<_>>();

    assert_eq!(
        read("use astral_supply::{PERMISSIONS, kept_api};"),
        [
            "packages/sdk/library/astral.lua",
            "packages/sdk/permissions.toml"
        ]
    );
    assert!(read("const PERMISSIONS: &str = \"\";").is_empty());
    assert!(
        supplied("astral_supply::LANGUAGES", "crates/base/")
            .next()
            .is_none()
    );
}

fn named_folders(folder: &str) -> Listed {
    let regex = |pattern: &str| regex::Regex::new(pattern).expect("pattern");
    let top = "(?:packages|docs|apps|keys|vendor)";
    let whole = regex(&format!(
        r#""(?:\{{\}}|/)*(?:\.\./)*({top}/[^"\s]*)"|join\("({top})"\)"#
    ));
    let outside = regex(&format!(r#""/?(?:\.\./)+({top}(?:/[^"\s]*)?)""#));
    let parts = regex(r"path\(&\[([^\]]*)\]");
    let part = regex(r#""([^"]+)""#);
    let first = regex(&format!("^{top}(?:/|$)"));
    let mut compiled = BTreeSet::new();
    let mut tests: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for path in repo::tracked_files(&[&format!("{folder}*.rs")]).expect("sources") {
        let inside = path.strip_prefix(folder).expect("inside the crate");

        if NO_TESTS_OF_THE_CRATE
            .iter()
            .any(|other| inside.starts_with(other))
        {
            continue;
        }

        let source = std::fs::read_to_string(repo::path(&[&path])).expect("source");

        let Some(test) = inside.strip_prefix("tests/") else {
            compiled.extend(
                outside
                    .captures_iter(&source)
                    .filter_map(|found| existing(&found[1]))
                    .chain(supplied(&source, folder)),
            );
            continue;
        };

        let joined = parts.captures_iter(&source).map(|found| {
            part.captures_iter(&found[1])
                .map(|name| name[1].to_owned())
                .collect::<Vec<_>>()
                .join("/")
        });
        let read: BTreeSet<String> = whole
            .captures_iter(&source)
            .filter_map(|found| Some(found.get(1).or_else(|| found.get(2))?.as_str().to_owned()))
            .chain(joined.filter(|path| first.is_match(path)))
            .filter_map(|path| existing(&path))
            .collect();

        if !read.is_empty() {
            let name = test.split('/').next().unwrap_or(test);
            tests
                .entry(name.trim_end_matches(".rs").to_owned())
                .or_default()
                .extend(read);
        }
    }

    (
        without_nested(&compiled),
        tests
            .into_iter()
            .map(|(name, read)| (name, without_nested(&read)))
            .collect(),
    )
}

fn listed_folders(manifest: &toml::Table) -> Listed {
    let listed = manifest["package"]
        .get("metadata")
        .and_then(|metadata| metadata.get("repository"));

    let folders = |value: &toml::Value| -> BTreeSet<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|folder| folder.as_str().map(str::to_owned))
            .collect()
    };

    (
        listed
            .and_then(|listed| listed.get("compiles"))
            .map(folders)
            .unwrap_or_default(),
        listed
            .and_then(|listed| listed.get("tests"))
            .and_then(toml::Value::as_table)
            .into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), folders(value)))
            .collect(),
    )
}

#[test]
fn every_crate_lists_the_repository_folders_its_tests_read() {
    let workspace: toml::Table = std::fs::read_to_string(repo::path(&["Cargo.toml"]))
        .expect("Cargo.toml")
        .parse()
        .expect("a manifest");
    let members = workspace["workspace"]["members"]
        .as_array()
        .expect("members");
    let mut listing = 0;

    for folder in members.iter().filter_map(toml::Value::as_str) {
        if folder == "crates/tools" {
            continue;
        }

        let manifest: toml::Table =
            std::fs::read_to_string(repo::path(&[]).join(Path::new(folder)).join("Cargo.toml"))
                .expect("a manifest")
                .parse()
                .expect("a manifest");
        let named = named_folders(&format!("{folder}/"));
        listing += usize::from(!named.1.is_empty());

        assert_eq!(
            listed_folders(&manifest),
            named,
            "[package.metadata.repository] of {folder} (left) must list what its sources and tests read (right)"
        );
    }

    assert!(listing > 0);
}
