pub mod calls;
pub mod complete;
pub mod folding;
pub mod framing;
pub mod hints;
pub mod infer;
pub mod introduced;
pub mod library;
pub mod navigation;
pub mod patterns;
mod permissions;
pub mod reach;
pub mod reshape;
pub mod settings_checks;
pub mod settings_keys;
pub mod toast_checks;
pub mod types;
pub mod warnings;
pub mod workspace;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use astral_lint::analysis;
use astral_lint::effects::{reach_at, waiting_hooks};
use astral_lint::hot_path;
use astral_lint::lint::{ApiEntries, Fix, LintInput, Problem, Severity};
use astral_pluto::Warning;
use regex::Regex;
use serde_json::{Value, json};

use crate::analysis::{Analysis, OutlineItem, OutlineKind, Span, analyse};
use crate::calls::{Caller, Calls};
use crate::complete::{Around, Kind, Suggestion};
use crate::framing::{frame, read_message};
use crate::hints::{HintKind, SdkSignature, inlay_hints, sdk_signatures, symbol_kind};
use crate::infer::{ReadModule, infer, possible_problems};

use crate::navigation::{
    Context, Edit, Location, Target, definition, references, renamable, target_at,
};

use crate::patterns::pattern_at;
use crate::permissions::manifest_permissions;
use crate::reach::reach_text;
use crate::reshape::{Change, EXTRACT, INLINE, MOVE, Proposal, REWRITE, Selection};
use crate::settings_keys::Keys;

use crate::workspace::{
    Files, MANIFEST, lua_files, module_name, path_of, plugin_root, source_texts, uri_of,
};

const QUICK_FIX: &str = "quickfix";
const RENAME_COMMAND: &str = "astral.renameAt";
const FULL_SYNC: u8 = 1;
const COMPLETION_TEXT: u8 = 1;
const COMPLETION_METHOD: u8 = 2;
const COMPLETION_FUNCTION: u8 = 3;
const COMPLETION_FIELD: u8 = 5;
const COMPLETION_VARIABLE: u8 = 6;
const COMPLETION_CLASS: u8 = 7;
const COMPLETION_KEYWORD: u8 = 14;
const COMPLETION_MODULE: u8 = 9;
const COMPLETION_ENUM: u8 = 13;
const COMPLETION_VALUE: u8 = 12;
const ERROR_METHOD_NOT_FOUND: i64 = -32601;
const ERROR_REQUEST_FAILED: i64 = -32803;
const SYMBOL_FILE: u8 = 1;
const MOST_WORKSPACE_SYMBOLS: usize = 256;
const INLAY_TYPE: u8 = 1;
const INLAY_PARAMETER: u8 = 2;

pub type Compile = fn(&str) -> Option<String>;

/// What the compiler finds in a file that compiles; the second argument tells an addon's tests.
pub type Warn = fn(&str, bool) -> Vec<Warning>;

pub type Commands = fn(&str, &[Value]) -> Result<Value, String>;

pub const DEVICE_COMMANDS: [&str; 4] = [
    "astral-dev.push",
    "astral-dev.save",
    "astral-dev.eval",
    "astral-dev.deviceErrors",
];

#[derive(Clone, serde::Serialize)]
pub struct ApiEntry {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
    pub doc: String,
}

impl ApiEntry {
    /// The name without what it belongs to, such as `toast` for `astral.ui.toast`.
    pub fn name(&self) -> &str {
        self.path.rsplit('.').next().unwrap_or(&self.path)
    }
}

fn doc_before(lines: &[&str], index: usize) -> String {
    let mut notes = Vec::new();

    for line in lines[..index].iter().rev() {
        let Some(text) = line.strip_prefix("---") else {
            break;
        };

        let text = text.trim();

        if !text.starts_with('@') {
            notes.push(text);
        }
    }

    notes.reverse();

    notes.join(" ")
}

fn enum_members(sdk: &str) -> BTreeMap<String, Vec<(String, String)>> {
    let block = Regex::new(r"(?m)^local (\w+) = \{\n((?s:.*?))\n\}").expect("enum pattern");
    let member = Regex::new(r"(?m)^\s*(\w+)\s*=\s*(.*?),?$").expect("member pattern");

    block
        .captures_iter(sdk)
        .map(|found| {
            let members = member
                .captures_iter(&found[2])
                .map(|item| (item[1].to_owned(), item[2].to_owned()))
                .collect();
            (found[1].to_owned(), members)
        })
        .collect()
}

fn local_methods(sdk: &str, name: &str) -> Vec<(String, String)> {
    let pattern =
        Regex::new(&format!(r"(?m)^function {name}[.:](\w+)\(([^)]*)\)")).expect("method pattern");

    pattern
        .captures_iter(sdk)
        .map(|found| (found[1].to_owned(), found[2].to_owned()))
        .collect()
}

fn local_fields(sdk: &str, name: &str) -> Vec<String> {
    let pattern = Regex::new(&format!(r"(?m)((?:^---.*\n)+)local {name} = \{{\}}$"))
        .expect("field block pattern");
    let field = Regex::new(r"(?m)^---@field (\w+)").expect("field pattern");

    pattern
        .captures(sdk)
        .map(|found| {
            field
                .captures_iter(&found[1])
                .map(|item| item[1].to_owned())
                .collect()
        })
        .unwrap_or_default()
}

