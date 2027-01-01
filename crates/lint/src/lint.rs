use std::collections::{BTreeMap, BTreeSet};

use astral_pluto::METHOD_CALL_IN_TERNARY;
use serde::Serialize;

use crate::consts::constants;
use crate::enums::{EnumLiteral, literal_findings};
use crate::format::indented;
use crate::keywords::{is_word_byte, long_keywords};
use crate::mask::code_mask;
use crate::signatures::{Param, Signature};
use crate::syntax::parse_expression;
use crate::syntax::tree::Expression;

const ALLOWED_FIELDS: [&str; 4] = [
    "astral.on_stop",
    "astral.id",
    "astral.api",
    "astral.version",
];

const SCRIPT_NAME: &str = "main.lua:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Serialize)]
pub struct Problem {
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<usize>,
    pub severity: Severity,
    pub message: String,
    #[serde(skip)]
    pub fix: Option<Fix>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    /// What the editor offers; what the text becomes when there is none.
    pub title: Option<String>,
}

impl Problem {
    pub fn new(line: usize, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            line,
            column: None,
            length: None,
            severity,
            message: message.into(),
            fix: None,
        }
    }

    /// A problem about the text between two offsets on one line. The column starts at 1 and counts
    /// UTF-16 units, as editors do.
    pub fn marking(
        source: &str,
        start: usize,
        end: usize,
        severity: Severity,
        message: impl Into<String>,
    ) -> Self {
        let before = &source[..start];
        let line = &before[before.rfind('\n').map_or(0, |at| at + 1)..];
        let marked = source[start..end].lines().next().unwrap_or_default();

        Self {
            column: Some(line.encode_utf16().count() + 1),
            length: Some(marked.encode_utf16().count().max(1)),
            ..Self::new(line_of(source, start), severity, message)
        }
    }

    #[must_use]
    pub fn with_fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }
}

pub struct ApiEntries {
    kinds: BTreeMap<String, String>,
    parents: BTreeSet<String>,
    signatures: BTreeMap<String, Signature>,
}

impl ApiEntries {
    pub fn new(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        let kinds: BTreeMap<String, String> = entries.into_iter().collect();
        let parents = kinds
            .keys()
            .filter_map(|path| path.rsplit_once('.').map(|(parent, _)| parent.to_owned()))
            .collect();

        Self {
            kinds,
            parents,
            signatures: BTreeMap::new(),
        }
    }

    pub fn suggestion(&self, unknown: &str) -> Option<String> {
        let (parent, name) = unknown.rsplit_once('.')?;
        let siblings = self
            .kinds
            .keys()
            .filter_map(|path| path.rsplit_once('.'))
            .filter(|(holder, _)| *holder == parent)
            .map(|(_, sibling)| sibling);

        if let Some(sibling) = crate::suggest::closest(name, siblings) {
            return Some(format!("{parent}.{sibling}"));
        }

        let mut elsewhere = self.kinds.keys().filter(|path| {
            path.rsplit_once('.')
                .is_some_and(|(holder, found)| found == name && holder != parent)
        });
        let found = elsewhere.next()?;

        elsewhere.next().is_none().then(|| found.clone())
    }

    /// The members of the enum at `path`; nothing when it is no enum.
    pub fn members(&self, path: &str) -> Vec<String> {
        if self.kinds.get(path).is_none_or(|kind| kind != "enum") {
            return Vec::new();
        }

        let prefix = format!("{path}.");

        self.kinds
            .range(prefix.clone()..)
            .map_while(|(member, _)| member.strip_prefix(&prefix))
            .map(str::to_owned)
            .collect()
    }

    pub fn is_function(&self, path: &str) -> bool {
        self.kinds.get(path).is_some_and(|kind| kind == "function")
    }

    #[must_use]
    /// Whether a function's answer can be nil although nothing went wrong.
    pub fn may_find_nothing(&self, path: &str) -> bool {
        self.signatures
            .get(path)
            .and_then(|signature| signature.returns.as_ref())
            .is_some_and(|kinds| kinds.contains("nil"))
    }

