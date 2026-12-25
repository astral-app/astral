use std::collections::BTreeSet;

use astral_core::plugins::package::ApiVersion;
use astral_lint::flow::sdk::Sdk;
use astral_tools_build::flags::Flags;
use astral_tools_build::repo;

use crate::api_breaks::{self, State};

const LIBRARY: &str = "packages/sdk/library/astral.lua";
const PERMISSIONS: &str = "packages/sdk/permissions.toml";
const VERSION_SOURCE: &str = "crates/lua/src/lib.rs";

/// Where older revisions kept the API version, newest layout first.
const LEGACY_VERSION_SOURCES: [&str; 2] = ["packages/lua/src/lib.rs", "packages/core/lua/mod.rs"];

const VERSION_MARKER: &str = "ApiVersion::new(";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ApiChanges {
    pub removed: Vec<String>,
    pub added: Vec<String>,
    pub changed: Vec<String>,
}

fn function_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("function ")?;
    let name = &rest[..rest.find('(')?];

    Some(format!("function {name}"))
}

fn enum_members(library: &str) -> Vec<String> {
    let mut members = Vec::new();
    let mut current: Option<&str> = None;

    for line in library.lines() {
        if let Some(name) = line.strip_prefix("---@enum ") {
            current = Some(name.trim());
            continue;
        }

        let Some(name) = current else { continue };
        let trimmed = line.trim();

        if trimmed.starts_with('}') {
            current = None;
        } else if let Some((member, _)) = trimmed.split_once(" = ")
            && !trimmed.starts_with("local ")
        {
            members.push(format!("enum {name}.{member}"));
        }
    }

    members
}

fn permission_entries(permissions: &str) -> Vec<String> {
    permissions
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .filter(|(key, _)| key.starts_with('"'))
        .map(|(key, value)| format!("permission {} = {}", key.trim_matches('"'), value.trim()))
        .collect()
}

pub fn surface(library: &str, permissions: &str) -> BTreeSet<String> {
    library
        .lines()
        .filter_map(function_name)
        .chain(enum_members(library))
        .chain(permission_entries(permissions))
        .collect()
}

const SEMVER_PARTS: usize = 3;

pub fn api_version(source: &str) -> Option<String> {
    let start = source.find(VERSION_MARKER)? + VERSION_MARKER.len();
    let arguments = &source[start..start + source[start..].find(')')?];
    let parts: Vec<&str> = arguments.split(',').map(str::trim).collect();

    (parts.len() == SEMVER_PARTS).then(|| parts.join("."))
}

pub fn changes(base: &BTreeSet<String>, head: &BTreeSet<String>) -> ApiChanges {
    ApiChanges {
        removed: base.difference(head).cloned().collect(),
        added: head.difference(base).cloned().collect(),
        changed: Vec::new(),
    }
}

pub fn verdict(changes: &ApiChanges, base_version: &str, head_version: &str) -> Result<(), String> {
    if changes.removed.is_empty() && changes.added.is_empty() && changes.changed.is_empty() {
        return Ok(());
    }

    let (Some(base), Some(head)) = (
        ApiVersion::parse(base_version),
        ApiVersion::parse(head_version),
    ) else {
        return Err(format!(
            "Failed to compare API versions {base_version} and {head_version}"
        ));
    };
    let wanted = base.next_feature();

    if head >= wanted {
        return Ok(());
    }

    let listed = changes
        .removed
        .iter()
        .map(|item| format!("  - {item}"))
        .chain(changes.added.iter().map(|item| format!("  + {item}")))
        .chain(changes.changed.iter().map(|item| format!("  ~ {item}")))
        .collect::<Vec<_>>()
        .join("\n");

    Err(format!(
        "the SDK changed since {base_version} but API_VERSION is {head_version}; new, changed or removed APIs bump the minor, so set it to at least {wanted} in {VERSION_SOURCE}:\n{listed}"
    ))
}