pub fn api_entries(sdk: &str) -> BTreeMap<String, ApiEntry> {
    let mut entries = BTreeMap::new();

    let mut add = |path: String, kind: &'static str, detail: String, doc: String| {
        entries.insert(
            path.clone(),
            ApiEntry {
                path,
                kind,
                detail,
                doc,
            },
        );
    };

    let method =
        Regex::new(r"^function (astral(?:\.\w+)*)[.:](\w+)\(([^)]*)\)").expect("method pattern");
    let alias = Regex::new(r"^(astral(?:\.\w+)+) = (\w+)$").expect("alias pattern");
    let table = Regex::new(r"^(astral(?:\.\w+)+) = \{\}$").expect("table pattern");
    let field = Regex::new(r"^(astral(?:\.\w+)+) = ").expect("field pattern");
    let enums = enum_members(sdk);
    let lines: Vec<&str> = sdk.split('\n').collect();

    for (index, line) in lines.iter().enumerate() {
        if let Some(found) = method.captures(line) {
            add(
                format!("{}.{}", &found[1], &found[2]),
                "function",
                format!("({})", &found[3]),
                doc_before(&lines, index),
            );
        } else if let Some(found) = alias.captures(line) {
            let (path, local) = (&found[1], &found[2]);
            let members = enums.get(local);
            add(
                path.to_owned(),
                if members.is_some() { "enum" } else { "table" },
                String::new(),
                doc_before(&lines, index),
            );

            for (member, value) in members.into_iter().flatten() {
                add(
                    format!("{path}.{member}"),
                    "value",
                    format!(" = {value}"),
                    String::new(),
                );
            }

            for (name, params) in local_methods(sdk, local) {
                add(
                    format!("{path}.{name}"),
                    "function",
                    format!("({params})"),
                    String::new(),
                );
            }

            for name in local_fields(sdk, local) {
                add(
                    format!("{path}.{name}"),
                    "value",
                    String::new(),
                    String::new(),
                );
            }
        } else if let Some(found) = table.captures(line) {
            add(
                found[1].to_owned(),
                "table",
                String::new(),
                doc_before(&lines, index),
            );
        } else if let Some(found) = field.captures(line) {
            add(
                found[1].to_owned(),
                "value",
                String::new(),
                doc_before(&lines, index),
            );
        }
    }

    add("astral".to_owned(), "table", String::new(), String::new());
    let paths: Vec<String> = entries.keys().cloned().collect();

    for path in paths {
        let parts: Vec<&str> = path.split('.').collect();

        for size in 1..parts.len() {
            let parent = parts[..size].join(".");
            entries.entry(parent.clone()).or_insert_with(|| ApiEntry {
                path: parent,
                kind: "table",
                detail: String::new(),
                doc: String::new(),
            });
        }
    }

    entries
}

pub fn sdk_source() -> &'static str {
    astral_supply::kept_api()
}

const TESTS_FOLDER: &str = "/tests/";
const PLATFORMS: [&str; 2] = ["ios", "android"];

pub fn syntax_error(source: &str, compile: Compile) -> Option<String> {
    if !source.contains("ASTRAL_IOS") && !source.contains("ASTRAL_ANDROID") {
        return compile(source);
    }

    PLATFORMS.iter().find_map(|platform| {
        let defines = format!(
            "$define ASTRAL_IOS = {} $define ASTRAL_ANDROID = {} ",
            *platform == "ios",
            *platform == "android"
        );

        let error = compile(&format!("{defines}{source}"))?;

        Some(without_defines(&error, &defines))
    })
}

fn without_defines(error: &str, defines: &str) -> String {
    let mut shift = false;
    let rows: Vec<String> = error
        .split('\n')
        .map(|row| {
            if row.contains(defines) {
                shift = true;
                return row.replacen(defines, "", 1);
            }

            match row.split_once("| ") {
                Some((gutter, marks)) if std::mem::take(&mut shift) => {
                    format!("{gutter}| {}", marks.get(defines.len()..).unwrap_or(marks))
                }
                _ => row.to_owned(),
            }
        })
        .collect();

    rows.join("\n")
}

fn enum_literals() -> &'static [astral_lint::enums::EnumLiteral] {
    static LITERALS: std::sync::OnceLock<Vec<astral_lint::enums::EnumLiteral>> =
        std::sync::OnceLock::new();

    LITERALS.get_or_init(|| {
        astral_lint::enums::sdk_literals(sdk_source(), astral_lint::enums::LITERAL_ENUMS)
    })
}

pub fn diagnostics(
    source: &str,
    entries: &ApiEntries,
    compile: Compile,
    modules: ReadModule,
) -> Vec<Problem> {
    let error = syntax_error(source, compile);

    let mut problems = astral_lint::lint::lint(&LintInput {
        source,
        entries: Some(entries),
        literals: enum_literals(),
        warnings: &[],
        error: error.as_deref(),
    });

    if error.is_none() {
        problems.extend(types::type_problems(source, modules));
    }

    problems
}

fn severity_number(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Info => 3,
    }
}

fn diagnostic_json(problem: &Problem, source: &str) -> Value {
    let range = match &problem.fix {
        Some(fix) if problem.column.is_none() => range_of(source, fix_span(fix)),
        _ => line_range(problem, source),
    };

    json!({
        "range": range,
        "severity": severity_number(problem.severity),
        "source": "astral",
        "message": problem.message,
    })
}

/// Offers `title=` for `title = title` in the table around the selection.
fn shorter_fields(uri: &str, text: &str, start: usize, end: usize) -> Option<Value> {
    let edits: Vec<Value> = astral_lint::short_fields::around(text, start, end)
        .into_iter()
        .map(|field| {
            let span = Span {
                start: field.start,
                end: field.end,
            };

            json!({ "range": range_of(text, span), "newText": format!("{}=", field.name) })
        })
        .collect();

    (!edits.is_empty()).then(|| {
        json!({
            "title": "Write fields named like their variable the short way",
            "kind": REWRITE,
            "edit": { "changes": { uri: edits } },
        })
    })
}

/// Offers the short form of the code around the selection.
fn shorter_code(uri: &str, text: &str, start: usize, end: usize) -> Vec<Value> {
    astral_lint::shorter::shorter(text)
        .into_iter()
        .filter(|piece| piece.start <= start && end <= piece.end)
        .map(|piece| {
            let span = Span {
                start: piece.start,
                end: piece.end,
            };

            let title = piece
                .text
                .lines()
                .next()
                .filter(|_| !piece.text.contains('\n'))
                .map_or_else(|| "Write it the short way".to_owned(), |line| format!("Write {line}"));

            json!({
                "title": title,
                "kind": REWRITE,
                "edit": { "changes": { uri: [{ "range": range_of(text, span), "newText": piece.text }] } },
            })
        })
        .collect()
}

fn title_of(fix: &Fix) -> String {
    fix.title
        .clone()
        .unwrap_or_else(|| format!("Change to {}", fix.replacement))
}

fn fix_span(fix: &Fix) -> Span {
    Span {
        start: fix.start,
        end: fix.end,
    }
}

/// Where the editor marks a problem that has a fix.
fn marked_span(problem: &Problem, fix: &Fix, source: &str) -> Span {
    let Some(column) = problem.column else {
        return fix_span(fix);
    };

    let start = position_offset(source, problem.line.saturating_sub(1), column - 1);
    let line = source[start..].lines().next().unwrap_or_default();

    let end = match problem.length {
        Some(length) => start + position_offset(line, 0, length),
        None => start + line.len(),
    };

    Span { start, end }
}

fn line_range(problem: &Problem, source: &str) -> Value {
    let line = problem.line.saturating_sub(1);
    let length = source
        .split('\n')
        .nth(line)
        .map_or(0, |text| text.encode_utf16().count());

    let start = problem.column.map_or(0, |column| column - 1).min(length);
    let end = problem
        .length
        .map_or(length, |marked| (start + marked).min(length));

    json!({ "start": { "line": line, "character": start }, "end": { "line": line, "character": end } })
}

