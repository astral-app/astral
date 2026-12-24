use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::ApiEntry;
use crate::analysis::{Analysis, FieldUse, Span, SymbolKind, analyse};

use crate::workspace::{
    Files, SETTINGS, locale_files, lua_files, module_file, toml_key, toml_string_value,
};

const SETTINGS_PREFIX: &str = "astral.settings.";
const TRANSLATE: &str = "astral.i18n.t";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Local(usize),
    Field { module: PathBuf, field: String },
    Astral(String),
    Module(PathBuf),
    Setting(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub span: Span,
}

pub struct Context<'a> {
    pub path: PathBuf,
    pub text: &'a str,
    pub root: Option<PathBuf>,
    pub files: Files<'a>,
    pub entries: &'a BTreeMap<String, ApiEntry>,
    pub sdk: Option<(PathBuf, &'a str)>,
    /// Whether to look only in the open file, not in the whole addon.
    pub is_one_file: bool,
}

impl Context<'_> {
    fn scope_files(&self) -> Vec<PathBuf> {
        match &self.root {
            Some(root) if !self.is_one_file => {
                let mut files = lua_files(root);

                if !files.contains(&self.path) {
                    files.push(self.path.clone());
                }

                files
            }
            _ => vec![self.path.clone()],
        }
    }

    pub fn module_source(&self, name: &str) -> Option<String> {
        self.files.read(&self.module(name)?)
    }

    fn analysed(&self, path: &Path) -> Option<(String, Analysis)> {
        let text = if path == self.path {
            self.text.to_owned()
        } else {
            self.files.read(path)?
        };

        let analysis = analyse(&text);
        Some((text, analysis))
    }

    fn module(&self, name: &str) -> Option<PathBuf> {
        Some(module_file(self.root.as_deref()?, name))
    }
}

fn span(start: usize, end: usize) -> Span {
    Span { start, end }
}

pub fn target_at(context: &Context, analysis: &Analysis, offset: usize) -> Option<Target> {
    for call in &analysis.calls {
        for (index, argument) in call.arguments.iter().enumerate() {
            let Some((key, content)) = &argument.string else {
                continue;
            };

            if !content.contains(offset) || index != 0 {
                continue;
            }

            let target = analysis.call_target(call);

            if call.path == "require" {
                return context.module(key).map(Target::Module);
            }

            if target.starts_with(SETTINGS_PREFIX) {
                return Some(Target::Setting(key.clone()));
            }

            if target == TRANSLATE {
                return Some(Target::Text(key.clone()));
            }
        }
    }

    if let Some(field) = analysis.field_at(offset)
        && let Some(table) = field.table
    {
        if let Some(module) = analysis.module_of(table) {
            return context.module(module).map(|module| Target::Field {
                module,
                field: field.field.clone(),
            });
        }

        if analysis.exported == Some(table) {
            return Some(Target::Field {
                module: context.path.clone(),
                field: field.field.clone(),
            });
        }

        if let Some(alias) = analysis.alias_of(table) {
            let path = format!("{alias}.{}", field.field);
            return context
                .entries
                .contains_key(&path)
                .then_some(Target::Astral(path));
        }
    }

    if let Some(symbol) = analysis.symbol_at(offset) {
        return Some(Target::Local(symbol));
    }

    let path = crate::path_at(context.text, offset);
    context
        .entries
        .contains_key(&path)
        .then_some(Target::Astral(path))
}

pub fn definition(context: &Context, analysis: &Analysis, target: &Target) -> Vec<Location> {
    let found = match target {
        Target::Local(symbol) => analysis.symbols.get(*symbol).map(|symbol| Location {
            path: context.path.clone(),
            span: symbol.definition,
        }),
        Target::Field { module, field } => field_definition(context, module, field),
        Target::Astral(path) => sdk_location(context, path),
        Target::Module(path) => path.is_file().then(|| Location {
            path: path.clone(),
            span: span(0, 0),
        }),
        Target::Setting(key) => setting_spans(context, key).into_iter().next(),
        Target::Text(key) => text_spans(context, key).into_iter().next(),
    };

    found.into_iter().collect()
}

