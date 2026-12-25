use serde::{Deserialize, Serialize};

use crate::syntax::print_expression;
use crate::syntax::tree::{Expression, Part};

/// A piece of the text in a step: words, or a value that is put between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum TextPart {
    Text { text: String },
    Value { code: String },
}

fn escaped(text: &str) -> String {
    let mut lua = String::with_capacity(text.len());

    for symbol in text.chars() {
        match symbol {
            '\\' => lua.push_str("\\\\"),
            '"' => lua.push_str("\\\""),
            '\n' => lua.push_str("\\n"),
            '\r' => lua.push_str("\\r"),
            '\t' => lua.push_str("\\t"),
            _ if symbol.is_ascii_control() => {
                lua.push_str(&format!("\\x{:02X}", u32::from(symbol)));
            }
            _ => lua.push(symbol),
        }
    }

    lua
}

pub fn string(text: &str) -> String {
    format!("\"{}\"", escaped(text))
}

/// The Lua of a text: a plain string unless a value is put into it.
pub fn phrase(parts: &[TextPart]) -> String {
    let words = |part: &TextPart| match part {
        TextPart::Text { text } => Some(text.clone()),
        TextPart::Value { .. } => None,
    };

    if let Some(text) = parts.iter().map(words).collect::<Option<String>>() {
        return string(&text);
    }

    let inside: String = parts
        .iter()
        .map(|part| match part {
            TextPart::Text { text } => escaped(text).replace('{', "\\{"),
            TextPart::Value { code } => format!("{{{code}}}"),
        })
        .collect();

    format!("$\"{inside}\"")
}

fn digits(rest: &str, most: usize, radix: u32) -> Option<(u32, usize)> {
    let length = rest
        .chars()
        .take(most)
        .take_while(|symbol| symbol.is_digit(radix))
        .count();

    u32::from_str_radix(rest.get(..length)?, radix)
        .ok()
        .map(|value| (value, length))
}

fn escape(rest: &str) -> Option<(Vec<u8>, usize)> {
    let symbol = rest.chars().next()?;

    let known = match symbol {
        'a' => 0x07,
        'b' => 0x08,
        'f' => 0x0c,
        'n' => b'\n',
        'r' => b'\r',
        't' => b'\t',
        'v' => 0x0b,
        '\\' | '"' | '\'' | '{' | '\n' => symbol as u8,
        'x' => {
            let (value, length) = digits(&rest[1..], 2, 16)?;
            return Some((vec![u8::try_from(value).ok()?], length + 1));
        }
        'u' => {
            let (value, length) = digits(rest.strip_prefix("u{")?, 8, 16)?;
            let letter = char::from_u32(value)?.to_string();
            return Some((letter.into_bytes(), length + 3));
        }
        'z' => {
            let spaces = rest.len() - rest[1..].trim_ascii_start().len();
            return Some((Vec::new(), spaces));
        }
        _ => {
            let (value, length) = digits(rest, 3, 10)?;
            return Some((vec![u8::try_from(value).ok()?], length));
        }
    };

    Some((vec![known], 1))
}

/// What escaped text says, or nothing when it holds bytes that aren't text.
pub fn unescaped(raw: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(raw.len());
    let mut rest = raw;

    while let Some(at) = rest.find('\\') {
        bytes.extend_from_slice(&rest.as_bytes()[..at]);
        rest = &rest[at + 1..];

        if let Some((decoded, length)) = escape(rest) {
            bytes.extend(decoded);
            rest = &rest[length..];
        } else {
            bytes.push(b'\\');
        }
    }

    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8(bytes).ok()
}

fn long_text(lua: &str) -> Option<&str> {
    let level = lua.strip_prefix('[')?.find('[')?;
    let edge = level + 2;
    let inner = lua.get(edge..lua.len().checked_sub(edge)?)?;

    Some(inner.strip_prefix('\n').unwrap_or(inner))
}

/// What a string in the source says, or nothing when it holds bytes that aren't text.
pub fn literal(lua: &str) -> Option<String> {
    if let Some(text) = long_text(lua) {
        return Some(text.to_owned());
    }

    unescaped(lua.get(1..lua.len().saturating_sub(1))?)
}

fn part(part: &Part) -> Option<TextPart> {
    Some(match part {
        Part::Text { text } => TextPart::Text {
            text: unescaped(text)?,
        },
        Part::Value { value, format } => TextPart::Value {
            code: match format {
                Some(format) => format!("{}:{format}", print_expression(value)),
                None => print_expression(value),
            },
        },
    })
}

/// The parts of a text in the source, or nothing for any other expression.
pub fn parts(expression: &Expression) -> Option<Vec<TextPart>> {
    match expression {
        Expression::String { text } => Some(vec![TextPart::Text {
            text: literal(text)?,
        }]),
        Expression::Interpolated { parts, .. } => parts.iter().map(part).collect(),
        _ => None,
    }
}

/// The parts as one line, with the values in brackets.
pub fn shown(parts: &[TextPart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            TextPart::Text { text } => text.clone(),
            TextPart::Value { code } => format!("{{{code}}}"),
        })
        .collect()
}