fn completion_kind(kind: Kind) -> u8 {
    match kind {
        Kind::Function => COMPLETION_FUNCTION,
        Kind::Method => COMPLETION_METHOD,
        Kind::Field => COMPLETION_FIELD,
        Kind::Variable => COMPLETION_VARIABLE,
        Kind::Module => COMPLETION_MODULE,
        Kind::Enum => COMPLETION_ENUM,
        Kind::Value => COMPLETION_VALUE,
        Kind::Keyword => COMPLETION_KEYWORD,
        Kind::Type => COMPLETION_CLASS,
        Kind::Text => COMPLETION_TEXT,
    }
}

fn completion_json(item: &Suggestion) -> Value {
    json!({
        "label": item.label,
        "kind": completion_kind(item.kind),
        "detail": item.detail,
        "documentation": item.doc,
    })
}

fn position_offset(text: &str, line: usize, character: usize) -> usize {
    let mut offset = 0;

    for (index, row) in text.split('\n').enumerate() {
        if index == line {
            let mut units = 0;

            for (byte, symbol) in row.char_indices() {
                if units >= character {
                    return offset + byte;
                }

                units += symbol.len_utf16();
            }

            return offset + row.len();
        }

        offset += row.len() + 1;
    }

    text.len()
}

pub fn path_before(text: &str, offset: usize) -> &str {
    let before = &text[..offset];
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, symbol)| {
            symbol.is_ascii_alphanumeric() || *symbol == '_' || *symbol == '.'
        })
        .last()
        .map_or(offset, |(index, _)| index);

    &before[start..]
}

pub fn position_of(text: &str, offset: usize) -> Value {
    let offset = offset.min(text.len());
    let line_start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let line = text[..line_start].matches('\n').count();
    let character = text[line_start..offset].encode_utf16().count();

    json!({ "line": line, "character": character })
}

fn range_of(text: &str, span: Span) -> Value {
    json!({ "start": position_of(text, span.start), "end": position_of(text, span.end) })
}

pub fn path_at(text: &str, offset: usize) -> String {
    let rest = &text[offset..];
    let end = rest
        .char_indices()
        .find(|(_, symbol)| !(symbol.is_ascii_alphanumeric() || *symbol == '_'))
        .map_or(rest.len(), |(index, _)| index);

    format!("{}{}", path_before(text, offset), &rest[..end])
}

pub fn completions<'a>(entries: &'a BTreeMap<String, ApiEntry>, prefix: &str) -> Vec<&'a ApiEntry> {
    let Some((parent, partial)) = prefix.rsplit_once('.') else {
        return entries
            .get("astral")
            .filter(|_| "astral".starts_with(prefix) && !prefix.is_empty())
            .into_iter()
            .collect();
    };

    entries
        .values()
        .filter(|entry| {
            entry
                .path
                .strip_prefix(parent)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|name| !name.contains('.') && name.starts_with(partial))
        })
        .collect()
}

pub struct Server {
    compile: Compile,
    warn: Option<Warn>,
    commands: Option<Commands>,
    documents: BTreeMap<String, String>,
    publishes: bool,
    /// Files the editor shows problems for.
    marked: BTreeSet<String>,
    client: Client,
    entries: BTreeMap<String, ApiEntry>,
    lint_entries: ApiEntries,
    signatures: BTreeMap<String, SdkSignature>,
    version: &'static str,
}

#[cfg(target_arch = "wasm32")]
fn sdk_file(_: &str) -> Option<PathBuf> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn sdk_file(version: &str) -> Option<PathBuf> {
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();

    FILE.get_or_init(|| {
        let folder = std::env::temp_dir().join("astral-lsp").join(version);
        let path = folder.join("astral.lua");
        let current = std::fs::read_to_string(&path).is_ok_and(|text| text == sdk_source());

        if !current {
            std::fs::create_dir_all(&folder).ok()?;
            std::fs::write(&path, sdk_source()).ok()?;
        }

        Some(path)
    })
    .clone()
}

fn send(output: &mut impl Write, message: &Value) {
    let _ = output.write_all(&frame(message));
    let _ = output.flush();
}

/// What the editor can do with a change to the code.
#[derive(Clone, Copy, Default)]
struct Client {
    creates_files: bool,
    shows_disabled: bool,
    /// Whether it lets the author rename what a change named.
    renames: bool,
}

impl Client {
    fn of(params: &Value) -> Self {
        let capabilities = &params["capabilities"];

        Self {
            creates_files: capabilities["workspace"]["workspaceEdit"]["resourceOperations"]
                .as_array()
                .is_some_and(|known| known.iter().any(|operation| operation == "create")),
            shows_disabled: capabilities["textDocument"]["codeAction"]["disabledSupport"] == true,
            renames: params["initializationOptions"]["renamesNewNames"] == true,
        }
    }
}

fn manifest_completion(params: &Value) -> Value {
    let manifest = params["text"].as_str().unwrap_or_default();
    let items: Vec<Value> = manifest_permissions(manifest, offset_in(manifest, params))
        .iter()
        .map(completion_json)
        .collect();

    json!(items)
}

fn offset_in(text: &str, params: &Value) -> usize {
    let number = |field: &str| {
        params["position"][field]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or_default()
    };

    position_offset(text, number("line"), number("character"))
}

impl Server {
    pub fn new(compile: Compile, version: &'static str) -> Self {
        let entries = api_entries(sdk_source());
        let lint_entries = ApiEntries::new(
            entries
                .values()
                .map(|entry| (entry.path.clone(), entry.kind.to_owned())),
        )
        .with_signatures(astral_lint::signatures::parse(sdk_source()));

        Self {
            compile,
            warn: None,
            commands: None,
            documents: BTreeMap::new(),
            publishes: true,
            marked: BTreeSet::new(),
            client: Client::default(),
            entries,
            lint_entries,
            signatures: sdk_signatures(sdk_source()),
            version,
        }
    }

    fn problems(&self, uri: &str, text: &str) -> Vec<Problem> {
        let context = self.context(uri, text);
        let modules = |module: &str| context.as_ref()?.module_source(module);
        let mut problems = diagnostics(text, &self.lint_entries, self.compile, &modules);
        let files = Files::new(&self.documents);
        let root = path_of(uri).and_then(|path| self.root_of(&path));
        let translations = root
            .as_deref()
            .map(|root| files.translations(root))
            .unwrap_or_default();
        let keys = root.map_or_else(
            || Keys::collect("", [text]),
            |root| Keys::of_plugin(&root, &files),
        );

        problems.extend(keys.problems(text));
        problems.extend(settings_checks::problems(text));
        problems.extend(toast_checks::problems(text, &translations));
        problems.extend(self.warnings(uri, text));
        problems.extend(possible_problems(text, &modules));

        if context.is_some() {
            problems.extend(hot_path::further_problems(text, &modules));
        }

        problems
    }

