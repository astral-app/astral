use std::borrow::Cow;

use astral_lint::syntax::concrete::{TokenKind, tokens};

const BYTECODE_SIGNATURE: u8 = 0x1b;
const SHORT: &str = "fn";
const LONG: &[u8] = b"function";

const GROWTH: usize = LONG.len() - SHORT.len();
const GUTTER: &str = "| ";

fn short_starts(text: &str) -> Vec<usize> {
    tokens(text)
        .iter()
        .filter(|token| token.kind == TokenKind::Name && &text[token.start..token.end] == SHORT)
        .map(|token| token.start)
        .collect()
}

fn columns_by_line(text: &str) -> Vec<Vec<usize>> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let mut columns = vec![Vec::new(); line_starts.len()];

    for start in short_starts(text) {
        let line = line_starts.partition_point(|&begin| begin <= start) - 1;
        columns[line].push(start - line_starts[line]);
    }

    columns
}

fn original_column(desugared: usize, replaced: &[usize]) -> (usize, bool) {
    let mut shift = 0;

    for &column in replaced {
        let start = column + shift;

        if desugared >= start + LONG.len() {
            shift += GROWTH;
        } else if desugared >= start {
            return (column + (desugared - start).min(SHORT.len()), true);
        } else {
            break;
        }
    }

    (desugared - shift, false)
}

fn echoed_line(line: &str) -> Option<(&str, usize)> {
    let (prefix, _) = line.split_once(GUTTER)?;
    let number = prefix.trim().parse::<usize>().ok()?;
    Some((prefix, number.checked_sub(1)?))
}

fn restored_caret(line: &str, replaced: &[usize]) -> Option<(String, bool)> {
    let (prefix, rest) = line.split_once(GUTTER)?;

    if !prefix.trim().is_empty() {
        return None;
    }

    let indent = rest.len() - rest.trim_start_matches(' ').len();
    let carets = rest[indent..].len() - rest[indent..].trim_start_matches('^').len();

    if carets == 0 {
        return None;
    }

    let tail = &rest[indent + carets..];
    let (start, inside) = original_column(indent, replaced);
    let (end, _) = original_column(indent + carets, replaced);
    let width = end.saturating_sub(start).max(1);
    Some((
        format!(
            "{prefix}{GUTTER}{}{}{tail}",
            " ".repeat(start),
            "^".repeat(width)
        ),
        inside,
    ))
}

pub fn restore_message(message: &str, original: &[u8]) -> String {
    let Ok(text) = std::str::from_utf8(original) else {
        return message.to_owned();
    };

    let columns = columns_by_line(text);

    if columns.iter().all(Vec::is_empty) {
        return message.to_owned();
    }

    let source_lines: Vec<&str> = text.split('\n').collect();
    let mut current: Option<usize> = None;
    let mut points_at_fn = false;
    let mut restored = Vec::new();

    for line in message.split('\n') {
        if let Some((prefix, index)) = echoed_line(line)
            && let Some(source) = source_lines.get(index)
        {
            current = Some(index);
            restored.push(format!("{prefix}{GUTTER}{source}"));
            continue;
        }

        let replaced = current.and_then(|index| columns.get(index));

        if let Some(replaced) = replaced
            && let Some((caret, inside)) = restored_caret(line, replaced)
        {
            points_at_fn |= inside;
            restored.push(caret);
            continue;
        }

        restored.push(line.to_owned());
    }

    let joined = restored.join("\n");

    if points_at_fn {
        joined.replacen("'function'", "'fn'", 1)
    } else {
        joined
    }
}

/// Where text of a file stood before `desugar`.
pub struct Offsets(Vec<usize>);

impl Offsets {
    pub fn of(original: &str) -> Self {
        Self(short_starts(original))
    }

    pub fn before_desugaring(&self, offset: usize) -> usize {
        original_column(offset, &self.0).0
    }
}

pub fn desugar(source: &[u8]) -> Cow<'_, [u8]> {
    if source.first() == Some(&BYTECODE_SIGNATURE) {
        return Cow::Borrowed(source);
    }

    let Ok(text) = std::str::from_utf8(source) else {
        return Cow::Borrowed(source);
    };

    let starts = short_starts(text);

    if starts.is_empty() {
        return Cow::Borrowed(source);
    }

    let mut written = Vec::with_capacity(source.len() + starts.len() * GROWTH);
    let mut from = 0;

    for start in starts {
        written.extend_from_slice(&source[from..start]);
        written.extend_from_slice(LONG);
        from = start + SHORT.len();
    }

    written.extend_from_slice(&source[from..]);
    Cow::Owned(written)
}
