use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use astral_core::plugins::package::ApiVersion;
use astral_lint::effects::waiting_hooks;
use astral_lint::language::newest_syntax;
use regex::Regex;

use crate::lua_casing::strip_lua_text;
use astral_tools_build::{problems, repo};

const PLUGINS: &str = "packages/addons/plugins/";

static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:function (astral(?:\.[a-z][a-z0-9_]*)+)\(|(astral\.[A-Z][A-Za-z]*) = |(astral(?:\.[a-z][a-z0-9_]*)+) = nil$|function [A-Za-z_.]+(:[a-z_]+)\()",
    )
    .expect("declaration pattern")
});

pub(crate) static CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(astral(?:\.[a-z][a-z0-9_]*)+)\s*\(|\b(astral\.[A-Z][A-Za-z]*)\b|\b(astral\.json\.null)\b|(:[a-z_]+)\s*\(",
    )
    .expect("call pattern")
});

pub(crate) fn first_group(capture: &regex::Captures) -> String {
    (1..capture.len())
        .find_map(|group| capture.get(group))
        .map(|found| found.as_str().to_owned())
        .unwrap_or_default()
}

static MIN_API: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)^min_api_version[ \t]*=[ \t]*"([^"]*)"[ \t]*$"#).expect("min api pattern")
});

static VERSION_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^version\s*=.*$").expect("version pattern"));

const API_SOURCE: &str = "crates/lua/src/lib.rs";

const SDK_PATH: &str = "packages/sdk/library/astral.lua";

static API_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"ApiVersion::new\((\d+),\s*(\d+),\s*(\d+)\)").expect("api version pattern")
});

const WAITING_HOOK_API: ApiVersion = ApiVersion::new(0, 37, 0);
const WAITING_HOOK: &str = "a hook that waits with astral.await";

pub struct Snapshot {
    pub api: ApiVersion,
    pub sdk: String,
}

static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^---@field ([a-z_]+) ").expect("field pattern"));

fn declared_functions(sdk: &str) -> BTreeSet<String> {
    let names: Vec<String> = sdk
        .lines()
        .filter_map(|line| DECLARATION.captures(line))
        .map(|capture| first_group(&capture))
        .collect();
    let fields: BTreeSet<&str> = FIELD
        .captures_iter(sdk)
        .filter_map(|capture| capture.get(1))
        .map(|name| name.as_str())
        .collect();

    names
        .iter()
        .filter(|name| match name.strip_prefix(':') {
            Some(method) => {
                !fields.contains(method) && names.iter().filter(|other| other == name).count() == 1
            }
            None => true,
        })
        .cloned()
        .collect()
}

pub fn api_of(source: &str) -> Option<ApiVersion> {
    let capture = API_VERSION.captures(source)?;

    Some(ApiVersion::new(
        capture[1].parse().ok()?,
        capture[2].parse().ok()?,
        capture[3].parse().ok()?,
    ))
}

fn after_releases(released: &[Snapshot], current: ApiVersion) -> ApiVersion {
    released
        .iter()
        .map(|snapshot| snapshot.api)
        .max()
        .map_or(current, |newest| newest.next_feature().min(current))
}

/// The lowest API that can have brought what a release declares. Old betas get deleted, so a function may be
/// older than the first release left that has it, by all the versions missing before that release.
fn earliest_possible(released: &[Snapshot], api: ApiVersion) -> ApiVersion {
    released
        .iter()
        .map(|snapshot| snapshot.api)
        .filter(|older| *older < api)
        .max()
        .map_or_else(ApiVersion::default, |older| api.min(older.next_feature()))
}

pub fn introduced(released: &[Snapshot], current: &Snapshot) -> BTreeMap<String, ApiVersion> {
    let unreleased = after_releases(released, current.api);
    let mut found: BTreeMap<String, ApiVersion> = declared_functions(&current.sdk)
        .into_iter()
        .map(|name| (name, unreleased))
        .collect();

    for snapshot in released {
        let floor = earliest_possible(released, snapshot.api);

        for name in declared_functions(&snapshot.sdk) {
            if let Some(version) = found.get_mut(&name) {
                *version = (*version).min(floor);
            }
        }
    }

    found
}