    fn warnings(&self, uri: &str, text: &str) -> Vec<Problem> {
        let is_addon_code = cfg!(target_family = "wasm")
            || path_of(uri).is_some_and(|path| plugin_root(&path).is_some());

        match self.warn {
            Some(warn) if is_addon_code => {
                warnings::problems(text, &warn(text, uri.contains(TESTS_FOLDER)))
            }
            _ => Vec::new(),
        }
    }

    fn code_actions(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();

        let Some(text) = self.documents.get(uri) else {
            return json!([]);
        };

        let offset = |position: &Value| {
            let number = |field: &str| {
                position[field]
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
                    .unwrap_or_default()
            };

            position_offset(text, number("line"), number("character"))
        };

        let start = offset(&params["range"]["start"]);
        let end = offset(&params["range"]["end"]);
        let wanted: Vec<&str> = params["context"]["only"]
            .as_array()
            .map(|kinds| kinds.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();

        let is_wanted = |kind: &str| {
            wanted.is_empty()
                || wanted.iter().any(|wanted| {
                    kind.strip_prefix(wanted)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
                })
        };

        let problems = if is_wanted(QUICK_FIX) {
            self.problems(uri, text)
        } else {
            Vec::new()
        };

        problems
            .iter()
            .filter_map(|problem| Some((problem, problem.fix.as_ref()?)))
            .filter(|(problem, fix)| {
                let marked = marked_span(problem, fix, text);
                marked.start <= end && start <= marked.end
            })
            .map(|(problem, fix)| {
                json!({
                    "title": title_of(fix),
                    "kind": QUICK_FIX,
                    "isPreferred": true,
                    "diagnostics": [diagnostic_json(problem, text)],
                    "edit": { "changes": { uri: [{ "range": range_of(text, fix_span(fix)), "newText": fix.replacement }] } },
                })
            })
            .chain(
                shorter_fields(uri, text, start, end)
                    .into_iter()
                    .chain(shorter_code(uri, text, start, end))
                    .chain(self.reshapes(uri, text, Selection { start, end }))
                    .filter(|action| action["kind"].as_str().is_some_and(is_wanted)),
            )
            .collect()
    }

    /// Changes to the shape of the code, each with its edits or the reason against it.
    fn reshapes(&self, uri: &str, text: &str, selection: Selection) -> Vec<Value> {
        let Some(context) = self.context(uri, text) else {
            return Vec::new();
        };

        let modules = |module: &str| context.module_source(module);

        reshape::proposals(
            &context,
            &modules,
            self.compile,
            selection,
            self.client.creates_files,
        )
        .into_iter()
        .filter(|proposal| proposal.outcome.is_ok() || self.client.shows_disabled)
        .filter_map(|proposal| self.proposal_json(&context, proposal))
        .collect()
    }

    fn proposal_json(&self, context: &Context, proposal: Proposal) -> Option<Value> {
        let mut action = json!({ "title": proposal.title, "kind": proposal.kind });

        let change = match proposal.outcome {
            Ok(change) => change,
            Err(reason) => {
                action["disabled"] = json!({ "reason": reason });
                return Some(action);
            }
        };

        if let Some(offset) = change.name.filter(|_| self.client.renames) {
            let after = reshape::text_after(context, &change)?;

            let place = Span {
                start: offset,
                end: offset,
            };

            action["command"] = json!({
                "title": "Choose the name",
                "command": RENAME_COMMAND,
                "arguments": [uri_of(&context.path), range_of(&after, place)["start"]],
            });
        }

        action["edit"] = self.change_json(context, change).ok()?;
        Some(action)
    }

    fn change_json(&self, context: &Context, change: Change) -> Result<Value, String> {
        let changes = self.edits_json(context, change.edits)?;

        let Some((path, text)) = change.created else {
            return Ok(json!({ "changes": changes }));
        };

        let uri = uri_of(&path);
        let start = json!({ "line": 0, "character": 0 });
        let mut steps = vec![
            json!({ "kind": "create", "uri": uri }),
            json!({
                "textDocument": { "uri": uri, "version": null },
                "edits": [{ "range": { "start": start, "end": start }, "newText": text }],
            }),
        ];

        steps.extend(changes.into_iter().map(|(uri, edits)| {
            json!({ "textDocument": { "uri": uri, "version": null }, "edits": edits })
        }));

        Ok(json!({ "documentChanges": steps }))
    }

    fn publish(&mut self, output: &mut impl Write, uri: &str, text: &str) {
        if !self.publishes {
            return;
        }

        let items: Vec<Value> = self
            .problems(uri, text)
            .iter()
            .map(|problem| diagnostic_json(problem, text))
            .collect();

        self.send_problems(output, uri, items);
    }

    fn send_problems(&mut self, output: &mut impl Write, uri: &str, items: Vec<Value>) {
        let marked = if items.is_empty() {
            self.marked.remove(uri)
        } else {
            self.marked.insert(uri.to_owned());
            true
        };

        if marked || self.documents.contains_key(uri) {
            send(
                output,
                &json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": items } }),
            );
        }
    }

    fn publish_open(&mut self, output: &mut impl Write, uri: &str) {
        if let Some(text) = self.documents.get(uri).cloned() {
            self.publish(output, uri, &text);
        }
    }

    /// Marks problems in the addon's other files, or only in those that load the changed one.
    fn publish_others(&mut self, output: &mut impl Write, uri: &str, only_users: bool) {
        let Some((path, root)) = self.addon_file(uri).filter(|_| self.publishes) else {
            return;
        };

        let module = module_name(&root, &path);

        if only_users && module.is_none() {
            return;
        }

        let files = Files::new(&self.documents);
        let others: Vec<(String, String)> = files
            .lua_files(&root)
            .into_iter()
            .filter(|other| *other != path)
            .filter_map(|other| Some((uri_of(&other), files.read(&other)?)))
            .filter(|(_, text)| {
                !only_users
                    || module
                        .as_ref()
                        .is_some_and(|module| text.contains(module.as_str()))
            })
            .collect();

        for (other, text) in others {
            self.publish(output, &other, &text);
        }
    }

    fn addon_file(&self, uri: &str) -> Option<(PathBuf, PathBuf)> {
        let path = path_of(uri)?;
        let root = self.root_of(&path)?;
        Some((path, root))
    }

    fn has_open_file(&self, root: &Path) -> bool {
        self.documents
            .keys()
            .any(|uri| path_of(uri).is_some_and(|path| path.starts_with(root)))
    }

    /// Goes back to the saved file, and forgets the addon once none of its files are open.
    fn publish_closed(&mut self, output: &mut impl Write, uri: &str) {
        self.send_problems(output, uri, Vec::new());

        let Some((path, root)) = self.addon_file(uri) else {
            return;
        };

        if !self.has_open_file(&root) {
            let stale: Vec<String> = self
                .marked
                .iter()
                .filter(|marked| path_of(marked).is_some_and(|path| path.starts_with(&root)))
                .cloned()
                .collect();

            for marked in stale {
                self.send_problems(output, &marked, Vec::new());
            }

            return;
        }

        if let Ok(text) = std::fs::read_to_string(path) {
            self.publish(output, uri, &text);
        }

        self.publish_others(output, uri, true);
    }

    fn offset(&self, params: &Value) -> Option<(&str, usize)> {
        let text = self
            .documents
            .get(params["textDocument"]["uri"].as_str()?)?;

        Some((text, offset_in(text, params)))
    }

    fn completion(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();

        let Some((text, offset)) = self.offset(params) else {
            return json!([]);
        };

        let context = self.context(uri, text);
        let root = context.as_ref().and_then(|context| context.root.as_deref());
        let files = Files::new(&self.documents);

        let settings = || match root {
            Some(root) => Keys::of_plugin(root, &files).names(),
            None => Keys::collect("", [text]).names(),
        };

        let texts = || root.map_or_else(Vec::new, |root| source_texts(root, &files));

        let modules = || {
            root.map_or_else(Vec::new, |root| {
                files
                    .lua_files(root)
                    .iter()
                    .filter_map(|file| module_name(root, file))
                    .collect()
            })
        };

        let around = Around {
            entries: &self.entries,
            settings: &settings,
            texts: &texts,
            modules: &modules,
            module: &|name| context.as_ref()?.module_source(name),
        };

        let items: Vec<Value> = complete::suggestions(text, offset, &around)
            .iter()
            .map(completion_json)
            .collect();

        json!(items)
    }

    fn signature_help(&self, params: &Value) -> Value {
        let Some((text, offset)) = self.offset(params) else {
            return Value::Null;
        };

        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
        let context = self.context(uri, text);
        let modules = |module: &str| context.as_ref()?.module_source(module);

        let Some(help) = complete::help(text, offset, &self.entries, &modules) else {
            return Value::Null;
        };

        let returns = match help.returns.as_str() {
            "" => String::new(),
            returns => format!(": {returns}"),
        };

        let parameters: Vec<Value> = help
            .parameters
            .iter()
            .map(|parameter| json!({ "label": parameter }))
            .collect();

        json!({
            "signatures": [{
                "label": format!("{}({}){returns}", help.name, help.parameters.join(", ")),
                "documentation": { "kind": "markdown", "value": help.doc },
                "parameters": parameters,
            }],
            "activeSignature": 0,
            "activeParameter": help.active,
        })
    }

    fn hover(&self, params: &Value) -> Value {
        let Some((text, offset)) = self.offset(params) else {
            return Value::Null;
        };

        let Some(entry) = self
            .entries
            .get(&path_at(text, offset))
            .or_else(|| complete::builtin_at(text, offset))
        else {
            return self.hover_name(params, text, offset);
        };

        let signature = format!("```pluto\n{}{}\n```", entry.path, entry.detail);

        let value = if entry.doc.is_empty() {
            signature
        } else {
            format!("{signature}\n\n{}", entry.doc)
        };

        json!({ "contents": { "kind": "markdown", "value": value } })
    }

    fn hover_name(&self, params: &Value, text: &str, offset: usize) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
        let context = self.context(uri, text);
        let modules = |module: &str| context.as_ref()?.module_source(module);

        let value: Vec<String> = [
            infer(text, &modules)
                .at(offset)
                .map(|name| format!("```pluto\n{name}\n```")),
            reach_at(text, offset, &modules).map(|reach| reach_text(&reach)),
            pattern_at(text, offset, &modules).and_then(|used| patterns::described(&used)),
        ]
        .into_iter()
        .flatten()
        .collect();

        if value.is_empty() {
            return Value::Null;
        }

        json!({ "contents": { "kind": "markdown", "value": value.join("\n\n") } })
    }

