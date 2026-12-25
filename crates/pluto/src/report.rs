use crate::Error;
use crate::lexer::{Sem, TK_EOS, TK_FLT, TK_INT, TK_NAME, TK_STRING, Token, token_name};
use crate::strings::Strings;

const CHUNK_NAME_LENGTH: usize = 59;
const CHUNK_TEXT_LENGTH: usize = 45;
const ELLIPSIS: &str = "...";
const WIDE_LINE: usize = 80;
const BRACKET: i32 = b')' as i32;

/// The short name of a chunk that errors and debug records show.
pub fn chunk_id(source: &[u8]) -> String {
    match source {
        [b'=', name @ ..] => {
            String::from_utf8_lossy(&name[..name.len().min(CHUNK_NAME_LENGTH)]).into_owned()
        }
        [b'@', path @ ..] if path.len() <= CHUNK_NAME_LENGTH => {
            String::from_utf8_lossy(path).into_owned()
        }
        [b'@', path @ ..] => {
            let end = &path[path.len() + ELLIPSIS.len() - CHUNK_NAME_LENGTH..];
            format!("{ELLIPSIS}{}", String::from_utf8_lossy(end))
        }
        _ => {
            let line = source
                .split(|byte| *byte == b'\n')
                .next()
                .unwrap_or_default();
            let whole = line.len() == source.len() && line.len() < CHUNK_TEXT_LENGTH;
            let shown = String::from_utf8_lossy(&line[..line.len().min(CHUNK_TEXT_LENGTH)]);
            let tail = if whole { "" } else { ELLIPSIS };
            format!("[string \"{shown}{tail}\"]")
        }
    }
}

/// What a syntax error points at.
#[derive(Clone, Copy)]
pub enum Place {
    Line(i32),
    Token(Token),
}

/// Writes syntax errors with the source line they are about.
#[derive(Clone, Copy)]
pub struct Reporter<'a> {
    pub source: &'a [u8],
    pub chunk: &'a str,
}

fn trimmed(line: &[u8]) -> &[u8] {
    line.trim_ascii_end()
}

impl Reporter<'_> {
    fn line(&self, number: i32) -> &[u8] {
        usize::try_from(number - 1)
            .ok()
            .and_then(|index| self.source.split(|byte| *byte == b'\n').nth(index))
            .map_or(&[], trimmed)
    }

    pub fn line_text(&self, number: i32) -> String {
        String::from_utf8_lossy(self.line(number)).into_owned()
    }

    /// The last line up to `number` that isn't blank, for errors about the end of the source.
    pub fn last_written_line(&self, number: i32) -> i32 {
        (1..=number)
            .rev()
            .find(|line| !self.line(*line).is_empty())
            .unwrap_or(number)
    }

    fn mark(&self, line: &[u8], place: Place) -> (usize, usize) {
        let indent = line.len() - line.trim_ascii_start().len();
        let whole = (indent, line.len());

        let Place::Token(token) = place else {
            return whole;
        };

        let line_start = line.as_ptr() as usize - self.source.as_ptr() as usize;

        let (Some(start), Some(end)) = (
            (token.start as usize).checked_sub(line_start),
            (token.end as usize).checked_sub(line_start),
        ) else {
            return whole;
        };

        if token.token == TK_EOS || start >= end || start < indent || start >= line.len() {
            return whole;
        }

        (start, end.min(line.len()))
    }

    pub fn error(&self, message: &str, label: &str, place: Place) -> Error {
        let line = match place {
            Place::Line(line) => line,
            Place::Token(token) if token.token == TK_EOS => self.last_written_line(token.line),
            Place::Token(token) => token.line,
        };

        let name = chunk_id(self.chunk.as_bytes());
        let mut report = format!("{name}:{line}: {message}");
        let text = self.line(line);

        if text.is_empty() {
            return Error::Syntax(report);
        }

        let (start, end) = self.mark(text, place);
        let shown = &text[text.len() - text.trim_ascii_start().len()..];
        let comment = (text.len() > WIDE_LINE)
            .then(|| shown.windows(2).position(|pair| pair == b"--"))
            .flatten()
            .filter(|at| *at > 0);
        let shown = trimmed(&shown[..comment.unwrap_or(shown.len())]);
        let indent = text.len() - text.trim_ascii_start().len();
        let end = end.min(indent + shown.len()).max(start + 1);

        let width = |from: usize, to: usize| {
            String::from_utf8_lossy(text.get(from..to).unwrap_or_default())
                .chars()
                .count()
        };

        let number = line.to_string();
        let gutter = " ".repeat(number.len() + 5);
        let before = " ".repeat(width(indent, start));
        let marks = "^".repeat(width(start, end).max(1));

        let label = if label.is_empty() {
            String::new()
        } else {
            format!(": {label}")
        };

        report += &format!(
            "\n    {number} | {}\n{gutter}| {before}{marks} here{label}",
            String::from_utf8_lossy(shown)
        );
        Error::Syntax(report)
    }
}

/// How an error names a token, in quotes.
pub fn quoted(token: &Token, strings: &Strings) -> String {
    match (token.token, token.sem) {
        (TK_NAME | TK_STRING, Sem::Str(text)) => {
            format!("'{}'", String::from_utf8_lossy(strings.get(text)))
        }
        (TK_INT, Sem::Int(value)) => format!("'{value}'"),
        (TK_FLT, Sem::Float(value)) => format!("'{value}'"),
        (BRACKET, _) if token.is_template_brace() => "'}'".to_owned(),
        (kind, _) => quoted_kind(kind),
    }
}

pub fn quoted_kind(token: i32) -> String {
    format!("'{}'", token_name(token))
}
