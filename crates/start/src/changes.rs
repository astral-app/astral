use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::repo::{self, strings};
use crate::repository_tests::{self, RepositoryReads, TestScope};

const LOCKFILE: &str = "Cargo.lock";

const WHOLE_WORKSPACE: [&str; 6] = [
    "Cargo.toml",
    "rust-toolchain.toml",
    "rust-toolchain",
    "clippy.toml",
    ".cargo/",
    ".github/actions/whizzler/",
];

fn git_lines(arguments: &[&str]) -> Option<Vec<String>> {
    repo::git(arguments).ok().map(|text| {
        text.lines()
            .map(str::to_owned)
            .filter(|line| !line.is_empty())
            .collect()
    })
}

fn base_commit() -> Option<String> {
    if let Ok(base) = std::env::var("ASTRAL_BASE")
        && !base.trim().is_empty()
        && base.trim().bytes().any(|byte| byte != b'0')
    {
        return Some(base.trim().to_owned());
    }

    git_lines(&["merge-base", "HEAD", "origin/main"])?
        .into_iter()
        .next()
}

pub fn changed_files() -> Option<Vec<String>> {
    if std::env::var("ASTRAL_FULL").as_deref() == Ok("1") {
        return None;
    }

    let base = base_commit()?;
    let mut files: BTreeSet<String> = git_lines(&["diff", "--name-only", &base])?
        .into_iter()
        .collect();
    files.extend(git_lines(&["ls-files", "--others", "--exclude-standard"])?);

    Some(files.into_iter().collect())
}

/// Whether the change touches anything a check reads. Everything counts as touched where there is nothing to compare with.
pub fn touches(starts: &[&str]) -> bool {
    changed_files().is_none_or(|files| {
        files
            .iter()
            .any(|file| starts.iter().any(|start| file.starts_with(start)))
    })
}

pub fn dependencies_changed(files: Option<&[String]>) -> bool {
    files.is_none_or(|files| {
        files.iter().any(|file| {
            file == "Cargo.lock"
                || file == "deny.toml"
                || file.ends_with("Cargo.toml")
                || file == ".config/hakari.toml"
        })
    })
}

const PLUGIN_ROOTS: [&str; 2] = ["packages/addons/plugins/", "packages/addons/internal/"];

const SHARED_BY_PLUGIN_TESTS: [&str; 5] = [
    "crates/",
    "packages/sdk/",
    "vendor/",
    "Cargo.lock",
    ".cargo/",
];

fn plugin_folder_of(file: &str) -> Option<&str> {
    PLUGIN_ROOTS.iter().find_map(|root| {
        file.strip_prefix(root)
            .and_then(|rest| rest.split_once('/'))
            .map(|(folder, _)| folder)
    })
}

pub fn changed_plugin_folders(files: Option<&[String]>) -> Option<BTreeSet<String>> {
    let files = files?;

    if files.iter().any(|file| {
        SHARED_BY_PLUGIN_TESTS
            .iter()
            .any(|shared| file.starts_with(shared))
    }) {
        return None;
    }

    Some(
        files
            .iter()
            .filter_map(|file| plugin_folder_of(file))
            .map(str::to_owned)
            .collect(),
    )
}

pub fn with_plugin_dependents(
    mut selected: BTreeSet<String>,
    plugins: &BTreeMap<String, (String, Vec<String>)>,
) -> BTreeSet<String> {
    loop {
        let selected_ids: BTreeSet<&String> = plugins
            .iter()
            .filter(|(folder, _)| selected.contains(*folder))
            .map(|(_, (id, _))| id)
            .collect();
        let dependents: Vec<String> = plugins
            .iter()
            .filter(|(folder, (_, depends))| {
                !selected.contains(*folder) && depends.iter().any(|id| selected_ids.contains(id))
            })
            .map(|(folder, _)| folder.clone())
            .collect();

        if dependents.is_empty() {
            return selected;
        }

        selected.extend(dependents);
    }
}

fn touches_whole_workspace(files: &[String]) -> bool {
    files.iter().any(|file| {
        WHOLE_WORKSPACE
            .iter()
            .any(|shared| file == shared || (shared.ends_with('/') && file.starts_with(shared)))
    })
}