    /// The search pattern under the cursor with texts that it catches and texts that it just misses.
    fn pattern(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();

        let found = self.offset(params).and_then(|(text, offset)| {
            let context = self.context(uri, text);
            let modules = |module: &str| context.as_ref()?.module_source(module);
            let used = pattern_at(text, offset, &modules)?;
            let mut shown = patterns::shown(&used)?;
            shown["range"] = range_of(text, used.span);
            Some(shown)
        });

        found.unwrap_or(Value::Null)
    }

    /// The folder of the addon that a file is in, which may only be open and not on the disk.
    fn root_of(&self, path: &Path) -> Option<PathBuf> {
        plugin_root(path).or_else(|| {
            path.ancestors()
                .skip(1)
                .find(|folder| self.documents.contains_key(&uri_of(&folder.join(MANIFEST))))
                .map(Path::to_path_buf)
        })
    }

    fn context<'a>(&'a self, uri: &str, text: &'a str) -> Option<Context<'a>> {
        let path = path_of(uri)?;
        let root = self.root_of(&path);

        Some(Context {
            path,
            text,
            root,
            files: Files::new(&self.documents),
            entries: &self.entries,
            sdk: sdk_file(self.version).map(|file| (file, sdk_source())),
            is_one_file: false,
        })
    }

    fn located(&self, params: &Value) -> Option<(Context<'_>, Analysis, Target)> {
        let uri = params["textDocument"]["uri"].as_str()?;
        let (text, offset) = self.offset(params)?;
        let context = self.context(uri, text)?;
        let analysis = analyse(text);
        let target = target_at(&context, &analysis, offset)?;

        Some((context, analysis, target))
    }

    fn location_json(&self, context: &Context, location: &Location) -> Option<Value> {
        let text = if location.path == context.path {
            context.text.to_owned()
        } else {
            Files::new(&self.documents).read(&location.path)?
        };

        Some(json!({ "uri": uri_of(&location.path), "range": range_of(&text, location.span) }))
    }

