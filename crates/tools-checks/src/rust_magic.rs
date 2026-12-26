use std::sync::LazyLock;

use regex::Regex;

use astral_tools_build::{problems, repo};

const DECODER_PREFIXES: [&str; 3] = ["parse", "from_", "decode"];

static STRING_LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""(?:[^"\\]|\\.)*"|b'(?:[^'\\]|\\.)'|'(?:[^'\\]|\\.)'"#).expect("string pattern")
});

static FUNCTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bfn (\w+)").expect("function pattern"));

static COMPARISON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\w.])[=!]=\s*-?(?:0x[0-9a-fA-F_]+|[3-9]|\d{2,})\b")
        .expect("comparison pattern")
});

static MATCH_ARM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s+-?(?:0x[0-9a-fA-F_]+|[3-9]|\d{2,})(?:\s*\|\s*-?(?:0x[0-9a-fA-F_]+|\d+))*(?:\s+if .*)?\s*=>")
        .expect("arm pattern")
});

pub struct Finding {
    pub line: usize,
    pub text: String,
}

fn without_strings(line: &str) -> String {
    STRING_LITERAL.replace_all(line, "\"\"").into_owned()
}

fn is_declaration(code: &str) -> bool {
    let trimmed = code.trim_start();

    [
        "const ",
        "static ",
        "pub const ",
        "pub static ",
        "pub(crate) const ",
    ]
    .iter()
    .any(|prefix| trimmed.starts_with(prefix))
}

pub fn findings(source: &str) -> Vec<Finding> {
    let mut current = String::new();
    let mut found = Vec::new();

    for (index, line) in source.lines().enumerate() {
        if line.trim_start().starts_with("mod tests") {
            break;
        }

        if let Some(name) = FUNCTION.captures(line) {
            current = name[1].to_owned();
        }

        if DECODER_PREFIXES
            .iter()
            .any(|prefix| current.starts_with(prefix))
        {
            continue;
        }

        let code = without_strings(line);

        if is_declaration(&code) {
            continue;
        }

        if COMPARISON.is_match(&code) || MATCH_ARM.is_match(&code) {
            found.push(Finding {
                line: index + 1,
                text: line.trim().to_owned(),
            });
        }
    }

    found
}

pub fn check(files: &[String]) -> Result<(), String> {
    let files = files
        .iter()
        .filter(|file| !file.contains("/tests/") && !file.ends_with("tests.rs"));

    problems::check_files("rust magic numbers", files, |source| {
        findings(source)
            .into_iter()
            .map(|finding| {
                (
                    finding.line,
                    format!("name this number with a const or an enum: {}", finding.text),
                )
            })
            .collect()
    })
}

pub fn check_all() -> Result<(), String> {
    check(&repo::tracked_files(&[
        "crates/base/*.rs",
        "crates/core/*.rs",
        "crates/devices/*.rs",
        "crates/diagnostics/*.rs",
        "crates/discord/*.rs",
        "crates/graphics/*.rs",
        "crates/lua/*.rs",
        "crates/tools/*.rs",
        "crates/tools-build/*.rs",
        "crates/tools-checks/*.rs",
        "crates/wire/*.rs",
    ])?)
}
