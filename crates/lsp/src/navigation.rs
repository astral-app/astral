use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use astral_lint::syntax::concrete::parse;
use regex::Regex;

use crate::ApiEntry;
use crate::analysis::{Analysis, FieldUse, Shorthand, Span, SymbolKind, analyse};
use crate::infer::{alone, infer};

use crate::workspace::{Files, SETTINGS, locale_files, module_file, toml_key, toml_string_value};

const SETTINGS_PREFIX: &str = "astral.settings.";
const TRANSLATE: &str = "astral.i18n.t";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Local(usize),
    Field {
        module: PathBuf,
        field: String,
    },
    Astral(String),
    Module(PathBuf),
    Setting(String),
    Text(String),
    /// A field of a record that the open file declares.
    RecordField {
        record: String,
        field: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub text: String,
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
                let mut files = self.files.lua_files(root);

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

    if let Some((_, parameter)) = analysis
        .named_arguments()
        .find(|(name, _)| name.contains(offset))
    {
        return Some(Target::Local(parameter));
    }

    let is_shorthand = analysis
        .shorthands
        .iter()
        .any(|(name, _)| name.contains(offset));

    if is_shorthand && let Some(symbol) = analysis.symbol_at(offset) {
        return Some(Target::Local(symbol));
    }

    if let Some(target) = record_field_at(context.text, offset) {
        return Some(target);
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

fn record_field_at(source: &str, offset: usize) -> Option<Target> {
    if !source.contains("record") {
        return None;
    }

    let used = infer(source, &alone)
        .record_fields
        .into_iter()
        .find(|used| used.span.contains(offset))
        .map(|used| (used.span, used.record));
    let (span, record) = used.or_else(|| {
        declared_fields(source)
            .into_iter()
            .find(|(span, _)| span.contains(offset))
    })?;

    Some(Target::RecordField {
        record,
        field: source[span.start..span.end].to_owned(),
    })
}

/// The fields in the declarations of records, each with the name of its record.
fn declared_fields(source: &str) -> Vec<(Span, String)> {
    let tree = parse(source);
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];

    while let Some(node) = waiting.pop() {
        if node.kind() == "record_declaration"
            && let Some(record) = node.child_by_field_name("name")
        {
            let record = &source[record.start_byte()..record.end_byte()];

            found.extend(
                node.children_by_field_name("field")
                    .into_iter()
                    .filter_map(|field| field.child_by_field_name("name"))
                    .map(|name| (span(name.start_byte(), name.end_byte()), record.to_owned())),
            );
        }

        waiting.extend(node.named_children());
    }

    found
}

/// Where a record names its field, the declaration first.
fn record_spans(source: &str, record: &str, field: &str) -> Vec<Span> {
    let is_named = |span: &Span| &source[span.start..span.end] == field;
    let used = infer(source, &alone)
        .record_fields
        .into_iter()
        .filter(|used| used.record == record)
        .map(|used| used.span);

    declared_fields(source)
        .into_iter()
        .filter(|(_, declared)| declared == record)
        .map(|(span, _)| span)
        .chain(used)
        .filter(is_named)
        .collect()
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
        Target::RecordField { record, field } => record_spans(context.text, record, field)
            .into_iter()
            .next()
            .map(|span| Location {
                path: context.path.clone(),
                span,
            }),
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
            .map(|use_| use_.span)
            .or_else(|| Some(analysis.symbols[*analysis.exports.get(field)?].definition))
            .or_else(|| assigned(false).map(|use_| use_.span))
            .unwrap_or(span(0, 0)),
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
            .chain(
                analysis
                    .named_arguments()
                    .filter(|(_, parameter)| parameter == symbol)
                    .map(|(name, _)| name),
            )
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
        Target::RecordField { record, field } => record_spans(context.text, record, field)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| include_declaration || *index > 0)
            .map(|(_, span)| Location {
                path: context.path.clone(),
                span,
            })
            .collect(),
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
        Target::Local(_)
            | Target::Field { .. }
            | Target::RecordField { .. }
            | Target::Setting(_)
            | Target::Text(_)
    )
}

pub fn rename(
    context: &Context,
    analysis: &Analysis,
    target: &Target,
    name: &str,
) -> Result<BTreeMap<PathBuf, Vec<Edit>>, String> {
    let valid = match target {
        Target::Local(_) | Target::Field { .. } | Target::RecordField { .. } => {
            valid_identifier(name)
        }
        Target::Setting(_) | Target::Text(_) => {
            !name.is_empty() && !name.contains(['"', '\n', '\\'])
        }
        _ => {
            return Err(
                "only locals, module fields, record fields, setting keys and text keys can be renamed".into(),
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

    let mut spans: BTreeMap<PathBuf, Vec<Span>> = BTreeMap::new();

    for location in references(context, analysis, target, true) {
        spans.entry(location.path).or_default().push(location.span);
    }

    let is_variable = matches!(target, Target::Local(_));

    Ok(spans
        .into_iter()
        .map(|(path, spans)| {
            let edits = match context.analysed(&path) {
                Some((text, analysis)) => spans
                    .into_iter()
                    .map(|span| renamed(&text, &analysis, span, name, is_variable))
                    .collect(),
                None => spans.into_iter().map(|span| plain(span, name)).collect(),
            };

            (path, edits)
        })
        .collect())
}

fn plain(span: Span, name: &str) -> Edit {
    Edit {
        span,
        text: name.to_owned(),
    }
}

/// A name written once for a field and a variable is written out, so that only one of them changes.
fn renamed(text: &str, analysis: &Analysis, name: Span, new: &str, is_variable: bool) -> Edit {
    let Some(shorthand) = analysis.shorthand_at(name) else {
        return plain(name, new);
    };

    let old = &text[name.start..name.end];

    let (span, field_first) = match shorthand {
        Shorthand::Field(whole) => (whole, true),
        Shorthand::Binding => (name, false),
    };

    let (left, right) = if is_variable == field_first {
        (old, new)
    } else {
        (new, old)
    };

    Edit {
        span,
        text: format!("{left} = {right}"),
    }
}
