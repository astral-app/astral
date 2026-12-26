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

/// Whether the dot at `dot` starts a value, with the token before it and the one after it.
pub(crate) fn starts_choice(source: &str, before: Option<Token>, dot: Token, name: Token) -> bool {
    let is_name = name.kind == TokenKind::Name
        && name.start == dot.end
        && source[name.start..].starts_with(|first: char| first.is_ascii_uppercase());

    is_name
        && dot.kind == TokenKind::Symbol
        && &source[dot.start..dot.end] == "."
        && before.is_some_and(|before| {
            let text = &source[before.start..before.end];

            match before.kind {
                TokenKind::Symbol => !AFTER_VALUE.contains(&text),
                TokenKind::Keyword => !VALUE_WORDS.contains(&text),
                TokenKind::Name => text == CASE && before.end < dot.start,
                TokenKind::InterpolationOpen => true,
                _ => false,
            }
        })
}

pub fn short_choices(source: &str) -> Vec<ShortChoice<'_>> {
    let all: Vec<Token> = tokens(source)
        .into_iter()
        .filter(|token| token.kind != TokenKind::Comment)
        .collect();

    all.array_windows()
        .filter(|&&[before, dot, name]| starts_choice(source, Some(before), dot, name))
        .map(|[_, dot, name]| ShortChoice {
            start: dot.start,
            end: name.end,
            name: &source[name.start..name.end],
        })
        .collect()
}
