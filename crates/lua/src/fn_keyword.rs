use std::borrow::Cow;

use astral_lint::syntax::concrete::{TokenKind, tokens};

const BYTECODE_SIGNATURE: u8 = 0x1b;
const SHORT: &str = "fn";
const LONG: &[u8] = b"function";

pub fn desugar(source: &[u8]) -> Cow<'_, [u8]> {
    if source.first() == Some(&BYTECODE_SIGNATURE) {
        return Cow::Borrowed(source);
    }

    let Ok(text) = std::str::from_utf8(source) else {
        return Cow::Borrowed(source);
    };

    let starts: Vec<usize> = tokens(text)
        .iter()
        .filter(|token| token.kind == TokenKind::Name && &text[token.start..token.end] == SHORT)
        .map(|token| token.start)
        .collect();

    if starts.is_empty() {
        return Cow::Borrowed(source);
    }

    let mut written = Vec::with_capacity(source.len() + starts.len() * (LONG.len() - SHORT.len()));
    let mut from = 0;

    for start in starts {
        written.extend_from_slice(&source[from..start]);
        written.extend_from_slice(LONG);
        from = start + SHORT.len();
    }

    written.extend_from_slice(&source[from..]);
    Cow::Owned(written)
}