    fn definition(&self, params: &Value) -> Value {
        let Some((context, analysis, target)) = self.located(params) else {
            return Value::Null;
        };

        let locations: Vec<Value> = definition(&context, &analysis, &target)
            .iter()
            .filter_map(|location| self.location_json(&context, location))
            .collect();

        json!(locations)
    }

    fn references(&self, params: &Value) -> Value {
        let Some((context, analysis, target)) = self.located(params) else {
            return json!([]);
        };

        let include = params["context"]["includeDeclaration"]
            .as_bool()
            .unwrap_or(true);

        let locations: Vec<Value> = references(&context, &analysis, &target, include)
            .iter()
            .filter_map(|location| self.location_json(&context, location))
            .collect();

        json!(locations)
    }

    fn document_highlight(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
        let found = self.offset(params).and_then(|(text, offset)| {
            let context = Context {
                is_one_file: true,
                ..self.context(uri, text)?
            };

            Some(
                navigation::highlights(&context, offset)
                    .into_iter()
                    .map(|span| json!({ "range": range_of(text, span) }))
                    .collect::<Vec<Value>>(),
            )
        });

        json!(found.unwrap_or_default())
    }

    fn folding_ranges(&self, params: &Value) -> Value {
        let folds = params["textDocument"]["uri"]
            .as_str()
            .and_then(|uri| self.documents.get(uri))
            .map(|text| folding::folds_json(text))
            .unwrap_or_default();

        json!(folds)
    }

    /// The open files and the files of the addons they belong to.
    fn addon_files(&self) -> BTreeSet<PathBuf> {
        self.documents
            .keys()
            .filter_map(|uri| path_of(uri))
            .flat_map(|path| {
                let mut files = plugin_root(&path).map_or_else(Vec::new, |root| lua_files(&root));

                if path.extension().is_some_and(|extension| extension == "lua") {
                    files.push(path);
                }

                files
            })
            .collect()
    }

    fn workspace_symbols(&self, params: &Value) -> Value {
        let query = params["query"].as_str().unwrap_or_default().to_lowercase();
        let files = Files::new(&self.documents);
        let mut found = Vec::new();

        for path in self.addon_files() {
            if let Some(text) = files.read(&path) {
                let file = SymbolFile {
                    uri: &uri_of(&path),
                    text: &text,
                    query: &query,
                };

                file.collect(&analyse(&text).outline, None, &mut found);
            }
        }

        found.truncate(MOST_WORKSPACE_SYMBOLS);
        json!(found)
    }

    fn caller_json(&self, context: &Context, caller: &Caller) -> Option<Value> {
        let text = if caller.path == context.path {
            context.text.to_owned()
        } else {
            context.files.read(&caller.path)?
        };

        let file = caller.path.file_name()?.to_string_lossy();

        let kind = match &caller.name {
            Some(_) => symbol_kind(OutlineKind::Function),
            None => SYMBOL_FILE,
        };

        Some(json!({
            "name": caller.name.as_deref().unwrap_or(&file),
            "kind": kind,
            "detail": file,
            "uri": uri_of(&caller.path),
            "range": range_of(&text, caller.span),
            "selectionRange": range_of(&text, caller.selection),
        }))
    }

    fn prepare_call_hierarchy(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();

        self.offset(params)
            .and_then(|(text, offset)| {
                let context = self.context(uri, text)?;
                let function = calls::function_at(&context, offset)?;

                Some(json!([self.caller_json(&context, &function)?]))
            })
            .unwrap_or(Value::Null)
    }

    fn call_hierarchy(&self, params: &Value, direction: Direction) -> Value {
        let item = &params["item"];
        let found = item["uri"].as_str().and_then(|uri| {
            let text = Files::new(&self.documents).read(&path_of(uri)?)?;
            let context = self.context(uri, &text)?;
            let name_end = json!({ "position": item["selectionRange"]["end"] });
            let offset = (item["kind"] != json!(SYMBOL_FILE)).then(|| offset_in(&text, &name_end));

            let (found, field) = match direction {
                Direction::Incoming => (
                    offset.map_or_else(Vec::new, |offset| calls::incoming(&context, offset)),
                    "from",
                ),
                Direction::Outgoing => (calls::outgoing(&context, offset), "to"),
            };

            Some(
                found
                    .iter()
                    .filter_map(|calls| self.calls_json(&context, calls, direction, field))
                    .collect::<Vec<Value>>(),
            )
        });

        json!(found.unwrap_or_default())
    }

    fn calls_json(
        &self,
        context: &Context,
        calls: &Calls,
        direction: Direction,
        field: &str,
    ) -> Option<Value> {
        let text = match direction {
            Direction::Incoming if calls.function.path != context.path => {
                context.files.read(&calls.function.path)?
            }
            _ => context.text.to_owned(),
        };

        let ranges: Vec<Value> = calls
            .from
            .iter()
            .map(|span| range_of(&text, *span))
            .collect();

        Some(json!({ field: self.caller_json(context, &calls.function)?, "fromRanges": ranges }))
    }

    fn prepare_rename(&self, params: &Value) -> Value {
        let Some((context, analysis, target)) = self.located(params) else {
            return Value::Null;
        };

        let Some((_, offset)) = self.offset(params) else {
            return Value::Null;
        };

        if !renamable(&target) {
            return Value::Null;
        }

        references(&context, &analysis, &target, true)
            .into_iter()
            .find(|location| location.path == context.path && location.span.contains(offset))
            .map_or(Value::Null, |location| {
                range_of(context.text, location.span)
            })
    }

    fn rename(&self, params: &Value) -> Result<Value, String> {
        let Some((context, analysis, target)) = self.located(params) else {
            return Ok(Value::Null);
        };

        let name = params["newName"].as_str().unwrap_or_default();
        let edits = navigation::rename(&context, &analysis, &target, name)?;

        Ok(json!({ "changes": self.edits_json(&context, edits)? }))
    }

    /// The edits to each file, by its address.
    fn edits_json(
        &self,
        context: &Context,
        edits: BTreeMap<PathBuf, Vec<Edit>>,
    ) -> Result<serde_json::Map<String, Value>, String> {
        let mut changes = serde_json::Map::new();

        for (path, edits) in edits {
            let text = if path == context.path {
                context.text.to_owned()
            } else {
                Files::new(&self.documents)
                    .read(&path)
                    .ok_or_else(|| format!("Failed to read {}", path.display()))?
            };

            let items: Vec<Value> = edits
                .into_iter()
                .map(|edit| json!({ "range": range_of(&text, edit.span), "newText": edit.text }))
                .collect();
            changes.insert(uri_of(&path), json!(items));
        }

        Ok(changes)
    }

