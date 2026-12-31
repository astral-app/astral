use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::ApiEntry;

pub const KEYWORDS: [&str; 35] = [
    "and", "break", "case", "class", "continue", "default", "defer", "do", "else", "elseif", "end",
    "enum", "export", "false", "fn", "for", "goto", "if", "in", "is", "local", "match", "new",
    "nil", "not", "or", "record", "repeat", "return", "switch", "then", "true", "try", "until",
    "while",
];

pub const GLOBALS: [&str; 42] = [
    "assert",
    "base32",
    "base58",
    "base64",
    "bigint",
    "buffer",
    "callonce",
    "canvas",
    "compareversions",
    "coroutine",
    "crypto",
    "dumpvar",
    "error",
    "exportvar",
    "getmetatable",
    "ipairs",
    "math",
    "next",
    "pairs",
    "pcall",
    "print",
    "range",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "regex",
    "require",
    "select",
    "setmetatable",
    "string",
    "table",
    "tonumber",
    "tostring",
    "type",
    "unpack",
    "url",
    "utf8",
    "warn",
    "wcall",
    "xml",
    "xpcall",
];

const SOURCE: &str = include_str!("../../../packages/sdk/library/pluto.lua");

/// The annotated declarations of the functions that Pluto itself has.
pub fn source() -> &'static str {
    SOURCE
}

/// The type at the start of `text`, without the name or note after it.
fn type_of(text: &str) -> &str {
    let mut depth = 0;
    let mut previous = ' ';

    for (index, letter) in text.char_indices() {
        match letter {
            '(' | '<' | '{' | '[' => depth += 1,
            ')' | '>' | '}' | ']' => depth -= 1,
            ' ' if depth == 0 && previous != ':' => return &text[..index],
            _ => {}
        }

        previous = letter;
    }

    text
}

fn signature(notes: &[&str]) -> String {
    let parameters: Vec<String> = notes
        .iter()
        .filter_map(|note| note.strip_prefix("@param ")?.split_once(' '))
        .map(|(name, kind)| format!("{name}: {}", type_of(kind)))
        .collect();

    let returns: Vec<String> = notes
        .iter()
        .filter_map(|note| note.strip_prefix("@return "))
        .map(|kind| {
            let more = if kind.ends_with("...") { "..." } else { "" };
            format!("{}{more}", type_of(kind))
        })
        .collect();

    let returned = if returns.is_empty() {
        String::new()
    } else {
        format!(": {}", returns.join(", "))
    };

    format!("({}){returned}", parameters.join(", "))
}

fn declared(line: &str, notes: &[&str]) -> Option<ApiEntry> {
    let doc: Vec<&str> = notes
        .iter()
        .copied()
        .filter(|note| !note.starts_with('@'))
        .collect();

    let (path, kind, detail) = if let Some(rest) = line.strip_prefix("function ") {
        (rest.split_once('(')?.0, "function", signature(notes))
    } else {
        let (path, _) = line.split_once(" = ")?;
        let detail = notes.iter().find_map(|note| note.strip_prefix("@type "));

        match detail {
            Some(detail) => (path, "value", format!(": {detail}")),
            None => (path, "table", String::new()),
        }
    };

    Some(ApiEntry {
        path: path.to_owned(),
        kind,
        detail,
        doc: doc.join(" "),
    })
}

/// What annotated Lua declares, by name.
pub fn declarations(source: &'static str) -> BTreeMap<String, ApiEntry> {
    let mut found = BTreeMap::new();
    let mut notes = Vec::new();

    for line in source.lines() {
        if let Some(note) = line.strip_prefix("---") {
            notes.push(note);
            continue;
        }

        if let Some(entry) = declared(line, &notes) {
            found.insert(entry.path.clone(), entry);
        }

        notes.clear();
    }

    found
}

/// Pluto's own functions, values and libraries by name, such as `string.strip`.
pub fn entries() -> &'static BTreeMap<String, ApiEntry> {
    static ENTRIES: OnceLock<BTreeMap<String, ApiEntry>> = OnceLock::new();

    ENTRIES.get_or_init(|| declarations(SOURCE))
}

/// What a library that every plugin has as a global holds.
pub fn members(library: &str) -> impl Iterator<Item = &'static ApiEntry> {
    let prefix = format!("{library}.");

    entries()
        .values()
        .filter(move |entry| entry.path.starts_with(&prefix))
}

/// The functions of `library` that a value takes as methods, without those that don't take it first.
pub fn methods(library: &str) -> impl Iterator<Item = &'static ApiEntry> {
    let skipped: &[&str] = match library {
        "string" => &[
            "char",
            "fromhex",
            "pack",
            "packsize",
            "formatint",
            "uformat",
            "unpack",
        ],
        _ => &["create", "pack", "getn"],
    };

    members(library)
        .filter(|entry| entry.kind == "function")
        .filter(move |entry| !skipped.contains(&entry.name()))
}