fn field_definition(context: &Context, module: &Path, field: &str) -> Option<Location> {
    let (_, analysis) = context.analysed(module)?;

    let assigned = |exported_only: bool| {
        analysis.fields.iter().find(|use_| {
            use_.assigns
                && use_.field == field
                && (!exported_only || use_.table.is_some() && use_.table == analysis.exported)
        })
    };

    Some(Location {
        path: module.to_path_buf(),
        span: assigned(true)
            .or_else(|| assigned(false))
            .map_or(span(0, 0), |use_| use_.span),
    })
}

fn sdk_location(context: &Context, path: &str) -> Option<Location> {
    let (file, source) = context.sdk.as_ref()?;
    let mut candidate = path.to_owned();

    loop {
        let declaration = Regex::new(&format!(
            r"(?m)^(?:function {0}\(|{0} = )",
            regex::escape(&candidate)
        ))
        .ok()?;

        if let Some(found) = declaration.find(source) {
            let start = found.start() + found.as_str().find(candidate.as_str()).unwrap_or(0);
            return Some(Location {
                path: file.clone(),
                span: span(start, start + candidate.len()),
            });
        }

        let (parent, _) = candidate.rsplit_once('.')?;
        candidate = parent.to_owned();
    }
}

fn setting_spans(context: &Context, key: &str) -> Vec<Location> {
    let Some(root) = &context.root else {
        return Vec::new();
    };

    let path = root.join(SETTINGS);

    let Some(text) = context.files.read(&path) else {
        return Vec::new();
    };

    toml_string_value(&text, "key", key)
        .into_iter()
        .map(|(start, end)| Location {
            path: path.clone(),
            span: span(start, end),
        })
        .collect()
}

fn text_spans(context: &Context, key: &str) -> Vec<Location> {
    let Some(root) = &context.root else {
        return Vec::new();
    };

    locale_files(root)
        .into_iter()
        .filter_map(|path| {
            let text = context.files.read(&path)?;
            let (start, end) = toml_key(&text, key)?;
            Some(Location {
                path,
                span: span(start, end),
            })
        })
        .collect()
}

pub fn references(
    context: &Context,
    analysis: &Analysis,
    target: &Target,
    include_declaration: bool,
) -> Vec<Location> {
    let mut locations = match target {
        Target::Local(symbol) => analysis
            .occurrences(*symbol)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| include_declaration || *index > 0)
            .map(|(_, span)| Location {
                path: context.path.clone(),
                span,
            })
            .collect(),
        Target::Field { module, field } => {
            field_references(context, module, field, include_declaration)
        }
        Target::Astral(path) => astral_references(context, path),
        Target::Module(module) => key_references(context, |_, call, key| {
            call.path == "require" && context.module(key).as_ref() == Some(module)
        }),
        Target::Setting(key) => {
            let mut found = key_references(context, |analysis, call, used| {
                used == key && analysis.call_target(call).starts_with(SETTINGS_PREFIX)
            });

            if include_declaration {
                found.extend(setting_spans(context, key));
            }

            found
        }
        Target::Text(key) => {
            let mut found = key_references(context, |analysis, call, used| {
                used == key && analysis.call_target(call) == TRANSLATE
            });

            if include_declaration {
                found.extend(text_spans(context, key));
            }

            found
        }
    };

    locations
        .sort_by(|left, right| (&left.path, left.span.start).cmp(&(&right.path, right.span.start)));
    locations.dedup();
    locations
}

