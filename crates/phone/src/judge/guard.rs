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

/// Where a line starts, counted from 1.
fn line_start(source: &str, line: usize) -> Option<usize> {
    let before: usize = source
        .split_inclusive('\n')
        .take(line.checked_sub(1)?)
        .map(str::len)
        .sum();

    (before < source.len()).then_some(before)
}

/// The innermost function around a line, found by its smaller indent.
fn function_around(source: &str, line: usize) -> Option<usize> {
    let start = line_start(source, line)?;
    let inner = indent_of(source, start).len();
    let mut at = start;
    let mut lines: Vec<(usize, &str)> = Vec::new();

    for text in source[..start].split_inclusive('\n').rev() {
        at -= text.len();
        lines.push((at, text));
    }

    lines
        .into_iter()
        .filter(|(at, text)| !text.trim().is_empty() && indent_of(source, *at).len() < inner)
        .find_map(|(at, text)| {
            WORDS
                .into_iter()
                .filter_map(|word| text.rfind(word))
                .map(|within| at + within)
                .find(|function| word_at(source, *function).is_some())
        })
        .filter(|function| body_start(source, *function).is_some_and(|body| body < start))
}

/// Where new names of the file can be declared: before the first line that is no comment.
fn top_of(source: &str) -> usize {
    source
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty() || line.starts_with("--"))
        .map(str::len)
        .sum()
}

fn with_top(source: &str, top: &str) -> String {
    let at = top_of(source);

    format!("{}{top}\n{}", &source[..at], &source[at..])
}

const FIRST_TAP: [&str; 4] = [
    "if waiting then return end",
    "waiting = true",
    "astral.ui.toast(\"One moment…\")",
    "astral.time.after(3000, fn() waiting = false end)",
];

/// The source with the function around `line` saying that it works, and ignoring another tap meanwhile.
pub fn tapped_once(source: &str, line: usize) -> Option<Guarded> {
    let function = function_around(source, line)?;
    let body = body_start(source, function)?;
    let indent = indent_of(source, line_start(source, line)?);
    let lines = FIRST_TAP.map(|guard| format!("\n{indent}{guard}")).concat();
    let changed = format!("{}{lines}{}", &source[..body], &source[body..]);

    Some(Guarded {
        line,
        source: with_top(&changed, "local waiting = false\n"),
    })
}

fn first_parameter(source: &str, function: usize) -> Option<&str> {
    let body = body_start(source, function)?;
    let (_, parameters) = source[function..body].split_once('(')?;

    parameters
        .trim_end_matches(')')
        .split([',', ':'])
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// The source with `line` running at most once per person every so many minutes.
pub fn spaced_out(source: &str, line: usize, minutes: u32) -> Option<Guarded> {
    let start = line_start(source, line)?;
    let function = function_around(source, line)?;
    let event = first_parameter(source, function)?;
    let indent = indent_of(source, start);
    let changed = format!(
        "{}{indent}if not is_time_for({event}.author_id) then return end\n{}",
        &source[..start],
        &source[start..]
    );
    let top = format!(
        "local QUIET_MS = {minutes} * 60 * 1000\nlocal last_told = {{}}\n\nlocal fn is_time_for(person)\n\tlocal now = astral.time.now_ms()\n\tif not person or now - (last_told[person] or -QUIET_MS) >= QUIET_MS then\n\t\tlast_told[person or \"\"] = now\n\t\treturn true\n\tend\n\treturn false\nend\n"
    );

    Some(Guarded {
        line,
        source: with_top(&changed, &top),
    })
}
