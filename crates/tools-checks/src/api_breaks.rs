use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::LazyLock;

use astral_core::plugins::package::ApiVersion;
use astral_lint::flow::sdk::{Function, Param, Sdk, signature_params, split_top};
use astral_tools_build::{git_blobs, repo};
use regex::Regex;

use crate::api_floor;
use crate::lua_casing::strip_lua_text;

static ENUM_ALIAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\blocal\s+(\w+)\s*(?::\s*[\w.]+\s*)?=\s*(astral\.[A-Z]\w*)\b")
        .expect("alias pattern")
});

static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(astral\.[A-Z]\w*|[A-Za-z_]\w*)\.([A-Za-z_]\w*)\b").expect("member pattern")
});

static PLAIN_ALIAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^---@alias (astral\.\w+) ([\w.]+)$").expect("plain alias pattern")
});

static NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bastral\.[A-Z]\w*\b").expect("type name pattern"));

/// The library with every type that is only another name for one type written as that type, such as an ID as
/// a string. A plugin cannot tell the two apart.
pub fn without_other_names(library: &str) -> String {
    let aliases: BTreeMap<&str, &str> = PLAIN_ALIAS
        .captures_iter(library)
        .filter_map(|found| Some((found.get(1)?.as_str(), found.get(2)?.as_str())))
        .collect();

    let meant = |name: &str| {
        let mut current = name;

        for _ in 0..aliases.len() {
            match aliases.get(current) {
                Some(next) => current = next,
                None => break,
            }
        }

        current.to_owned()
    };

    library
        .split_inclusive('\n')
        .map(|line| {
            if line.starts_with("---@") && !line.starts_with("---@alias") {
                NAMED
                    .replace_all(line, |found: &regex::Captures| meant(&found[0]))
                    .into_owned()
            } else {
                line.to_owned()
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Removed,
    ParamRemoved(String),
    ParamRequired(String),
    ParamKind {
        param: String,
        before: String,
        after: String,
    },
    Returns {
        before: String,
        after: String,
    },
    FieldRemoved(String),
    MemberRemoved(String),
    PermissionChanged {
        before: String,
        after: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Break {
    pub name: String,
    pub change: Change,
}

impl fmt::Display for Break {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = &self.name;

        match &self.change {
            Change::Removed => write!(out, "{name} was removed"),
            Change::ParamRemoved(param) => write!(out, "{name} lost its parameter {param}"),
            Change::ParamRequired(param) => write!(out, "{name} now requires {param}"),
            Change::ParamKind {
                param,
                before,
                after,
            } => write!(out, "{name} takes {after} for {param} instead of {before}"),
            Change::Returns { before, after } => {
                write!(out, "{name} returns {after} instead of {before}")
            }
            Change::FieldRemoved(field) => write!(out, "{name} lost its field {field}"),
            Change::MemberRemoved(member) => write!(out, "{name}.{member} was removed"),
            Change::PermissionChanged { before, after } => {
                write!(
                    out,
                    "{name} needs the permission {after} instead of {before}"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Broken,
    Installed,
    Possible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affected {
    pub plugin: String,
    pub file: String,
    pub line: usize,
    pub change: String,
    pub state: State,
}

#[derive(Debug, Clone, Default)]
pub struct Plugin {
    pub id: String,
    pub min_api: ApiVersion,
    pub sources: Vec<(String, String)>,
}

fn kinds(kind: &str, optional: bool) -> BTreeSet<String> {
    let optional = optional || kind.ends_with('?');
    let mut found: BTreeSet<String> = split_top(kind.trim_end_matches('?'), '|')
        .into_iter()
        .map(|part| part.trim_end_matches('?').to_owned())
        .collect();

    if optional {
        found.insert("nil".into());
    }

    found
}

fn fields_of(kind: &str, sdk: &Sdk) -> Option<Vec<Param>> {
    match kind
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
    {
        Some(inline) if !inline.trim_start().starts_with('[') => {
            Some(signature_params(&format!("({inline})")))
        }
        Some(_) => None,
        None => sdk.class(kind).cloned(),
    }
}

fn may_omit(field: &Param) -> bool {
    field.optional || field.kind.ends_with('?')
}

fn takes_table(before: &str, base: &Sdk, after: &str, head: &Sdk) -> bool {
    let (Some(before), Some(after)) = (fields_of(before, base), fields_of(after, head)) else {
        return false;
    };

    before.iter().all(|field| {
        after
            .iter()
            .any(|now| now.name == field.name && accepts(now, head, field, base))
    }) && after.iter().filter(|field| !may_omit(field)).all(|field| {
        before
            .iter()
            .any(|old| old.name == field.name && !may_omit(old))
    })
}

fn accepts(after: &Param, head: &Sdk, before: &Param, base: &Sdk) -> bool {
    let after_kinds = kinds(&after.kind, true);

    after_kinds.contains("any")
        || kinds(&before.kind, true).iter().all(|kind| {
            after_kinds.contains(kind)
                || (kind.starts_with('{')
                    && after_kinds
                        .iter()
                        .any(|now| takes_table(kind, base, now, head)))
        })
}

fn returned(function: &Function) -> String {
    function.returns.clone().unwrap_or_else(|| "nothing".into())
}

fn returns_the_same(before: &Function, after: &Function) -> bool {
    match (&before.returns, &after.returns) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(before), Some(after)) => {
            let before = kinds(before, false);

            before.contains("any") || kinds(after, false).is_subset(&before)
        }
    }
}

fn signature_changes(before: &Function, base: &Sdk, after: &Function, head: &Sdk) -> Vec<Change> {
    let mut found = Vec::new();

    for (at, param) in before.params.iter().enumerate() {
        let Some(now) = after.params.get(at) else {
            found.push(Change::ParamRemoved(param.name.clone()));
            continue;
        };

        if param.optional && !now.optional {
            found.push(Change::ParamRequired(now.name.clone()));
        }

        if param.is_typed && !accepts(now, head, param, base) {
            found.push(Change::ParamKind {
                param: now.name.clone(),
                before: param.kind.clone(),
                after: now.kind.clone(),
            });
        }
    }

    found.extend(
        after
            .params
            .iter()
            .skip(before.params.len())
            .filter(|param| !param.optional && param.name != "...")
            .map(|param| Change::ParamRequired(param.name.clone())),
    );

    if !returns_the_same(before, after) {
        found.push(Change::Returns {
            before: returned(before),
            after: returned(after),
        });
    }

    found
}

fn permissions_of(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once(" = "))
        .filter(|(key, _)| key.starts_with('"'))
        .map(|(key, value)| {
            (
                key.trim_matches('"').to_owned(),
                value.trim().trim_matches('"').to_owned(),
            )
        })
        .collect()
}

pub fn breaks(
    base: &Sdk,
    head: &Sdk,
    base_permissions: &str,
    head_permissions: &str,
) -> Vec<Break> {
    let mut found = Vec::new();
    let mut add = |name: &str, change: Change| {
        found.push(Break {
            name: name.to_owned(),
            change,
        });
    };

    for (path, before) in &base.functions {
        match head.function(path) {
            None => add(path, Change::Removed),
            Some(after) => {
                for change in signature_changes(before, base, after, head) {
                    add(path, change);
                }
            }
        }
    }

    for before in base.enums.values() {
        let Some(after) = head.enum_at(&before.path) else {
            add(&before.path, Change::Removed);
            continue;
        };

        for member in before
            .members
            .iter()
            .filter(|member| !after.members.contains(member))
        {
            add(&before.path, Change::MemberRemoved(member.clone()));
        }
    }

    for (class, before) in &base.classes {
        let after = head.class(class);

        for field in before {
            if !after.is_some_and(|fields| fields.iter().any(|kept| kept.name == field.name)) {
                add(class, Change::FieldRemoved(field.name.clone()));
            }
        }
    }

    let before = permissions_of(base_permissions);

    for (name, after) in permissions_of(head_permissions) {
        let previous = before.get(&name).cloned();

        if exists(head, &name) && exists(base, &name) && previous.as_ref() != Some(&after) {
            add(
                &name,
                Change::PermissionChanged {
                    before: previous.unwrap_or_else(|| "none".into()),
                    after,
                },
            );
        }
    }

    found
}

fn exists(sdk: &Sdk, name: &str) -> bool {
    sdk.function(name).is_some()
        || name.rsplit_once('.').is_some_and(|(path, member)| {
            sdk.enum_at(path)
                .is_some_and(|found| found.members.iter().any(|known| known == member))
        })
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
}

fn only_method<'a>(sdk: &'a Sdk, method: &str) -> Option<&'a str> {
    let mut owners = sdk.functions.keys().filter(|path| path.ends_with(method));
    let owner = owners.next()?;

    (owners.next().is_none()
        && !sdk
            .classes
            .values()
            .flatten()
            .any(|field| field.name == method[1..]))
    .then_some(owner.as_str())
}

fn calls(code: &str, sdk: &Sdk) -> Vec<(usize, String)> {
    api_floor::CALL
        .captures_iter(code)
        .filter_map(|capture| {
            let line = line_of(code, capture.get(0)?.start());
            let name = api_floor::first_group(&capture);

            let path = if name.starts_with(':') {
                only_method(sdk, &name)?.to_owned()
            } else {
                name
            };

            Some((line, path))
        })
        .collect()
}

fn members(code: &str) -> Vec<(usize, String, String)> {
    let aliases: BTreeMap<&str, &str> = ENUM_ALIAS
        .captures_iter(code)
        .filter_map(|capture| Some((capture.get(1)?.as_str(), capture.get(2)?.as_str())))
        .collect();

    MEMBER
        .captures_iter(code)
        .filter_map(|capture| {
            let owner = capture.get(1)?;
            let path = if owner.as_str().starts_with("astral.") {
                owner.as_str()
            } else {
                aliases.get(owner.as_str())?
            };

            Some((
                line_of(code, owner.start()),
                path.to_owned(),
                capture[2].to_owned(),
            ))
        })
        .collect()
}

fn mentions(function: &Function, class: &str) -> bool {
    let names = |kind: &str| {
        kind.split(|character: char| {
            !(character.is_alphanumeric() || character == '_' || character == '.')
        })
        .any(|part| part == class)
    };

    function.params.iter().any(|param| names(&param.kind))
        || function.returns.as_deref().is_some_and(names)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub line: usize,
    pub change: String,
    pub certain: bool,
}

pub fn uses(source: &str, breaks: &[Break], base: &Sdk) -> Vec<Use> {
    let code = strip_lua_text(source);
    let calls = calls(&code, base);
    let members = members(&code);
    let mut found = Vec::new();

    for broken in breaks {
        let certain = !matches!(broken.change, Change::FieldRemoved(_));

        let lines: BTreeSet<usize> = match &broken.change {
            Change::MemberRemoved(member) => members
                .iter()
                .filter(|(_, path, used)| path == &broken.name && used == member)
                .map(|(line, _, _)| *line)
                .collect(),
            Change::FieldRemoved(_) => calls
                .iter()
                .filter(|(_, path)| {
                    base.function(path)
                        .is_some_and(|function| mentions(function, &broken.name))
                })
                .map(|(line, _)| *line)
                .take(1)
                .collect(),
            _ => calls
                .iter()
                .filter(|(_, path)| path == &broken.name)
                .map(|(line, _)| *line)
                .chain(
                    members
                        .iter()
                        .filter(|(_, path, member)| {
                            broken.name.strip_prefix(path.as_str()).is_some_and(|rest| {
                                rest.is_empty() || rest.strip_prefix('.') == Some(member)
                            })
                        })
                        .map(|(line, _, _)| *line),
                )
                .collect(),
        };

        found.extend(lines.into_iter().map(|line| Use {
            line,
            change: broken.to_string(),
            certain,
        }));
    }

    found.sort_by_key(|used| used.line);
    found
}

fn still_missing(broken: &Break) -> bool {
    matches!(broken.change, Change::Removed | Change::MemberRemoved(_))
}

fn uses_in(plugin: &Plugin, breaks: &[Break], base: &Sdk) -> Vec<(String, Use)> {
    plugin
        .sources
        .iter()
        .flat_map(|(file, source)| {
            uses(source, breaks, base)
                .into_iter()
                .map(|used| (file.clone(), used))
        })
        .collect()
}

pub fn affected(
    breaks: &[Break],
    base: &Sdk,
    current: &[Plugin],
    released: &[Plugin],
    head_version: ApiVersion,
) -> Vec<Affected> {
    let mut found = Vec::new();
    let mut add = |plugin: &Plugin, file: String, used: Use, state: State| {
        found.push(Affected {
            plugin: plugin.id.clone(),
            file,
            line: used.line,
            change: used.change,
            state: if used.certain { state } else { State::Possible },
        });
    };
    let missing: Vec<Break> = breaks
        .iter()
        .filter(|broken| still_missing(broken))
        .cloned()
        .collect();

    for plugin in current {
        let relevant = if plugin.min_api >= head_version {
            missing.as_slice()
        } else {
            breaks
        };

        for (file, used) in uses_in(plugin, relevant, base) {
            add(plugin, file, used, State::Broken);
        }
    }

    for plugin in released {
        for (file, used) in uses_in(plugin, breaks, base) {
            add(plugin, file, used, State::Installed);
        }
    }

    found
}

fn plugin_of(manifest: &str, sources: Vec<(String, String)>) -> Option<Plugin> {
    Some(Plugin {
        id: api_floor::identifier_of(manifest)?,
        min_api: api_floor::declared(manifest),
        sources,
    })
}

const FOLDERS: [&str; 2] = ["packages/addons/plugins", "packages/addons/internal"];

fn plugins_from(files: &[String], read: impl Fn(&str) -> Option<String>) -> Vec<Plugin> {
    let folders: BTreeSet<&str> = files
        .iter()
        .filter_map(|file| file.strip_suffix("/manifest.toml"))
        .collect();

    folders
        .into_iter()
        .filter_map(|folder| {
            let prefix = format!("{folder}/");
            let sources = files
                .iter()
                .filter(|file| {
                    file.starts_with(&prefix)
                        && file.rsplit('.').next() == Some("lua")
                        && !file.contains("/tests/")
                })
                .filter_map(|file| Some((file.clone(), read(file)?)))
                .collect();

            plugin_of(&read(&format!("{folder}/manifest.toml"))?, sources)
        })
        .collect()
}

pub fn current_plugins() -> Result<Vec<Plugin>, String> {
    let files = repo::tracked_files(&FOLDERS)?;

    Ok(plugins_from(&files, |file| {
        repo::read(&repo::path(&[file])).ok()
    }))
}

pub fn released_plugins(reference: &str) -> Result<Vec<Plugin>, String> {
    let listed = repo::git(&[
        "ls-tree",
        "-r",
        "--name-only",
        reference,
        FOLDERS[0],
        FOLDERS[1],
    ])?;
    let files: Vec<String> = listed.lines().map(str::to_owned).collect();

    Ok(plugins_from(&files, |file| {
        git_blobs::text(reference, file)
    }))
}

pub fn table(breaks: &[Break], affected: &[Affected]) -> String {
    let changes: String = breaks
        .iter()
        .map(|broken| format!("- {broken}\n"))
        .collect();
    let rows: String = affected
        .iter()
        .map(|row| {
            let state = match row.state {
                State::Broken => "breaks",
                State::Installed => "installed copies break until they update",
                State::Possible => "may be affected",
            };

            format!(
                "| {} | {}:{} | {} | {state} |\n",
                row.plugin,
                row.file,
                row.line,
                row.change.replace('|', "\\|")
            )
        })
        .collect();

    if rows.is_empty() {
        return format!(
            "### Breaking API changes\n\n{changes}\nNo plugin in this repository needs a change.\n"
        );
    }

    format!(
        "### Breaking API changes\n\n{changes}\n| Plugin | Where | Change | Result |\n| --- | --- | --- | --- |\n{rows}"
    )
}
