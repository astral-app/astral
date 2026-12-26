use std::borrow::Cow;

use astral_base::enums::{Choice, choice, choice_names};
use astral_lint::choices::short_choices;
use astral_lint::suggest::{closest, question};
use astral_lint::syntax::concrete::{TokenKind, tokens};

const BYTECODE_SIGNATURE: u8 = 0x1b;
const SHORT: &str = "fn";
const LONG: &str = "function";

const GUTTER: &str = "| ";
const NEAR_DOT: &str = "near '.'";

/// Text that Pluto gets in place of what the author wrote.
#[derive(Clone, Copy)]
struct Replaced {
    start: usize,
    written: usize,
    becomes: usize,
}

struct Rewrite {
    start: usize,
    end: usize,
    text: Cow<'static, str>,
}

impl Rewrite {
    fn replaced(&self) -> Replaced {
        Replaced {
            start: self.start,
            written: self.end - self.start,
            becomes: self.text.len(),
        }
    }
}

fn literal(value: Choice) -> String {
    match value {
        Choice::Text(text) => format!("\"{text}\""),
        Choice::Number(number) => number.to_string(),
    }
}

fn rewrites(text: &str) -> Vec<Rewrite> {
    let keywords = tokens(text)
        .into_iter()
        .filter(|token| token.kind == TokenKind::Name && &text[token.start..token.end] == SHORT)
        .map(|token| Rewrite {
            start: token.start,
            end: token.end,
            text: Cow::Borrowed(LONG),
        });
    let choices = short_choices(text).into_iter().filter_map(|short| {
        Some(Rewrite {
            start: short.start,
            end: short.end,
            text: Cow::Owned(literal(choice(short.name).ok()?)),
        })
    });
    let mut found: Vec<Rewrite> = keywords.chain(choices).collect();

    found.sort_by_key(|rewrite| rewrite.start);
    found
}

fn columns_by_line(text: &str) -> Vec<Vec<Replaced>> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let mut columns = vec![Vec::new(); line_starts.len()];

    for rewrite in rewrites(text) {
        let line = line_starts.partition_point(|&begin| begin <= rewrite.start) - 1;
        columns[line].push(Replaced {
            start: rewrite.start - line_starts[line],
            ..rewrite.replaced()
        });
    }

    columns
}

fn original_column(desugared: usize, replaced: &[Replaced]) -> (usize, bool) {
    let mut shift = 0;

    for change in replaced {
        let start = change.start.saturating_add_signed(shift);

        if desugared >= start + change.becomes {
            shift += change.becomes.cast_signed() - change.written.cast_signed();
        } else if desugared >= start {
            let inside = (desugared - start).min(change.written);
            return (change.start + inside, true);
        } else {
            break;
        }
    }

    (desugared.saturating_add_signed(-shift), false)
}

fn echoed_line(line: &str) -> Option<(&str, usize)> {
    let (prefix, _) = line.split_once(GUTTER)?;
    let number = prefix.trim().parse::<usize>().ok()?;
    Some((prefix, number.checked_sub(1)?))
}

fn restored_caret(line: &str, replaced: &[Replaced]) -> Option<(String, bool)> {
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

/// Says what is wrong with a choice that Pluto could not read.
fn unknown_choice(message: &str, text: &str) -> Option<String> {
    let first = message
        .lines()
        .next()
        .filter(|first| first.contains(NEAR_DOT))?;
    let mut parts = first.splitn(3, ':');
    let (file, line) = (parts.next()?, parts.next()?);
    let number: usize = line.parse().ok()?;
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let (name, owners) = short_choices(text)
        .into_iter()
        .filter(|short| line_of(short.start) == number)
        .find_map(|short| Some((short.name, choice(short.name).err()?)))?;

    let problem = if owners.is_empty() {
        let hint = closest(name, choice_names())
            .map(question)
            .unwrap_or_default();
        format!("astral has no choice called '.{name}'{hint}")
    } else {
        let options: Vec<String> = owners
            .iter()
            .map(|owner| format!("astral.{owner}.{name}"))
            .collect();
        format!(
            "'.{name}' has several meanings; write {}",
            options.join(" or ")
        )
    };

    Some(message.replacen(first, &format!("{file}:{line}: {problem}"), 1))
}

pub fn restore_message(message: &str, original: &[u8]) -> String {
    let Ok(text) = std::str::from_utf8(original) else {
        return message.to_owned();
    };

    let columns = columns_by_line(text);

    if let Some(explained) = unknown_choice(message, text) {
        return explained;
    }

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
pub struct Offsets(Vec<Replaced>);

impl Offsets {
    pub fn of(original: &str) -> Self {
        Self(rewrites(original).iter().map(Rewrite::replaced).collect())
    }

    pub fn before_desugaring(&self, offset: usize) -> usize {
        original_column(offset, &self.0).0
    }
}

/// Writes out `fn` and choices such as `.Text`, which Pluto doesn't know.
pub fn desugar(source: &[u8]) -> Cow<'_, [u8]> {
    if source.first() == Some(&BYTECODE_SIGNATURE) {
        return Cow::Borrowed(source);
    }

    let Ok(text) = std::str::from_utf8(source) else {
        return Cow::Borrowed(source);
    };

    let rewrites = rewrites(text);

    if rewrites.is_empty() {
        return Cow::Borrowed(source);
    }

    let mut written = Vec::with_capacity(source.len() + rewrites.len() * LONG.len());
    let mut from = 0;

    for rewrite in rewrites {
        written.extend_from_slice(&source[from..rewrite.start]);
        written.extend_from_slice(rewrite.text.as_bytes());
        from = rewrite.end;
    }

    written.extend_from_slice(&source[from..]);
    Cow::Owned(written)
}
