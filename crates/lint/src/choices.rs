use crate::syntax::concrete::{Token, TokenKind, tokens};

const AFTER_VALUE: [&str; 4] = [")", "]", "}", "..."];
const VALUE_WORDS: [&str; 4] = ["end", "nil", "true", "false"];
const CASE: &str = "case";

/// A choice written without the name of its enum, as in `type = .Text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortChoice<'t> {
    pub start: usize,
    pub end: usize,
    pub name: &'t str,
}

/// Whether the dot at `dot` stands where a value starts, rather than behind one.
pub fn starts_value(source: &str, before: Token, dot: Token) -> bool {
    let text = &source[before.start..before.end];

    dot.kind == TokenKind::Symbol
        && &source[dot.start..dot.end] == "."
        && match before.kind {
            TokenKind::Symbol => !AFTER_VALUE.contains(&text),
            TokenKind::Keyword => !VALUE_WORDS.contains(&text),
            TokenKind::Name => text == CASE && before.end < dot.start,
            TokenKind::InterpolationOpen => true,
            _ => false,
        }
}

pub(crate) fn starts_choice(source: &str, before: Token, dot: Token, name: Token) -> bool {
    name.kind == TokenKind::Name
        && name.start == dot.end
        && source[name.start..].starts_with(|first: char| first.is_ascii_uppercase())
        && starts_value(source, before, dot)
}

pub fn short_choices(source: &str) -> Vec<ShortChoice<'_>> {
    let all: Vec<Token> = tokens(source)
        .into_iter()
        .filter(|token| token.kind != TokenKind::Comment)
        .collect();

    all.array_windows()
        .filter(|&&[before, dot, name]| starts_choice(source, before, dot, name))
        .map(|[_, dot, name]| ShortChoice {
            start: dot.start,
            end: name.end,
            name: &source[name.start..name.end],
        })
        .collect()
}
