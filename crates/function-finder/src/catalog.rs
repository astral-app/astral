use std::collections::BTreeMap;
use std::sync::OnceLock;

use astral_lsp::{ApiEntry, library, sdk_source};

const LIBRARIES: [&str; 4] = ["string", "table", "math", "utf8"];

const GLOBALS: [&str; 12] = [
    "compareversions",
    "range",
    "rawequal",
    "rawlen",
    "sdiv",
    "smod",
    "tonumber",
    "tostring",
    "type",
    "udiv",
    "umod",
    "utonumber",
];

/// Parts of the API that only work on what they are given.
const PURE_GROUPS: [&str; 8] = [
    "astral.base64",
    "astral.flags",
    "astral.json",
    "astral.list",
    "astral.names",
    "astral.snowflake",
    "astral.text",
    "astral.toml",
];

const PURE_FUNCTIONS: [&str; 17] = [
    "astral.crypto.equal",
    "astral.crypto.hmac_sha256",
    "astral.crypto.sha256",
    "astral.i18n.compare",
    "astral.i18n.date",
    "astral.i18n.fold",
    "astral.i18n.number",
    "astral.net.url",
    "astral.time.add",
    "astral.time.days_between",
    "astral.time.from_parts",
    "astral.time.iso",
    "astral.time.parse",
    "astral.time.parts",
    "astral.time.start_of",
    "astral.time.zone",
    "astral.time.zones",
];

/// Functions whose answer is different every time.
const RANDOM: [&str; 3] = ["math.rand", "math.random", "math.randomseed"];

const CODECS: [(&str, &str, &str); 17] = [
    ("base32.decode", "(text: string): string", "Reads base32."),
    ("base32.encode", "(text: string): string", "Writes base32."),
    ("base58.decode", "(text: string): string", "Reads base58."),
    ("base58.encode", "(text: string): string", "Writes base58."),
    ("base64.decode", "(text: string): string", "Reads base64."),
    (
        "base64.encode",
        "(text: string, is_padded?: boolean): string",
        "Writes base64.",
    ),
    (
        "base64.urldecode",
        "(text: string): string",
        "Reads base64 made for addresses.",
    ),
    (
        "base64.urlencode",
        "(text: string, is_padded?: boolean): string",
        "Writes base64 that is safe in an address.",
    ),
    ("crypto.crc32", "(text: string): integer", "A CRC-32."),
    ("crypto.fnv1a", "(text: string): integer", "An FNV-1a hash."),
    ("crypto.joaat", "(text: string): integer", "A JOAAT hash."),
    ("crypto.md5", "(text: string): string", "An MD5 hash."),
    ("crypto.sha1", "(text: string): string", "A SHA-1 hash."),
    (
        "url.decode",
        "(text: string): string",
        "Turns `%20` and the like back into their characters.",
    ),
    (
        "url.encode",
        "(text: string): string",
        "Makes text safe for an address, with `%20` for a space.",
    ),
    (
        "url.parse",
        "(address: string): table",
        "Takes an address apart into its scheme, host, path, query and more.",
    ),
    ("xml.decode", "(text: string): table", "Reads XML."),
];

/// A parameter with its type as the SDK writes it.
pub struct Parameter {
    pub kind: String,
    pub is_optional: bool,
    pub is_rest: bool,
}

pub struct Function {
    pub path: String,
    pub detail: String,
    pub doc: String,
    pub parameters: Vec<Parameter>,
}

impl Function {
    /// Whether it is another name of a function that is listed too.
    pub fn is_alias(&self) -> bool {
        self.doc.starts_with("Like `") && self.doc.ends_with("`.")
    }
}

fn parameters(detail: &str) -> Vec<Parameter> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 1);

    for (index, letter) in detail.char_indices() {
        match letter {
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' | '>' => depth -= 1,
            _ => {}
        }

        if (letter == ',' && depth == 1) || (letter == ')' && depth == 0) {
            parts.push(detail[start..index].trim());
            start = index + 1;
        }

        if depth == 0 {
            break;
        }
    }

    parts
        .into_iter()
        .filter_map(|part| part.split_once(": "))
        .map(|(name, kind)| Parameter {
            kind: kind.trim_end_matches('?').to_owned(),
            is_optional: name.ends_with('?') || kind.ends_with('?'),
            is_rest: name == "...",
        })
        .collect()
}

fn function(entry: &ApiEntry) -> Function {
    Function {
        path: entry.path.clone(),
        detail: entry.detail.clone(),
        doc: entry.doc.clone(),
        parameters: parameters(&entry.detail),
    }
}

fn is_pure(path: &str) -> bool {
    if RANDOM.contains(&path) {
        return false;
    }

    match path.rsplit_once('.') {
        Some((group, _)) => {
            LIBRARIES.contains(&group)
                || PURE_GROUPS.contains(&group)
                || PURE_FUNCTIONS.contains(&path)
        }
        None => GLOBALS.contains(&path),
    }
}

fn codecs() -> impl Iterator<Item = Function> {
    CODECS.iter().map(|(path, detail, doc)| Function {
        path: (*path).to_owned(),
        detail: (*detail).to_owned(),
        doc: (*doc).to_owned(),
        parameters: parameters(detail),
    })
}

/// Functions that only work on what they are given, so trying them changes nothing.
pub fn functions() -> &'static [Function] {
    static FUNCTIONS: OnceLock<Vec<Function>> = OnceLock::new();

    FUNCTIONS.get_or_init(|| {
        let sdk: BTreeMap<String, ApiEntry> = library::declarations(sdk_source());

        library::entries()
            .values()
            .chain(sdk.values())
            .filter(|entry| entry.kind == "function" && is_pure(&entry.path))
            .map(function)
            .chain(codecs())
            .collect()
    })
}
