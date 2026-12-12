use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::consts::constants;
use crate::enums::{EnumLiteral, literal_findings};
use crate::format::format;
use crate::keywords::{is_word_byte, long_keywords};
use crate::mask::code_mask;

const ALLOWED_FIELDS: [&str; 4] = [
    "astral.on_stop",
    "astral.id",
    "astral.api",
    "astral.version",
];

const SCRIPT_NAME: &str = "main.lua:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }
}

pub struct Problem {
    pub line: usize,
    pub severity: Severity,
    pub message: String,
}

impl Problem {
    pub fn to_json(&self) -> Value {
        json!({ "line": self.line, "severity": self.severity.name(), "message": self.message })
    }
}

pub struct ApiEntries {
    kinds: BTreeMap<String, String>,
    parents: BTreeSet<String>,
}

impl ApiEntries {
    pub fn new(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        let kinds: BTreeMap<String, String> = entries.into_iter().collect();
        let parents = kinds
            .keys()
            .filter_map(|path| path.rsplit_once('.').map(|(parent, _)| parent.to_owned()))
            .collect();
        Self { kinds, parents }
    }
}

pub struct LintInput<'a> {
    pub source: &'a str,
    pub entries: Option<&'a ApiEntries>,
    pub literals: &'a [EnumLiteral],
    pub warnings: &'a [String],
    pub error: Option<&'a str>,
}

fn script_location(text: &str) -> Option<(usize, &str)> {
    let start = text.find(SCRIPT_NAME)? + SCRIPT_NAME.len();
    let rest = &text[start..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let line = rest[..digits].parse().ok()?;
    let message = rest[digits..].strip_prefix(": ")?;
    Some((line, message.split('\n').next().unwrap_or_default()))
}

fn error_problems(error: Option<&str>) -> Vec<Problem> {
    error
        .and_then(script_location)
        .map(|(line, message)| Problem {
            line,
            severity: Severity::Error,
            message: message.to_owned(),
        })
        .into_iter()
        .collect()
}

fn pluto_problems(warnings: &[String]) -> Vec<Problem> {
    warnings
        .iter()
        .filter_map(|block| {
            let (line, head) = script_location(block)?;
            let detail = block
                .find("here: ")
                .map(|start| block[start + 6..].split('\n').next().unwrap_or_default());

            let message = match detail {
                Some(detail) => format!("{head}: {detail}"),
                None => head.to_owned(),
            };

            Some(Problem {
                line,
                severity: Severity::Warning,
                message,
            })
        })
        .collect()
}

fn long_keyword_problems(source: &str) -> Vec<Problem> {
    long_keywords(source)
        .into_iter()
        .map(|word| Problem {
            line: word.line,
            severity: Severity::Warning,
            message: "Write fn instead of function".into(),
        })
        .collect()
}

fn first_unknown(path: &str, entries: &ApiEntries) -> Option<String> {
    let parts: Vec<&str> = path.split('.').collect();

    for size in 2..=parts.len() {
        let prefix = parts[..size].join(".");

        if ALLOWED_FIELDS.contains(&prefix.as_str()) {
            return None;
        }

        let Some(kind) = entries.kinds.get(&prefix) else {
            return Some(prefix);
        };

        if kind == "function" || kind == "value" || !entries.parents.contains(&prefix) {
            return None;
        }
    }

    None
}

fn line_of(text: &str, index: usize) -> usize {
    text.as_bytes()[..index]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

fn astral_paths(mask: &str) -> Vec<(usize, String)> {
    let bytes = mask.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;

    while let Some(offset) = mask[index..].find("astral.") {
        let start = index + offset;
        index = start + 1;
        let preceded = start > 0
            && (is_word_byte(bytes[start - 1])
                || bytes[start - 1] == b'.'
                || bytes[start - 1] == b':');

        if preceded {
            continue;
        }

        let mut end = start + "astral".len();

        while bytes.get(end) == Some(&b'.')
            && bytes
                .get(end + 1)
                .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        {
            end += 1;

            while bytes.get(end).is_some_and(|byte| is_word_byte(*byte)) {
                end += 1;
            }
        }

        found.push((start, mask[start..end].to_owned()));
        index = end;
    }

    found
}

fn constant_problems(source: &str) -> Vec<Problem> {
    constants(source)
        .into_iter()
        .map(|constant| Problem {
            line: constant.line,
            severity: Severity::Info,
            message: format!(
                "{} never changes; declare it local {} <const> so Pluto folds it",
                constant.name, constant.name
            ),
        })
        .collect()
}

fn api_problems(source: &str, mask: &str, entries: &ApiEntries) -> Vec<Problem> {
    astral_paths(mask)
        .into_iter()
        .filter_map(|(start, path)| {
            first_unknown(&path, entries).map(|unknown| Problem {
                line: line_of(source, start),
                severity: Severity::Error,
                message: format!("{unknown} is not part of the astral API"),
            })
        })
        .collect()
}

fn literal_problems(source: &str, literals: &[EnumLiteral]) -> Vec<Problem> {
    literal_findings(source, literals)
        .into_iter()
        .map(|finding| Problem {
            line: finding.line,
            severity: Severity::Warning,
            message: format!(
                "Use {} instead of the string {:?}",
                finding.member, finding.literal
            ),
        })
        .collect()
}

fn format_problems(source: &str) -> Vec<Problem> {
    let formatted = format(source);
    let expected: Vec<&str> = formatted.split('\n').collect();
    let mut problems = Vec::new();

    for (index, line) in source.split('\n').enumerate() {
        if let Some(wanted) = expected.get(index)
            && line != *wanted
            && line.trim() == wanted.trim()
        {
            problems.push(Problem {
                line: index + 1,
                severity: Severity::Info,
                message: "Indentation differs from astral format".into(),
            });
        }

        let trimmed = line.trim_end_matches([' ', '\t']);

        if trimmed.len() != line.len() && !trimmed.trim().is_empty() {
            problems.push(Problem {
                line: index + 1,
                severity: Severity::Info,
                message: "Trailing whitespace".into(),
            });
        }
    }

    problems
}

pub fn lint(input: &LintInput) -> Vec<Problem> {
    let mask = code_mask(input.source);
    let mut problems = error_problems(input.error);
    problems.extend(pluto_problems(input.warnings));
    problems.extend(long_keyword_problems(input.source));
    problems.extend(constant_problems(input.source));

    if let Some(entries) = input.entries {
        problems.extend(api_problems(input.source, &mask, entries));
    }

    problems.extend(literal_problems(input.source, input.literals));
    problems.extend(format_problems(input.source));
    let mut seen = BTreeSet::new();
    problems.retain(|problem| seen.insert((problem.line, problem.message.clone())));
    problems.sort_by_key(|problem| (problem.line, problem.severity));
    problems
}