fn release_version(tag: &str) -> Option<Vec<u32>> {
    tag.strip_prefix('v')?
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

fn latest_release() -> Result<String, String> {
    let listed = repo::git(&["ls-remote", "--tags", "--refs", "origin", "v*"])?;
    let tags: Vec<String> = listed
        .lines()
        .filter_map(|line| {
            line.split_once("refs/tags/")
                .map(|(_, tag)| tag.trim().to_owned())
        })
        .collect();
    let published = crate::releases::published();

    crate::releases::shipped(tags, published.as_ref())
        .iter()
        .map(String::as_str)
        .filter_map(|tag| release_version(tag).map(|version| (version, tag.to_owned())))
        .max()
        .map(|(_, tag)| tag)
        .ok_or_else(|| "origin has no release tags".into())
}

fn ensure_available(reference: &str) -> Result<(), String> {
    if repo::git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{reference}^{{commit}}"),
    ])
    .is_ok()
    {
        return Ok(());
    }

    repo::git(&["fetch", "--quiet", "--depth=1", "origin", "tag", reference]).map(|_| ())
}

fn file_at(reference: &str, path: &str) -> Result<String, String> {
    repo::git(&["show", &format!("{reference}:{path}")])
}

fn version_of(source: &str, label: &str) -> Result<String, String> {
    api_version(source).ok_or_else(|| format!("Failed to read API_VERSION at {label}"))
}

fn report_breaks(
    breaks: &[api_breaks::Break],
    base_sdk: &Sdk,
    base: &str,
    head_version: &str,
) -> Result<(), String> {
    let affected = api_breaks::affected(
        breaks,
        base_sdk,
        &api_breaks::current_plugins()?,
        &api_breaks::released_plugins(base)?,
        ApiVersion::parse(head_version).unwrap_or_default(),
    );
    let table = api_breaks::table(breaks, &affected);
    println!("{table}");
    write_summary(&table)?;

    let broken: Vec<String> = affected
        .iter()
        .filter(|row| row.state == State::Broken)
        .map(|row| format!("{} {}:{}: {}", row.plugin, row.file, row.line, row.change))
        .collect();

    astral_tools_build::problems::report("plugins broken by API changes", &broken)
}

fn write_summary(table: &str) -> Result<(), String> {
    let path = astral_tools_build::flags::environment("GITHUB_STEP_SUMMARY");

    if path.is_empty() {
        return Ok(());
    }

    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, table.as_bytes()))
        .map_err(|error| format!("{path}: {error}"))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("api diff").string("base", "").parse(arguments)?;

    match arguments.first().map(String::as_str) {
        Some("diff") => {}
        _ => return Err("usage: api diff [--base <ref>]".into()),
    }

    let base = match flags.get("base") {
        reference if !reference.is_empty() => reference,
        _ => latest_release()?,
    };

    ensure_available(&base)?;
    let base_library = file_at(&base, LIBRARY)?;
    let base_permissions = file_at(&base, PERMISSIONS)?;
    let head_library = repo::read(&repo::path(&[LIBRARY]))?;
    let head_permissions = repo::read(&repo::path(&[PERMISSIONS]))?;
    let base_sdk = Sdk::parse(&base_library);
    let breaks = api_breaks::breaks(
        &Sdk::parse(&api_breaks::without_other_names(&base_library)),
        &Sdk::parse(&api_breaks::without_other_names(&head_library)),
        &base_permissions,
        &head_permissions,
    );
    let mut found = changes(
        &surface(&base_library, &base_permissions),
        &surface(&head_library, &head_permissions),
    );
    found.changed = breaks.iter().map(ToString::to_string).collect();
    let base_version = version_of(
        &file_at(&base, VERSION_SOURCE)
            .or_else(|_| file_at(&base, LEGACY_VERSION_SOURCES[0]))
            .or_else(|_| file_at(&base, LEGACY_VERSION_SOURCES[1]))?,
        &base,
    )?;
    let head_version = version_of(&repo::read(&repo::path(&[VERSION_SOURCE]))?, "HEAD")?;
    verdict(&found, &base_version, &head_version)?;
    println!(
        "API {base_version} ({base}) -> {head_version}: {} removed, {} added",
        found.removed.len(),
        found.added.len()
    );

    if breaks.is_empty() {
        return Ok(());
    }

    report_breaks(&breaks, &base_sdk, &base, &head_version)
}