    pub fn with_signatures(mut self, signatures: impl IntoIterator<Item = Signature>) -> Self {
        self.signatures = signatures
            .into_iter()
            .map(|signature| (format!("astral.{}", signature.path), signature))
            .collect();
        self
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

fn char_offset(text: &str, count: usize) -> usize {
    text.char_indices()
        .nth(count)
        .map_or(text.len(), |(offset, _)| offset)
}

/// The offsets a compiler error underlines with `^^^`.
fn underlined(source: &str, line: usize, error: &str) -> Option<(usize, usize)> {
    let mut rows = error
        .lines()
        .skip_while(|row| !row.starts_with("    "))
        .skip(1);
    let (_, marks) = rows.next()?.split_once("| ")?;
    let before = marks.chars().take_while(|mark| *mark == ' ').count();
    let length = marks[before..]
        .chars()
        .take_while(|mark| *mark == '^')
        .count();
    let text = source.split('\n').nth(line.checked_sub(1)?)?;
    let row = text.as_ptr() as usize - source.as_ptr() as usize;
    let indent = text.len() - text.trim_ascii_start().len();
    let start = indent + char_offset(&text[indent..], before);
    let end = start + char_offset(&text[start..], length);

    (start < end).then_some((row + start, row + end))
}

fn in_brackets(source: &str, start: usize, end: usize) -> Fix {
    Fix {
        start,
        end,
        replacement: format!("({})", &source[start..end]),
        title: None,
    }
}

fn error_problems(source: &str, error: Option<&str>) -> Vec<Problem> {
    let Some((line, message)) = error.and_then(script_location) else {
        return Vec::new();
    };

    let first = match error.and_then(|error| underlined(source, line, error)) {
        Some((start, end)) => {
            let problem = Problem::marking(source, start, end, Severity::Error, message);

            if message == METHOD_CALL_IN_TERNARY {
                problem.with_fix(in_brackets(source, start, end))
            } else {
                problem
            }
        }
        None => Problem::new(line, Severity::Error, message),
    };

    let mut problems = vec![first];
    problems.extend(crate::mistakes::others(source, line));

    problems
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

            Some(Problem::new(line, Severity::Warning, message))
        })
        .collect()
}

fn long_keyword_problems(source: &str) -> Vec<Problem> {
    long_keywords(source)
        .into_iter()
        .map(|word| Problem::new(word.line, Severity::Warning, "Write fn instead of function"))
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
        .map(|constant| {
            Problem::new(
                constant.line,
                Severity::Info,
                format!(
                    "{} never changes; declare it local {} <const> so Pluto folds it",
                    constant.name, constant.name
                ),
            )
        })
        .collect()
}

fn unknown_api(source: &str, start: usize, unknown: &str, entries: &ApiEntries) -> Problem {
    let problem = |hint: String| {
        Problem::new(
            line_of(source, start),
            Severity::Error,
            format!("{unknown} is not part of the astral API{hint}"),
        )
    };

    match entries.suggestion(unknown) {
        Some(meant) => problem(crate::suggest::question(&meant)).with_fix(Fix {
            start,
            end: start + unknown.len(),
            replacement: meant,
            title: None,
        }),
        None => problem(String::new()),
    }
}

fn api_problems(source: &str, mask: &str, entries: &ApiEntries) -> Vec<Problem> {
    astral_paths(mask)
        .into_iter()
        .filter_map(|(start, path)| {
            first_unknown(&path, entries)
                .map(|unknown| unknown_api(source, start, &unknown, entries))
        })
        .collect()
}

fn closing_paren(mask: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (offset, byte) in mask.as_bytes()[open..].iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;

                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }

    None
}

fn single(kind: &'static str) -> Option<BTreeSet<&'static str>> {
    Some(BTreeSet::from([kind]))
}

fn dotted_path(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Name { name } => Some(name.clone()),
        Expression::Member { object, name, .. } => Some(format!("{}.{name}", dotted_path(object)?)),
        _ => None,
    }
}

fn argument_kinds(argument: &Expression, entries: &ApiEntries) -> Option<BTreeSet<&'static str>> {
    match argument {
        Expression::Nil => single("nil"),
        Expression::True | Expression::False => single("boolean"),
        Expression::Number { .. } => single("number"),
        Expression::String { .. } | Expression::Interpolated { .. } => single("string"),
        Expression::Function { .. } | Expression::Lambda { .. } => single("function"),
        Expression::Table { .. } => single("table"),
        Expression::Paren { inner } => argument_kinds(inner, entries),
        Expression::Call { callee, .. } => entries
            .signatures
            .get(&dotted_path(callee)?)?
            .returns
            .clone(),
        _ => None,
    }
}

fn call_arguments(source: &str, mask: &str, start: usize, path: &str) -> Option<Vec<Expression>> {
    let open = start + path.len();

    if mask.as_bytes().get(open) != Some(&b'(') {
        return None;
    }

    let close = closing_paren(mask, open)?;

    match parse_expression(&source[start..=close]).ok()? {
        Expression::Call { arguments, .. } => Some(arguments),
        _ => None,
    }
}