/// Every place in the open file that means the same as the one at `offset`.
pub fn highlights(context: &Context, offset: usize) -> Vec<Span> {
    let analysis = analyse(context.text);

    if let Some(target) = target_at(context, &analysis, offset) {
        return references(context, &analysis, &target, true)
            .into_iter()
            .filter(|location| location.path == context.path)
            .map(|location| location.span)
            .collect();
    }

    let Some(FieldUse {
        table: Some(table),
        field,
        ..
    }) = analysis.field_at(offset)
    else {
        return Vec::new();
    };

    analysis
        .fields
        .iter()
        .filter(|use_| use_.table == Some(*table) && use_.field == *field)
        .map(|use_| use_.span)
        .collect()
}

fn field_references(
    context: &Context,
    module: &Path,
    field: &str,
    include_declaration: bool,
) -> Vec<Location> {
    let mut locations = Vec::new();

    for path in context.scope_files() {
        let Some((_, analysis)) = context.analysed(&path) else {
            continue;
        };

        for use_ in analysis.fields.iter().filter(|use_| use_.field == field) {
            let Some(table) = use_.table else {
                continue;
            };

            let matches = if path == module {
                analysis.exported == Some(table)
            } else {
                analysis
                    .module_of(table)
                    .and_then(|name| context.module(name))
                    .is_some_and(|resolved| resolved == module)
            };

            if matches && (include_declaration || !use_.assigns) {
                locations.push(Location {
                    path: path.clone(),
                    span: use_.span,
                });
            }
        }
    }

    locations
}

fn astral_references(context: &Context, path: &str) -> Vec<Location> {
    let Ok(pattern) = Regex::new(&format!(r"\b{}\b", regex::escape(path))) else {
        return Vec::new();
    };

    let mut locations = Vec::new();

    for file in context.scope_files() {
        let text = if file == context.path {
            context.text.to_owned()
        } else {
            let Some(text) = context.files.read(&file) else {
                continue;
            };

            text
        };

        locations.extend(pattern.find_iter(&text).map(|found| Location {
            path: file.clone(),
            span: span(found.start(), found.end()),
        }));
    }

    locations
}

fn key_references(
    context: &Context,
    matches: impl Fn(&Analysis, &crate::analysis::Call, &str) -> bool,
) -> Vec<Location> {
    let mut locations = Vec::new();

    for path in context.scope_files() {
        let Some((_, analysis)) = context.analysed(&path) else {
            continue;
        };

        for call in &analysis.calls {
            let Some((key, content)) = call
                .arguments
                .first()
                .and_then(|argument| argument.string.as_ref())
            else {
                continue;
            };

            if matches(&analysis, call, key) {
                locations.push(Location {
                    path: path.clone(),
                    span: *content,
                });
            }
        }
    }

    locations
}

pub fn valid_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|symbol| symbol.is_ascii_alphanumeric() || symbol == '_')
}

pub fn renamable(target: &Target) -> bool {
    matches!(
        target,
        Target::Local(_) | Target::Field { .. } | Target::Setting(_) | Target::Text(_)
    )
}

pub fn rename(
    context: &Context,
    analysis: &Analysis,
    target: &Target,
    name: &str,
) -> Result<BTreeMap<PathBuf, Vec<Span>>, String> {
    let valid = match target {
        Target::Local(_) | Target::Field { .. } => valid_identifier(name),
        Target::Setting(_) | Target::Text(_) => {
            !name.is_empty() && !name.contains(['"', '\n', '\\'])
        }
        _ => {
            return Err(
                "only locals, module fields, setting keys and text keys can be renamed".into(),
            );
        }
    };

    if !valid {
        return Err(format!("{name} is not a valid name here"));
    }

    if let Target::Local(symbol) = target
        && analysis.symbols[*symbol].kind == SymbolKind::Field
    {
        return Err("a case takes this name from the table's field, so it can't be renamed".into());
    }

    let mut edits: BTreeMap<PathBuf, Vec<Span>> = BTreeMap::new();

    for location in references(context, analysis, target, true) {
        edits.entry(location.path).or_default().push(location.span);
    }

    Ok(edits)
}