    fn inlay_hint(&self, params: &Value) -> Value {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();

        let Some(text) = self.documents.get(uri) else {
            return json!([]);
        };

        let context = self.context(uri, text);
        let modules = |module: &str| context.as_ref()?.module_source(module);

        let offset = |key: &str| {
            let position = &params["range"][key];
            let line = position["line"]
                .as_u64()
                .and_then(|line| usize::try_from(line).ok());
            let character = position["character"]
                .as_u64()
                .and_then(|character| usize::try_from(character).ok());
            line.zip(character)
                .map(|(line, character)| position_offset(text, line, character))
        };

        let range = Span {
            start: offset("start").unwrap_or(0),
            end: offset("end").unwrap_or(text.len()),
        };

        let items: Vec<Value> = inlay_hints(&analyse(text), &infer(text, &modules), &self.signatures, &waiting_hooks(text, &modules), range)
            .into_iter()
            .map(|hint| {
                let (kind, left, right) = match hint.kind {
                    HintKind::Type => (INLAY_TYPE, false, false),
                    HintKind::Parameter | HintKind::Waits => (INLAY_PARAMETER, false, true),
                };

                json!({ "position": position_of(text, hint.offset), "label": hint.label, "kind": kind, "paddingLeft": left, "paddingRight": right })
            })
            .collect();

        json!(items)
    }

    fn document_symbols(&self, params: &Value) -> Value {
        let Some(text) = params["textDocument"]["uri"]
            .as_str()
            .and_then(|uri| self.documents.get(uri))
        else {
            return json!([]);
        };

        json!(document_symbols(text))
    }