fn blob_at(repository: &gix::Repository, tag: &str, path: &str) -> Option<String> {
    let tree = repository
        .find_reference(&format!("refs/tags/{tag}"))
        .ok()?
        .peel_to_tree()
        .ok()?;
    let entry = tree.lookup_entry_by_path(path).ok()??;
    let blob = entry.object().ok()?;

    (blob.kind == gix::object::Kind::Blob).then(|| String::from_utf8_lossy(&blob.data).into_owned())
}

fn release_tags(repository: &gix::Repository) -> Result<Vec<String>, String> {
    let references = repository
        .references()
        .map_err(|error| format!("Failed to read tags: {error}"))?;
    let mut tags: Vec<String> = references
        .tags()
        .map_err(|error| format!("Failed to read tags: {error}"))?
        .filter_map(Result::ok)
        .map(|reference| reference.name().shorten().to_string())
        .filter(|name| name.starts_with("v0."))
        .collect();
    tags.sort();

    Ok(tags)
}

fn released_snapshots() -> Result<Vec<Snapshot>, String> {
    let repository = gix::open(repo::path(&[]))
        .map_err(|error| format!("Failed to open the repository: {error}"))?;

    let published = crate::releases::published();

    Ok(
        crate::releases::shipped(release_tags(&repository)?, published.as_ref())
            .iter()
            .filter_map(|tag| {
                let blob = |path: &str| blob_at(&repository, tag, path);
                let api = blob(API_SOURCE)?;

                Some(Snapshot {
                    api: api_of(&api)?,
                    sdk: blob(SDK_PATH)?,
                })
            })
            .collect(),
    )
}

pub fn introduced_now() -> Result<BTreeMap<String, ApiVersion>, String> {
    let recorded = repo::read(&repo::path(&[crate::introduced::FILE]))?;

    Ok(crate::introduced::no_later_than_recorded(
        introduced(&released_snapshots()?, &current_snapshot()?),
        &recorded,
    ))
}

fn current_snapshot() -> Result<Snapshot, String> {
    let source = repo::read(&repo::path(&[API_SOURCE]))?;

    Ok(Snapshot {
        api: api_of(&source).ok_or_else(|| format!("{API_SOURCE}: no API version"))?,
        sdk: repo::read(&repo::path(&[SDK_PATH]))?,
    })
}

fn waiting_hook(source: &str) -> Option<(ApiVersion, String)> {
    (!waiting_hooks(source, &|_| None).is_empty())
        .then(|| (WAITING_HOOK_API, WAITING_HOOK.to_owned()))
}

pub fn floor(
    sources: &[String],
    introduced: &BTreeMap<String, ApiVersion>,
) -> Option<(ApiVersion, String)> {
    sources
        .iter()
        .flat_map(|source| {
            let code = strip_lua_text(source);
            CALL.captures_iter(&code)
                .filter_map(|capture| {
                    let name = first_group(&capture);

                    introduced.get(&name).map(|version| (*version, name))
                })
                .chain(newest_syntax(source).and_then(|(version, word)| {
                    Some((ApiVersion::parse(version)?, word.to_owned()))
                }))
                .chain(waiting_hook(source))
                .collect::<Vec<_>>()
        })
        .max_by_key(|(version, _)| *version)
}

pub fn declared(manifest: &str) -> ApiVersion {
    MIN_API
        .captures(manifest)
        .and_then(|capture| ApiVersion::parse(&capture[1]))
        .unwrap_or_default()
}

