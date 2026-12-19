use std::collections::BTreeSet;
use std::path::Path;

use astral_lint::syntax::concrete::{Token, TokenKind, tokens};

const REQUIRE: &str = "require";
const SHARED_PREFIX: char = '@';

fn meaningful(text: &str) -> Vec<Token> {
    tokens(text)
        .into_iter()
        .filter(|token| token.kind != TokenKind::Comment)
        .collect()
}

fn quoted(text: &str, token: &Token) -> Option<String> {
    if token.kind != TokenKind::QuotedString {
        return None;
    }
    let literal = &text[token.start..token.end];
    let inner = literal.get(1..literal.len().checked_sub(1)?)?;
    (!inner.contains('\\')).then(|| inner.to_owned())
}

pub fn required_names(text: &str) -> Vec<String> {
    let found = meaningful(text);
    let mut names = Vec::new();
    for (at, token) in found.iter().enumerate() {
        if token.kind != TokenKind::Name || &text[token.start..token.end] != REQUIRE {
            continue;
        }
        let Some(next) = found.get(at + 1) else {
            continue;
        };
        let argument = if &text[next.start..next.end] == "(" {
            found.get(at + 2)
        } else {
            Some(next)
        };
        if let Some(name) = argument.and_then(|argument| quoted(text, argument)) {
            names.push(name);
        }
    }
    names
}

pub fn module_path(name: &str) -> String {
    format!("{}.lua", name.replace('.', "/"))
}

pub fn missing_modules(
    folder: &Path,
    sources: &[String],
    shipped: &BTreeSet<String>,
) -> Vec<String> {
    let mut missing = BTreeSet::new();
    for source in sources {
        let Ok(text) = std::fs::read_to_string(folder.join(source)) else {
            continue;
        };
        for name in required_names(&text) {
            if name.starts_with(SHARED_PREFIX) || shipped.contains(&module_path(&name)) {
                continue;
            }
            missing.insert(format!(
                "{source} requires \"{name}\", but {} is not in the plugin",
                module_path(&name)
            ));
        }
    }
    missing.into_iter().collect()
}