    fn formatting(&self, params: &Value) -> Value {
        let Some(text) = params["textDocument"]["uri"]
            .as_str()
            .and_then(|uri| self.documents.get(uri))
        else {
            return json!([]);
        };

        let formatted = astral_lint::format::format(text);

        if formatted == *text {
            return json!([]);
        }

        let lines = text.split('\n').count();

        json!([{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": lines, "character": 0 } }, "newText": formatted }])
    }

    fn semantic_tokens(&self, params: &Value) -> Value {
        let data = params["textDocument"]["uri"]
            .as_str()
            .and_then(|uri| self.documents.get(uri))
            .map(|text| semantic_tokens(text))
            .unwrap_or_default();

        json!({ "data": data })
    }

    #[must_use]
    pub fn with_warnings(mut self, warn: Warn) -> Self {
        self.warn = Some(warn);
        self
    }

    #[must_use]
    pub fn with_commands(mut self, commands: Commands) -> Self {
        self.commands = Some(commands);
        self
    }

    fn execute_command(&self, params: &Value) -> Result<Value, String> {
        let commands = self.commands.ok_or("this server runs no device commands")?;
        let name = params["command"].as_str().unwrap_or_default();
        let arguments = params["arguments"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);

        commands(name, arguments)
    }

    fn capabilities(&self) -> Value {
        let mut capabilities = self.base_capabilities();

        if self.commands.is_some() {
            capabilities["capabilities"]["executeCommandProvider"] =
                json!({ "commands": DEVICE_COMMANDS });
        }

        capabilities
    }

    fn base_capabilities(&self) -> Value {
        json!({
            "capabilities": {
                "textDocumentSync": FULL_SYNC,
                "completionProvider": { "triggerCharacters": [".", ":", "\"", "'"] },
                "signatureHelpProvider": { "triggerCharacters": ["(", ","] },
                "hoverProvider": true,
                "definitionProvider": true,
                "referencesProvider": true,
                "documentHighlightProvider": true,
                "foldingRangeProvider": true,
                "workspaceSymbolProvider": true,
                "callHierarchyProvider": true,
                "renameProvider": { "prepareProvider": true },
                "inlayHintProvider": true,
                "documentSymbolProvider": true,
                "documentFormattingProvider": true,
                "codeActionProvider": { "codeActionKinds": [QUICK_FIX, EXTRACT, INLINE, MOVE, REWRITE] },
                "codeLensProvider": { "resolveProvider": false },
                "semanticTokensProvider": {
                    "legend": { "tokenTypes": SEMANTIC_TYPES, "tokenModifiers": SEMANTIC_MODIFIERS },
                    "full": true,
                },
            },
            "serverInfo": { "name": "astral", "version": self.version },
        })
    }

    pub fn handle(&mut self, message: &Value, output: &mut impl Write) -> bool {
        let method = message["method"].as_str().unwrap_or_default();
        let params = &message["params"];
        let uri = params["textDocument"]["uri"]
            .as_str()
            .unwrap_or_default()
            .to_owned();

        let result = match method {
            "initialize" => {
                self.publishes = params["initializationOptions"]["publishDiagnostics"] != false;
                self.client = Client::of(params);
                Some(Ok(self.capabilities()))
            }
            "shutdown" => Some(Ok(Value::Null)),
            "exit" => return false,
            "textDocument/didOpen" => {
                let is_first = self
                    .addon_file(&uri)
                    .is_some_and(|(_, root)| !self.has_open_file(&root));
                self.documents.insert(
                    uri.clone(),
                    params["textDocument"]["text"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
                self.publish_open(output, &uri);

                if is_first {
                    self.publish_others(output, &uri, false);
                }

                None
            }
            "textDocument/didChange" => {
                if let Some(text) = params["contentChanges"]
                    .as_array()
                    .and_then(|changes| changes.last())
                    .and_then(|change| change["text"].as_str())
                {
                    self.documents.insert(uri.clone(), text.to_owned());
                }

                self.publish_open(output, &uri);
                self.publish_others(output, &uri, true);
                None
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                self.publish_closed(output, &uri);
                None
            }
            "textDocument/completion" => Some(Ok(self.completion(params))),
            "astral/manifestCompletion" => Some(Ok(manifest_completion(params))),
            "astral/pattern" => Some(Ok(self.pattern(params))),
            "textDocument/signatureHelp" => Some(Ok(self.signature_help(params))),
            "textDocument/hover" => Some(Ok(self.hover(params))),
            "textDocument/formatting" => Some(Ok(self.formatting(params))),
            "textDocument/semanticTokens/full" => Some(Ok(self.semantic_tokens(params))),
            "textDocument/definition" => Some(Ok(self.definition(params))),
            "textDocument/references" => Some(Ok(self.references(params))),
            "textDocument/documentHighlight" => Some(Ok(self.document_highlight(params))),
            "textDocument/foldingRange" => Some(Ok(self.folding_ranges(params))),
            "textDocument/prepareCallHierarchy" => Some(Ok(self.prepare_call_hierarchy(params))),
            "callHierarchy/incomingCalls" => {
                Some(Ok(self.call_hierarchy(params, Direction::Incoming)))
            }
            "callHierarchy/outgoingCalls" => {
                Some(Ok(self.call_hierarchy(params, Direction::Outgoing)))
            }
            "workspace/symbol" => Some(Ok(self.workspace_symbols(params))),
            "textDocument/prepareRename" => Some(Ok(self.prepare_rename(params))),
            "textDocument/rename" => Some(self.rename(params)),
            "textDocument/inlayHint" => Some(Ok(self.inlay_hint(params))),
            "textDocument/documentSymbol" => Some(Ok(self.document_symbols(params))),
            "textDocument/codeAction" => Some(Ok(self.code_actions(params))),
            "textDocument/codeLens" => Some(Ok(code_lenses(&uri))),
            "workspace/executeCommand" => Some(self.execute_command(params)),
            _ => None,
        };

        let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
            return true;
        };

        let reply = match result {
            Some(Ok(result)) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Some(Err(message)) => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": ERROR_REQUEST_FAILED, "message": message } })
            }
            None => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": ERROR_METHOD_NOT_FOUND, "message": format!("{method} is not supported") } })
            }
        };

        send(output, &reply);

        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Incoming,
    Outgoing,
}

/// Whether the letters of `query` appear in `name` in that order.
fn is_match_for(query: &str, name: &str) -> bool {
    let mut letters = name.chars().flat_map(char::to_lowercase);

    query
        .chars()
        .all(|wanted| letters.any(|letter| letter == wanted))
}

struct SymbolFile<'a> {
    uri: &'a str,
    text: &'a str,
    query: &'a str,
}

impl SymbolFile<'_> {
    fn collect(&self, items: &[OutlineItem], container: Option<&str>, found: &mut Vec<Value>) {
        for item in items {
            if is_match_for(self.query, &item.name) {
                let mut symbol = json!({
                    "name": item.name,
                    "kind": symbol_kind(item.kind),
                    "location": { "uri": self.uri, "range": range_of(self.text, item.selection) },
                });

                if let Some(container) = container {
                    symbol["containerName"] = json!(container);
                }

                found.push(symbol);
            }

            self.collect(&item.children, Some(&item.name), found);
        }
    }
}

pub fn document_symbols(text: &str) -> Vec<Value> {
    symbols_json(text, &analyse(text).outline)
}

fn symbols_json(text: &str, items: &[OutlineItem]) -> Vec<Value> {
    items
        .iter()
        .map(|item| {
            json!({
                "name": item.name,
                "kind": symbol_kind(item.kind),
                "range": range_of(text, item.span),
                "selectionRange": range_of(text, item.selection),
                "children": symbols_json(text, &item.children),
            })
        })
        .collect()
}

const SEMANTIC_TYPES: [&str; 12] = [
    "keyword",
    "string",
    "comment",
    "number",
    "function",
    "method",
    "parameter",
    "variable",
    "property",
    "type",
    "namespace",
    "operator",
];

const SEMANTIC_MODIFIERS: [&str; 2] = ["defaultLibrary", "readonly"];
const DEFAULT_LIBRARY: u32 = 1;
const READONLY: u32 = 2;

fn semantic_type(capture: &str) -> Option<(&'static str, u32)> {
    Some(match capture {
        "function.builtin" => ("function", DEFAULT_LIBRARY),
        "variable.builtin" | "module.builtin" => ("variable", DEFAULT_LIBRARY),
        "constant" => ("variable", READONLY),
        "constant.builtin" | "boolean" => ("keyword", 0),
        "function.method" | "function.method.call" => ("method", 0),
        "variable.parameter" => ("parameter", 0),
        "string.escape" | "punctuation.special" => return None,
        "module" => ("namespace", 0),
        _ => {
            let family = capture.split('.').next().unwrap_or(capture);
            let kind = SEMANTIC_TYPES.iter().find(|kind| **kind == family)?;
            (kind, 0)
        }
    })
}

struct Cursor {
    line: usize,
    column: usize,
}

pub fn semantic_tokens(text: &str) -> Vec<u32> {
    let mut data = Vec::new();
    let mut previous = Cursor { line: 0, column: 0 };
    let mut line_starts = vec![0];
    line_starts.extend(text.match_indices('\n').map(|(index, _)| index + 1));

    for span in astral_lint::syntax::concrete::highlight(text) {
        let Some((kind, modifiers)) = semantic_type(span.name) else {
            continue;
        };

        let kind = SEMANTIC_TYPES
            .iter()
            .position(|known| *known == kind)
            .unwrap_or(0);
        let mut start = span.start;

        while start < span.end {
            let line = line_starts.partition_point(|line_start| *line_start <= start) - 1;
            let line_end = line_starts
                .get(line + 1)
                .map_or(text.len(), |next| next - 1);
            let end = span.end.min(line_end);
            let column = text[line_starts[line]..start].encode_utf16().count();
            let length = text[start..end].encode_utf16().count();

            if length > 0 {
                let delta_line = line - previous.line;

                let delta_column = if delta_line == 0 {
                    column - previous.column
                } else {
                    column
                };

                data.extend(
                    [delta_line, delta_column, length, kind]
                        .map(|value| u32::try_from(value).unwrap_or(u32::MAX)),
                );
                data.push(modifiers);
                previous = Cursor { line, column };
            }

            start = end + 1;
        }
    }

    data
}

pub fn serve(mut server: Server, input: &mut impl BufRead, output: &mut impl Write) {
    while let Some(message) = read_message(input) {
        if !server.handle(&message, output) {
            break;
        }
    }
}

pub fn lint_entries() -> ApiEntries {
    ApiEntries::new(
        api_entries(sdk_source())
            .into_values()
            .map(|entry| (entry.path, entry.kind.to_owned())),
    )
    .with_signatures(astral_lint::signatures::parse(sdk_source()))
}

fn lens(title: &str, command: &str, uri: &str) -> Value {
    json!({
        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
        "command": { "title": title, "command": command, "arguments": [uri] },
    })
}

pub fn code_lenses(uri: &str) -> Value {
    let file = uri.rsplit('/').next().unwrap_or_default();

    if uri.contains(TESTS_FOLDER) && file.ends_with(".lua") {
        return json!([lens("Run test", "astral.test", uri)]);
    }

    if file == "main.lua" {
        return json!([
            lens("Push to device", "astral.push", uri),
            lens("Open in studio", "astral.openInStudio", uri),
        ]);
    }

    json!([])
}
