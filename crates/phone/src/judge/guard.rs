use astral_core::lua::callbacks::{self, Handler};
use serde::Serialize;

const TIMERS: [&str; 2] = ["astral.time.every", "astral.time.after"];
const WORDS: [&str; 2] = ["function", "fn"];
const INDENT: &str = "\t";

const LESS_MOTION: [&str; 2] = [
    "local screen = astral.ui.screen()",
    "if screen and screen.reduced_motion then return end",
];

/// The source with one timer that does nothing while the phone asks for less motion.
#[derive(Debug, PartialEq, Serialize)]
pub struct Guarded {
    pub line: usize,
    pub source: String,
}

fn word_at(source: &str, at: usize) -> Option<&'static str> {
    let rest = source.get(at..)?;

    WORDS.into_iter().find(|word| {
        rest.strip_prefix(word)
            .is_some_and(|after| after.starts_with(['(', ' ']))
    })
}

fn named(source: &str, name: &str) -> Option<usize> {
    WORDS.into_iter().find_map(|word| {
        source.match_indices(word).map(|(at, _)| at).find(|at| {
            source[at + word.len()..]
                .trim_start()
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('('))
        })
    })
}

fn definition(source: &str, handler: &Handler) -> Option<usize> {
    if word_at(source, handler.at).is_some() {
        return Some(handler.at);
    }

    let name: String = source[handler.at..]
        .chars()
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect();

    named(source, &name)
}

fn body_start(source: &str, function: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (at, letter) in source[function..].char_indices() {
        match letter {
            '(' => depth += 1,
            ')' if depth == 1 => return Some(function + at + 1),
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }

    None
}

fn indent_of(source: &str, at: usize) -> &str {
    let start = source[..at].rfind('\n').map_or(0, |newline| newline + 1);
    let line = &source[start..];

    &line[..line.len() - line.trim_start_matches(['\t', ' ']).len()]
}

fn guarded(source: &str, handler: &Handler) -> Option<Guarded> {
    let function = definition(source, handler)?;
    let body = body_start(source, function)?;
    let indent = format!("{}{INDENT}", indent_of(source, function));
    let lines = LESS_MOTION.map(|line| format!("\n{indent}{line}")).concat();
    let rest = &source[body..];

    let gap = if rest.starts_with('\n') {
        String::new()
    } else {
        format!("\n{indent}")
    };

    Some(Guarded {
        line: handler.line,
        source: format!(
            "{}{lines}{gap}{}",
            &source[..body],
            rest.trim_start_matches(' ')
        ),
    })
}

/// The source once for every timer in it, with that timer resting while the phone asks for less motion.
pub fn resting_timers(source: &str) -> Vec<Guarded> {
    callbacks::handlers(source)
        .iter()
        .filter(|handler| TIMERS.contains(&handler.call.as_str()))
        .filter_map(|handler| guarded(source, handler))
        .collect()
}