struct Member {
    folder: String,
    dependencies: Vec<String>,
    reads: RepositoryReads,
}

fn members() -> Result<BTreeMap<String, Member>, String> {
    let root = repo::path(&[]);
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let bytes = repo::output_bytes(
        &root,
        &cargo,
        &strings(&["metadata", "--no-deps", "--format-version", "1"]),
    )?;
    let text = String::from_utf8(bytes).map_err(|error| format!("cargo metadata: {error}"))?;
    let metadata: Value =
        serde_json::from_str(&text).map_err(|error| format!("cargo metadata: {error}"))?;
    let root_text = format!("{}/", repo::text(&root));
    let mut members = BTreeMap::new();

    for package in metadata["packages"].as_array().into_iter().flatten() {
        let Some(name) = package["name"].as_str() else {
            continue;
        };

        let manifest = package["manifest_path"].as_str().unwrap_or_default();
        let folder = manifest
            .strip_prefix(&root_text)
            .and_then(|relative| relative.strip_suffix("Cargo.toml"))
            .unwrap_or_default()
            .to_owned();
        let dependencies = package["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|dependency| dependency["path"].is_string())
            .filter_map(|dependency| dependency["name"].as_str().map(str::to_owned))
            .collect();
        members.insert(
            name.to_owned(),
            Member {
                folder,
                dependencies,
                reads: RepositoryReads::of(package),
            },
        );
    }

    Ok(members)
}

fn with_dependents(
    changed: BTreeSet<String>,
    members: &BTreeMap<String, Member>,
) -> BTreeSet<String> {
    let mut selected = changed;

    loop {
        let before = selected.len();
        let dependents: Vec<String> = members
            .iter()
            .filter(|(_, member)| {
                member
                    .dependencies
                    .iter()
                    .any(|dependency| selected.contains(dependency))
            })
            .map(|(name, _)| name.clone())
            .collect();
        selected.extend(dependents);

        if selected.len() == before {
            return selected;
        }
    }
}

pub fn affected_packages(files: &[String]) -> Result<Option<Vec<String>>, String> {
    if touches_whole_workspace(files) {
        return Ok(None);
    }

    let members = members()?;
    let changed = members
        .iter()
        .filter(|(_, member)| changed_itself(Some(member), files))
        .map(|(name, _)| name.clone())
        .collect();

    Ok(reaching_changes(changed, files, &members))
}

fn reaching_changes(
    mut changed: BTreeSet<String>,
    files: &[String],
    members: &BTreeMap<String, Member>,
) -> Option<Vec<String>> {
    if files.iter().any(|file| file == LOCKFILE) {
        changed.extend(members_reaching_lockfile_changes()?);
    }

    Some(with_dependents(changed, members).into_iter().collect())
}

type LockedVersions = BTreeMap<String, BTreeSet<String>>;

fn locked_versions(text: &str) -> Option<LockedVersions> {
    let lock: toml::Table = toml::from_str(text).ok()?;
    let mut versions = LockedVersions::new();

    for package in lock.get("package")?.as_array()? {
        let name = package.get("name")?.as_str()?;
        let version = package.get("version")?.as_str()?;
        let checksum = package
            .get("checksum")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        versions
            .entry(name.to_owned())
            .or_default()
            .insert(format!("{version} {checksum}"));
    }

    Some(versions)
}

pub fn changed_locked_packages(before: &str, after: &str) -> Option<BTreeSet<String>> {
    let before = locked_versions(before)?;
    let after = locked_versions(after)?;
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();

    Some(
        names
            .into_iter()
            .filter(|name| before.get(*name) != after.get(*name))
            .cloned()
            .collect(),
    )
}

pub fn members_reaching(metadata: &Value, changed: &BTreeSet<String>) -> Option<BTreeSet<String>> {
    let names: BTreeMap<&str, &str> = metadata["packages"]
        .as_array()?
        .iter()
        .filter_map(|package| Some((package["id"].as_str()?, package["name"].as_str()?)))
        .collect();
    let graph: BTreeMap<&str, Vec<&str>> = metadata["resolve"]["nodes"]
        .as_array()?
        .iter()
        .filter_map(|node| {
            let dependencies = node["deps"]
                .as_array()?
                .iter()
                .filter_map(|dependency| dependency["pkg"].as_str())
                .collect();
            Some((node["id"].as_str()?, dependencies))
        })
        .collect();
    let mut reaching = BTreeSet::new();

    for member in metadata["workspace_members"].as_array()? {
        let member = member.as_str()?;
        let mut seen = BTreeSet::new();
        let mut queue = vec![member];

        while let Some(id) = queue.pop() {
            if !seen.insert(id) {
                continue;
            }

            if id != member && names.get(id).is_some_and(|name| changed.contains(*name)) {
                reaching.insert(names.get(member)?.to_string());
                break;
            }

            queue.extend(graph.get(id).into_iter().flatten());
        }
    }

    Some(reaching)
}

fn members_reaching_lockfile_changes() -> Option<BTreeSet<String>> {
    let base = base_commit()?;
    let before = repo::git(&["show", &format!("{base}:{LOCKFILE}")]).ok()?;
    let root = repo::path(&[]);
    let after = std::fs::read_to_string(root.join(LOCKFILE)).ok()?;
    let changed = changed_locked_packages(&before, &after)?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let bytes = repo::output_bytes(
        &root,
        &cargo,
        &strings(&["metadata", "--format-version", "1", "--locked"]),
    )
    .ok()?;
    let metadata: Value = serde_json::from_slice(&bytes).ok()?;

    members_reaching(&metadata, &changed)
}

const REPOSITORY_READER: &str = "astral-tools";
const OWN_CHANGES_ONLY: [&str; 1] = ["astral-studio"];

fn changed_itself(member: Option<&Member>, files: &[String]) -> bool {
    member.is_some_and(|member| {
        !member.folder.is_empty() && files.iter().any(|file| file.starts_with(&member.folder))
    })
}

fn reaches_repository_tests(file: &str) -> bool {
    !file.starts_with("docs/") && !file.ends_with(".md")
}

/// The packages whose tests a change can break and, per package, the test files that read a
/// changed file. A package whose code changed runs all its tests.
pub fn affected_tests(files: &[String]) -> Result<Option<SelectedTests>, String> {
    if touches_whole_workspace(files) {
        return Ok(None);
    }

    let members = members()?;
    let changed = members
        .iter()
        .filter(|(_, member)| {
            changed_itself(Some(member), files) || member.reads.compiles_any(files)
        })
        .map(|(name, _)| name.clone())
        .collect();

    let Some(mut packages) = reaching_changes(changed, files, &members) else {
        return Ok(None);
    };

    packages.retain(|name| {
        !OWN_CHANGES_ONLY.contains(&name.as_str())
            || members.get(name).is_some_and(|member| {
                changed_itself(Some(member), files) || member.reads.compiles_any(files)
            })
    });
    let outside_crates = files.iter().any(|file| {
        reaches_repository_tests(file)
            && !members
                .values()
                .any(|member| !member.folder.is_empty() && file.starts_with(&member.folder))
    });

    let mut scope: TestScope = members
        .iter()
        .map(|(name, member)| (name.clone(), Some(member.reads.tests_reading(files))))
        .filter(|(_, tests)| tests.as_ref().is_some_and(|names| !names.is_empty()))
        .collect();
    scope.extend(packages.into_iter().map(|name| (name, None)));

    if outside_crates {
        scope.insert(REPOSITORY_READER.to_owned(), None);
    }

    let filterset = repository_tests::filterset(&scope, |name| {
        members
            .get(name)
            .is_some_and(|member| member.reads.in_one_program)
    });

    Ok(Some(SelectedTests { scope, filterset }))
}

pub struct SelectedTests {
    pub scope: TestScope,
    pub filterset: Option<String>,
}

impl SelectedTests {
    pub fn packages(&self) -> Vec<String> {
        self.scope.keys().cloned().collect()
    }

    pub fn describe(&self) -> String {
        self.scope
            .iter()
            .map(|(package, tests)| match tests {
                None => package.clone(),
                Some(names) => format!("{package} ({})", names.join(", ")),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

const WORKSPACE_HACK_FOLDER: &str = "crates/workspace-hack/";

pub fn dependency_audit_folders() -> Result<Vec<String>, String> {
    Ok(members()?
        .into_values()
        .map(|member| member.folder)
        .filter(|folder| !folder.is_empty() && folder != WORKSPACE_HACK_FOLDER)
        .collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{
        changed_locked_packages, changed_plugin_folders, dependencies_changed, members_reaching,
        with_plugin_dependents,
    };

    const LOCK_BEFORE: &str = r#"
version = 4

[[package]]
name = "serde"
version = "1.0.0"
checksum = "aa"

[[package]]
name = "str0m"
version = "0.9.0"
checksum = "bb"
"#;

    const LOCK_AFTER: &str = r#"
version = 4

[[package]]
name = "serde"
version = "1.0.0"
checksum = "aa"

[[package]]
name = "str0m"
version = "0.9.1"
checksum = "cc"
"#;

    #[test]
    fn lockfile_diffs_name_only_the_bumped_packages() {
        assert_eq!(
            changed_locked_packages(LOCK_BEFORE, LOCK_AFTER),
            Some(["str0m".to_owned()].into())
        );
    }

    #[test]
    fn bumped_packages_select_the_members_that_reach_them() {
        let metadata = json!({
            "packages": [
                {"id": "core", "name": "astral-core"},
                {"id": "lua", "name": "astral-lua"},
                {"id": "rtc", "name": "str0m"},
                {"id": "serde", "name": "serde"},
            ],
            "workspace_members": ["core", "lua"],
            "resolve": {"nodes": [
                {"id": "core", "deps": [{"pkg": "lua"}, {"pkg": "rtc"}]},
                {"id": "lua", "deps": [{"pkg": "serde"}]},
                {"id": "rtc", "deps": [{"pkg": "serde"}]},
                {"id": "serde", "deps": []},
            ]},
        });

        assert_eq!(
            members_reaching(&metadata, &["str0m".to_owned()].into()),
            Some(["astral-core".to_owned()].into())
        );
        assert_eq!(
            members_reaching(&metadata, &["serde".to_owned()].into()),
            Some(["astral-core".to_owned(), "astral-lua".to_owned()].into())
        );
    }

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn shared_code_tests_every_plugin() {
        assert!(changed_plugin_folders(Some(&files(&["crates/lua/src/prelude.lua"]))).is_none());
        assert!(changed_plugin_folders(None).is_none());
    }

    #[test]
    fn plugin_changes_select_their_folders() {
        let selected = changed_plugin_folders(Some(&files(&[
            "packages/addons/plugins/dearrow/main.lua",
            "packages/addons/internal/debug/manifest.toml",
            "docs/plugins.md",
        ])));
        assert_eq!(
            selected,
            Some(["dearrow".to_owned(), "debug".to_owned()].into())
        );
    }

    #[test]
    fn dependents_follow_their_libraries() {
        let plugins = BTreeMap::from([
            ("lib".to_owned(), ("astral.lib".to_owned(), Vec::new())),
            (
                "user".to_owned(),
                ("astral.user".to_owned(), vec!["astral.lib".to_owned()]),
            ),
            (
                "chain".to_owned(),
                ("astral.chain".to_owned(), vec!["astral.user".to_owned()]),
            ),
            ("other".to_owned(), ("astral.other".to_owned(), Vec::new())),
        ]);
        let selected = with_plugin_dependents(["lib".to_owned()].into(), &plugins);
        assert_eq!(
            selected,
            ["chain".to_owned(), "lib".to_owned(), "user".to_owned()].into()
        );
    }

    #[test]
    fn audits_run_on_a_full_check() {
        assert!(dependencies_changed(None));
    }

    #[test]
    fn audits_run_when_dependencies_change() {
        for changed in ["Cargo.lock", "deny.toml", "crates/lua/Cargo.toml"] {
            assert!(dependencies_changed(Some(&files(&[changed]))), "{changed}");
        }
    }

    #[test]
    fn audits_skip_source_only_changes() {
        assert!(!dependencies_changed(Some(&files(&[
            "crates/lua/src/lib.rs",
            "docs/plugins.md"
        ]))));
    }
}
