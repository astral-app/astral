use std::collections::BTreeMap;
use std::io::{BufReader, Write};

use astral_lint::lint::{ApiEntries, LintInput, Problem, Severity};
use regex::Regex;
use serde_json::{Value, json};

use crate::framing::{frame, read_message};
use astral_tools_build::sdk_files::FILES;

const SDK_FILE: &str = "library/astral.lua";
const CHUNK: &[u8] = b"main.lua";
const SANDBOX_MEMORY: usize = 64 << 20;
const FULL_SYNC: u8 = 1;
const COMPLETION_FUNCTION: u8 = 3;
const COMPLETION_FIELD: u8 = 5;
const COMPLETION_MODULE: u8 = 9;
const COMPLETION_ENUM: u8 = 13;
const COMPLETION_VALUE: u8 = 12;
const ERROR_METHOD_NOT_FOUND: i64 = -32601;

const USAGE: &str = "usage: astral lsp                 language server on stdin and stdout
       astral lsp --check <files>   print the diagnostics the server would show";

#[derive(Clone)]
pub struct ApiEntry {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
    pub doc: String,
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

fn enum_members(sdk: &str) -> BTreeMap<String, Vec<String>> {
    let block = Regex::new(r"(?m)^local (\w+) = \{\n((?s:.*?))\n\}").expect("enum pattern");
    let member = Regex::new(r"(?m)^\s*(\w+)\s*=").expect("member pattern");

    block
        .captures_iter(sdk)
        .map(|found| {
            let members = member
                .captures_iter(&found[2])
                .map(|item| item[1].to_owned())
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

            for member in members.into_iter().flatten() {
                add(
                    format!("{path}.{member}"),
                    "value",
                    String::new(),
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
    FILES
        .iter()
        .find(|(name, _)| *name == SDK_FILE)
        .map(|(_, text)| *text)
        .unwrap_or_default()
}

const PLATFORMS: [&str; 2] = ["ios", "android"];

pub fn syntax_error(source: &str) -> Option<String> {
    if !source.contains("ASTRAL_IOS") && !source.contains("ASTRAL_ANDROID") {
        return compile_error(source);
    }

    PLATFORMS.iter().find_map(|platform| {
        let defines = format!(
            "$define ASTRAL_IOS = {} $define ASTRAL_ANDROID = {} ",
            *platform == "ios",
            *platform == "android"
        );

        compile_error(&(defines + source))
    })
}

fn compile_error(source: &str) -> Option<String> {
    let pointer = astral_core::lua::sandbox::astral_lua_sandbox_new(SANDBOX_MEMORY, 1, 1);
    let error = unsafe { pointer.as_mut() }
        .and_then(|sandbox| unsafe { sandbox.load(source.as_bytes(), CHUNK, b"t\0") });
    unsafe { astral_core::lua::sandbox::astral_lua_sandbox_free(pointer) };

    error.map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn enum_literals() -> &'static [astral_lint::enums::EnumLiteral] {
    static LITERALS: std::sync::OnceLock<Vec<astral_lint::enums::EnumLiteral>> =
        std::sync::OnceLock::new();

    LITERALS.get_or_init(|| {
        astral_lint::enums::sdk_literals(sdk_source(), astral_lint::enums::LITERAL_ENUMS)
    })
}

pub fn diagnostics(source: &str, entries: &ApiEntries) -> Vec<Problem> {
    let error = syntax_error(source);

    astral_lint::lint::lint(&LintInput {
        source,
        entries: Some(entries),
        literals: enum_literals(),
        warnings: &[],
        error: error.as_deref(),
    })
}

fn severity_number(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Info => 3,
    }
}

fn diagnostic_json(problem: &Problem, source: &str) -> Value {
    let line = problem.line.saturating_sub(1);
    let length = source
        .split('\n')
        .nth(line)
        .map_or(0, |text| text.encode_utf16().count());

    json!({
        "range": { "start": { "line": line, "character": 0 }, "end": { "line": line, "character": length } },
        "severity": severity_number(problem.severity),
        "source": "astral",
        "message": problem.message,
    })
}

fn completion_kind(kind: &str) -> u8 {
    match kind {
        "function" => COMPLETION_FUNCTION,
        "enum" => COMPLETION_ENUM,
        "value" => COMPLETION_VALUE,
        "table" => COMPLETION_MODULE,
        _ => COMPLETION_FIELD,
    }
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

fn path_at(text: &str, offset: usize) -> String {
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

struct Server {
    documents: BTreeMap<String, String>,
    entries: BTreeMap<String, ApiEntry>,
    lint_entries: ApiEntries,
    version: &'static str,
}

fn send(output: &mut impl Write, message: &Value) {
    let _ = output.write_all(&frame(message));
    let _ = output.flush();
}

impl Server {
    fn new() -> Self {
        let entries = api_entries(sdk_source());
        let lint_entries = ApiEntries::new(
            entries
                .values()
                .map(|entry| (entry.path.clone(), entry.kind.to_owned())),
        );

        Self {
            documents: BTreeMap::new(),
            entries,
            lint_entries,
            version: "",
        }
    }

    fn publish(&self, output: &mut impl Write, uri: &str) {
        let Some(text) = self.documents.get(uri) else {
            return;
        };

        let items: Vec<Value> = diagnostics(text, &self.lint_entries)
            .iter()
            .map(|problem| diagnostic_json(problem, text))
            .collect();
        send(
            output,
            &json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": items } }),
        );
    }

    fn offset(&self, params: &Value) -> Option<(&str, usize)> {
        let text = self
            .documents
            .get(params["textDocument"]["uri"].as_str()?)?;
        let line = usize::try_from(params["position"]["line"].as_u64()?).ok()?;
        let character = usize::try_from(params["position"]["character"].as_u64()?).ok()?;

        Some((text, position_offset(text, line, character)))
    }

    fn completion(&self, params: &Value) -> Value {
        let Some((text, offset)) = self.offset(params) else {
            return json!([]);
        };

        let items: Vec<Value> = completions(&self.entries, path_before(text, offset))
            .into_iter()
            .map(|entry| {
                let label = entry.path.rsplit('.').next().unwrap_or(&entry.path);
                json!({ "label": label, "kind": completion_kind(entry.kind), "detail": entry.detail, "documentation": entry.doc })
            })
            .collect();

        json!(items)
    }

    fn hover(&self, params: &Value) -> Value {
        let Some((text, offset)) = self.offset(params) else {
            return Value::Null;
        };

        let Some(entry) = self.entries.get(&path_at(text, offset)) else {
            return Value::Null;
        };

        let signature = format!("```pluto\n{}{}\n```", entry.path, entry.detail);

        let value = if entry.doc.is_empty() {
            signature
        } else {
            format!("{signature}\n\n{}", entry.doc)
        };

        json!({ "contents": { "kind": "markdown", "value": value } })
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

    fn capabilities(&self) -> Value {
        json!({
            "capabilities": {
                "textDocumentSync": FULL_SYNC,
                "completionProvider": { "triggerCharacters": ["."] },
                "hoverProvider": true,
                "documentFormattingProvider": true,
            },
            "serverInfo": { "name": "astral", "version": self.version },
        })
    }

    fn handle(&mut self, message: &Value, output: &mut impl Write) -> bool {
        let method = message["method"].as_str().unwrap_or_default();
        let params = &message["params"];
        let uri = params["textDocument"]["uri"]
            .as_str()
            .unwrap_or_default()
            .to_owned();

        let result = match method {
            "initialize" => Some(self.capabilities()),
            "shutdown" => Some(Value::Null),
            "exit" => return false,
            "textDocument/didOpen" => {
                self.documents.insert(
                    uri.clone(),
                    params["textDocument"]["text"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
                self.publish(output, &uri);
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

                self.publish(output, &uri);
                None
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                send(
                    output,
                    &json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": [] } }),
                );
                None
            }
            "textDocument/completion" => Some(self.completion(params)),
            "textDocument/hover" => Some(self.hover(params)),
            "textDocument/formatting" => Some(self.formatting(params)),
            _ => None,
        };

        let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
            return true;
        };

        let reply = match result {
            Some(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            None => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": ERROR_METHOD_NOT_FOUND, "message": format!("{method} is not supported") } })
            }
        };

        send(output, &reply);

        true
    }
}

fn serve(version: &'static str) -> Result<(), String> {
    let mut server = Server {
        version,
        ..Server::new()
    };

    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();

    while let Some(message) = read_message(&mut input) {
        if !server.handle(&message, &mut output) {
            break;
        }
    }

    Ok(())
}

fn file_problems(files: &[String]) -> Result<Vec<(String, Problem)>, String> {
    let server = Server::new();
    let mut found = Vec::new();

    for file in files {
        let path = astral_tools_build::repo::path(&[file.as_str()]);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read {file}: {error}"))?;
        found.extend(
            diagnostics(&text, &server.lint_entries)
                .into_iter()
                .map(|problem| (file.clone(), problem)),
        );
    }

    Ok(found)
}

fn failures(found: &[(String, Problem)]) -> Result<(), String> {
    let errors: Vec<String> = found
        .iter()
        .filter(|(_, problem)| problem.severity == Severity::Error)
        .map(|(file, problem)| format!("{file}:{}: {}", problem.line, problem.message))
        .collect();

    if errors.is_empty() {
        return Ok(());
    }

    Err(errors.join("\n"))
}

pub fn check_errors(files: &[String]) -> Result<(), String> {
    failures(&file_problems(files)?)
}

pub fn check_files(files: &[String]) -> Result<(), String> {
    let found = file_problems(files)?;

    for (file, problem) in found
        .iter()
        .filter(|(_, problem)| problem.severity != Severity::Error)
    {
        println!("{file}:{}: {}", problem.line, problem.message);
    }

    failures(&found)
}

pub fn run(arguments: &[String], version: &'static str) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        None => serve(version),
        Some("--check") if arguments.len() > 1 => check_files(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}