pub fn raised(manifest: &str, version: ApiVersion) -> String {
    let line = format!("min_api_version = \"{version}\"");

    if MIN_API.is_match(manifest) {
        return MIN_API.replace(manifest, line.as_str()).into_owned();
    }

    match VERSION_LINE.find(manifest) {
        Some(found) => format!(
            "{}\n{line}{}",
            &manifest[..found.end()],
            &manifest[found.end()..]
        ),
        None => format!("{line}\n{manifest}"),
    }
}

pub fn raised_in_catalog(catalog: &str, identifier: &str, version: ApiVersion) -> String {
    let marker = format!("id = \"{identifier}\"\n");

    let Some(start) = catalog.find(&marker) else {
        return catalog.to_owned();
    };

    let end = catalog[start..]
        .find("\n\n")
        .map_or(catalog.len(), |offset| start + offset + 1);

    format!(
        "{}{}{}",
        &catalog[..start],
        raised(&catalog[start..end], version),
        &catalog[end..]
    )
}

pub(crate) fn identifier_of(manifest: &str) -> Option<String> {
    let table: toml::Table = toml::from_str(manifest).ok()?;

    Some(table.get("id")?.as_str()?.to_owned())
}

const PLUGIN_SCRIPTS: &str = "packages/addons/plugins/*.lua";

fn plugin_folders(files: &[String]) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|file| file.strip_prefix(PLUGINS))
        .filter_map(|rest| rest.split('/').next())
        .map(|folder| format!("{PLUGINS}{folder}"))
        .collect()
}

fn plugin_sources(folder: &str, scripts: &[String]) -> Result<Vec<String>, String> {
    scripts
        .iter()
        .filter(|file| {
            file.strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .filter(|file| !file.contains("/tests/"))
        .map(|file| repo::read(&repo::path(&[file])))
        .collect()
}

struct Shortfall {
    folder: String,
    manifest: String,
    needed: ApiVersion,
    call: String,
}

fn shortfalls(files: &[String]) -> Result<Vec<Shortfall>, String> {
    let introduced = introduced_now()?;
    let scripts = repo::tracked_files(&[PLUGIN_SCRIPTS])?;
    let mut found = Vec::new();

    for folder in plugin_folders(files) {
        let manifest_path = format!("{folder}/manifest.toml");

        let Ok(manifest) = repo::read(&repo::path(&[&manifest_path])) else {
            continue;
        };

        let Some((needed, call)) = floor(&plugin_sources(&folder, &scripts)?, &introduced) else {
            continue;
        };

        if needed > declared(&manifest) {
            found.push(Shortfall {
                folder,
                manifest,
                needed,
                call,
            });
        }
    }

    Ok(found)
}

pub fn check(files: &[String]) -> Result<(), String> {
    let problems: Vec<String> = shortfalls(files)?
        .into_iter()
        .map(|shortfall| {
            format!(
                "{}/manifest.toml: {} needs API {}; raise min_api_version (astral check --fix does it)",
                shortfall.folder, shortfall.call, shortfall.needed
            )
        })
        .collect();

    problems::report("plugin api floor", &problems)
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    let catalog_path = repo::path(&[repo::CATALOG]);
    let mut catalog = repo::read(&catalog_path)?;
    let original = catalog.clone();

    for shortfall in shortfalls(files)? {
        let path = repo::path(&[&format!("{}/manifest.toml", shortfall.folder)]);
        std::fs::write(&path, raised(&shortfall.manifest, shortfall.needed))
            .map_err(|error| format!("{}: {error}", shortfall.folder))?;

        if let Some(identifier) = identifier_of(&shortfall.manifest) {
            catalog = raised_in_catalog(&catalog, &identifier, shortfall.needed);
        }
    }

    if catalog != original {
        std::fs::write(&catalog_path, catalog)
            .map_err(|error| format!("{}: {error}", repo::CATALOG))?;
    }

    Ok(())
}

pub fn check_plugins() -> Result<(), String> {
    check(&repo::tracked_files(&[PLUGIN_SCRIPTS])?)
}