fn mismatches(
    path: &str,
    params: &[Param],
    arguments: &[Expression],
    entries: &ApiEntries,
) -> Vec<String> {
    let mut found = Vec::new();

    for (index, (param, argument)) in params.iter().zip(arguments).enumerate() {
        if matches!(argument, Expression::Vararg) {
            break;
        }

        let (Some(kinds), Some(given)) = (&param.kinds, argument_kinds(argument, entries)) else {
            continue;
        };

        if kinds.is_disjoint(&given) {
            let expected: Vec<&str> = kinds.iter().copied().collect();
            let got: Vec<&str> = given.iter().copied().collect();
            found.push(format!(
                "{path}: argument {} '{}' expects {}, got {}",
                index + 1,
                param.name,
                expected.join(" or "),
                got.join(" or ")
            ));
        }
    }

    found
}

fn argument_problems(source: &str, mask: &str, entries: &ApiEntries) -> Vec<Problem> {
    let mut problems = Vec::new();

    for (start, path) in astral_paths(mask) {
        let Some(signature) = entries.signatures.get(&path) else {
            continue;
        };

        let Some(arguments) = call_arguments(source, mask, start, &path) else {
            continue;
        };

        for message in mismatches(&path, &signature.params, &arguments, entries) {
            problems.push(Problem::new(
                line_of(source, start),
                Severity::Warning,
                message,
            ));
        }
    }

    problems
}

fn missing_value_problems(source: &str, entries: &ApiEntries) -> Vec<Problem> {
    crate::missing_values::findings(source, &|path| entries.may_find_nothing(path))
        .into_iter()
        .map(|finding| {
            let (start, end) = (finding.start, finding.end);

            Problem::marking(source, start, end, Severity::Warning, finding.message)
        })
        .collect()
}

fn modern_problems(source: &str, entries: &ApiEntries) -> Vec<Problem> {
    crate::modern::findings(source, &|path| entries.is_function(path))
        .into_iter()
        .map(|finding| Problem::new(finding.line, Severity::Warning, finding.message))
        .collect()
}

fn case_problems(source: &str, entries: &ApiEntries) -> Vec<Problem> {
    crate::cases::findings(source, &|path| entries.members(path))
        .into_iter()
        .map(|finding| {
            Problem::new(
                line_of(source, finding.start),
                Severity::Warning,
                finding.message,
            )
        })
        .collect()
}

fn hot_path_problems(source: &str) -> Vec<Problem> {
    crate::hot_path::findings(source)
        .iter()
        .map(crate::hot_path::problem)
        .collect()
}

fn impossible_problems(source: &str) -> Vec<Problem> {
    crate::impossible::findings(source)
        .into_iter()
        .map(|finding| {
            let (start, end) = (finding.start, finding.end);

            Problem::marking(source, start, end, Severity::Warning, finding.message)
        })
        .collect()
}

fn literal_problems(source: &str, literals: &[EnumLiteral]) -> Vec<Problem> {
    literal_findings(source, literals)
        .into_iter()
        .map(|finding| {
            Problem::new(
                finding.line,
                Severity::Warning,
                format!(
                    "Use {} instead of the string {:?}",
                    finding.member, finding.literal
                ),
            )
        })
        .collect()
}

fn format_problems(source: &str) -> Vec<Problem> {
    let formatted = indented(source);
    let expected: Vec<&str> = formatted.split('\n').collect();
    let mut problems = Vec::new();

    for (index, line) in source.split('\n').enumerate() {
        if let Some(wanted) = expected.get(index)
            && line != *wanted
            && line.trim() == wanted.trim()
        {
            problems.push(Problem::new(
                index + 1,
                Severity::Info,
                "Indentation differs from astral format",
            ));
        }

        let trimmed = line.trim_end_matches([' ', '\t']);

        if trimmed.len() != line.len() && !trimmed.trim().is_empty() {
            problems.push(Problem::new(
                index + 1,
                Severity::Info,
                "Trailing whitespace",
            ));
        }
    }

    problems
}

pub fn lint(input: &LintInput) -> Vec<Problem> {
    let mask = code_mask(input.source);
    let mut problems = error_problems(input.source, input.error);
    problems.extend(pluto_problems(input.warnings));
    problems.extend(long_keyword_problems(input.source));
    problems.extend(constant_problems(input.source));

    if let Some(entries) = input.entries {
        problems.extend(api_problems(input.source, &mask, entries));
        problems.extend(argument_problems(input.source, &mask, entries));
        problems.extend(missing_value_problems(input.source, entries));
        problems.extend(modern_problems(input.source, entries));
        problems.extend(case_problems(input.source, entries));
    }

    problems.extend(literal_problems(input.source, input.literals));
    problems.extend(hot_path_problems(input.source));
    problems.extend(impossible_problems(input.source));
    problems.extend(crate::shared_tables::problems(input.source));
    problems.extend(crate::taken_blocks::problems(input.source));
    problems.extend(format_problems(input.source));
    let mut seen = BTreeSet::new();
    problems.retain(|problem| seen.insert((problem.line, problem.message.clone())));
    problems.sort_by_key(|problem| (problem.line, problem.severity));
    problems
}
