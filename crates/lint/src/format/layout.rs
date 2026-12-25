use std::collections::HashSet;

use crate::keywords::is_word_byte;
use crate::mask::{code_mask, masked};
use crate::syntax::concrete::{self, TokenKind, errors, parse};

const OPENERS: [&str; 7] = ["fn", "function", "do", "then", "repeat", "class", "begin"];
const CLOSERS: [&str; 2] = ["end", "until"];
const LEADING_OPERATORS: [&str; 6] = ["..", "==", "~=", "!=", "<<", ">>"];
const LEADING_SYMBOLS: &str = "+-*/%^<>|&";
const TRAILING_SYMBOLS: &str = "+-*/%^<>";
const TRAILING_WORDS: [&str; 3] = ["and", "or", "not"];
const CASES: [&str; 2] = ["case_clause", "default_clause"];
const LONGEST_PATTERN: usize = 50;
const STATEMENT_HEADS: [&str; 3] = ["if", "elseif", "while"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Open,
    Close,
    Else,
    ElseIf,
    Other,
}

struct Level {
    count: usize,
    width: usize,
}

struct Token<'a> {
    text: &'a str,
    before: &'a str,
    after: &'a str,
}

fn tokens(line: &str) -> Vec<Token<'_>> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;

            while index < bytes.len() && is_word_byte(bytes[index]) {
                index += 1;
            }

            found.push(Token {
                text: &line[start..index],
                before: &line[..start],
                after: &line[index..],
            });
        } else if b"()[]{}".contains(&byte) {
            found.push(Token {
                text: &line[index..=index],
                before: &line[..index],
                after: &line[index + 1..],
            });
            index += 1;
        } else if byte.is_ascii_digit() {
            while index < bytes.len() && is_word_byte(bytes[index]) {
                index += 1;
            }
        } else {
            index += 1;
        }
    }

    found
}

fn is_member(token: &Token) -> bool {
    if !token
        .text
        .starts_with(|character: char| character.is_ascii_alphabetic() || character == '_')
    {
        return false;
    }

    let after = token.after.trim_start();
    let key = after.starts_with('=') && !after.starts_with("==");
    let before = token.before.trim_end();
    let field = (before.ends_with('.') || before.ends_with(':')) && !before.ends_with("..");

    key || field
}

/// Whether a `case` opens a block with `then`. In `switch`, and in a `match` that gives a value,
/// `:` or `->` follows its patterns instead. `None` when the source stops before that.
fn takes_then(after: &str) -> Option<bool> {
    let mut depth = 0usize;
    let mut choices = 0usize;
    let mut index = 0;

    while let Some(rest) = after.get(index..).filter(|rest| !rest.is_empty()) {
        let word = rest
            .bytes()
            .take_while(|byte| is_word_byte(*byte) || !byte.is_ascii())
            .count();

        match &rest[..word] {
            "then" if depth == 0 => return Some(true),
            "do" | "end" | "case" | "default" | "else" | "local" | "return" if depth == 0 => {
                return Some(false);
            }
            _ => {}
        }

        if word > 0 {
            index += word;
            continue;
        }

        let next = rest[1..].chars().next().unwrap_or('\n');

        match rest.as_bytes()[0] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'-' if depth == 0 && next == '>' => return Some(false),
            b'?' if depth == 0 && !".:[?".contains(next) => choices += 1,
            b':' if depth == 0 && next.is_whitespace() => match choices.checked_sub(1) {
                Some(left) => choices = left,
                None => return Some(false),
            },
            _ => {}
        }

        index += 1;
    }

    None
}

fn with_next_lines(line: &str, following: &str) -> String {
    std::iter::once(line)
        .chain(following.lines().take(LONGEST_PATTERN))
        .collect::<Vec<&str>>()
        .join("\n")
}

fn is_match_arm(token: &Token, following: &str) -> bool {
    token.text == "case"
        && takes_then(token.after)
            .or_else(|| takes_then(&with_next_lines(token.after, following)))
            .unwrap_or_else(|| {
                token.before.trim().is_empty() && token.after.trim_end().ends_with(['{', ','])
            })
}

fn is_defer(token: &Token) -> bool {
    let before = token.before.trim_end();
    let starts_statement = before.is_empty()
        || before.ends_with(';')
        || ["then", "do", "else", "repeat"]
            .iter()
            .any(|word| ends_with_word(before, word));
    let after = token.after.trim();
    let opens = after.is_empty()
        || token.after.starts_with([' ', '\t'])
            && after
                .starts_with(|character: char| character.is_ascii_alphabetic() || character == '_');

    token.text == "defer" && starts_statement && opens
}

fn bracket(text: &str) -> i8 {
    match text {
        "(" | "[" | "{" => 1,
        ")" | "]" | "}" => -1,
        _ => 0,
    }
}

/// Where the `else` of a local such as `local user = find(id) else return end` stands.
fn guards(code: &str) -> Vec<usize> {
    let may_have_one = code.lines().any(|line| {
        tokens(line)
            .iter()
            .skip(1)
            .any(|token| token.text == "else")
    });

    if !may_have_one {
        return Vec::new();
    }

    let tree = parse(code);
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];

    while let Some(node) = waiting.pop() {
        if node.kind() == "guard" {
            found.push(node.start_byte());
        }

        waiting.extend(node.children());
    }

    found
}

struct Line<'a> {
    code: &'a str,
    /// The columns of each `else` that belongs to a local.
    guards: Vec<usize>,
}

impl<'a> Line<'a> {
    fn new(code: &'a str, start: usize, guards: &[usize]) -> Self {
        let place = start..start + code.len();

        Self {
            code,
            guards: guards
                .iter()
                .filter(|guard| place.contains(guard))
                .map(|guard| guard - start)
                .collect(),
        }
    }
}

fn kinds(line: &Line, following: &str) -> Vec<Kind> {
    tokens(line.code)
        .iter()
        .filter(|token| !is_member(token))
        .map(|token| {
            let direction = bracket(token.text);

            if CLOSERS.contains(&token.text) || direction < 0 {
                Kind::Close
            } else if line.guards.contains(&token.before.len()) {
                Kind::Open
            } else if token.text == "else" {
                Kind::Else
            } else if token.text == "elseif" || is_match_arm(token, following) {
                Kind::ElseIf
            } else if OPENERS.contains(&token.text) || direction > 0 || is_defer(token) {
                Kind::Open
            } else {
                Kind::Other
            }
        })
        .collect()
}

fn close_one(stack: &mut Vec<Level>) {
    let Some(top) = stack.last_mut() else {
        return;
    };

    top.count = top.count.saturating_sub(1);

    if top.count == 0 {
        stack.pop();
    }
}

fn width(stack: &[Level]) -> usize {
    stack.iter().map(|level| level.width).sum()
}

fn step(stack: &mut Vec<Level>, line: &Line, following: &str, continued: bool) -> usize {
    let kinds = kinds(line, following);
    let mut index = 0;
    let mut middle = false;
    let before = stack.len();
    let widths: Vec<usize> = stack.iter().map(|level| level.width).collect();
    let mut touched = 0;

    while index < kinds.len() && matches!(kinds[index], Kind::Close | Kind::Else | Kind::ElseIf) {
        if kinds[index] == Kind::Else {
            middle = true;
        } else {
            let depth = stack.len();
            let had_top = depth > 0;
            close_one(stack);

            if stack.len() == depth && had_top && touched == before - depth {
                touched += 1;
            }

            if stack.len() < depth {
                touched = touched.max(before - stack.len());
            }
        }

        if kinds[index] == Kind::ElseIf {
            middle = false;
        }

        index += 1;
    }

    let kept = before - touched.min(before);

    let opener = if touched > 0 {
        widths[kept] as isize - 1
    } else {
        0
    };

    let base = widths[..kept].iter().sum::<usize>() as isize + opener - isize::from(middle);
    let indent = base.max(0) as usize;
    let mut opened = 0;

    for kind in &kinds[index..] {
        match kind {
            Kind::Open => opened += 1,
            Kind::Close | Kind::ElseIf if opened > 0 => opened -= 1,
            Kind::Close | Kind::ElseIf => close_one(stack),
            _ => {}
        }
    }

    let reopened = touched > 0 && stack.len() + touched == before + 1;

    if opened > 0 && reopened {
        if let Some(top) = stack.last_mut() {
            top.count += opened;
        }
    } else if opened > 0 {
        stack.push(Level {
            count: opened,
            width: if continued { 2 } else { 1 },
        });
    }

    indent
}

fn ends_with_word(text: &str, word: &str) -> bool {
    text.strip_suffix(word).is_some_and(|rest| {
        !rest
            .as_bytes()
            .last()
            .is_some_and(|byte| is_word_byte(*byte))
    })
}

fn continues_after(previous: &str) -> bool {
    if STATEMENT_HEADS.contains(&previous) {
        return true;
    }

    let bytes = previous.as_bytes();
    let assignment = bytes.len() >= 2
        && bytes[bytes.len() - 1] == b'='
        && !b"=~<>!".contains(&bytes[bytes.len() - 2]);

    assignment
        || TRAILING_WORDS
            .iter()
            .any(|word| ends_with_word(previous, word))
        || previous.ends_with("..")
        || previous.ends_with(|character: char| TRAILING_SYMBOLS.contains(character))
        || ["==", "~=", "!="]
            .iter()
            .any(|operator| previous.ends_with(operator))
}

fn starts_with_word(text: &str, word: &str) -> bool {
    text.strip_prefix(word).is_some_and(|rest| {
        !rest
            .as_bytes()
            .first()
            .is_some_and(|byte| is_word_byte(*byte))
    })
}

fn continues_before(code: &str) -> bool {
    let member = (code.starts_with('.') || code.starts_with(':'))
        && code[1..]
            .starts_with(|character: char| character.is_ascii_alphabetic() || character == '_');

    starts_with_word(code, "and")
        || starts_with_word(code, "or")
        || LEADING_OPERATORS
            .iter()
            .any(|operator| code.starts_with(operator))
        || code.starts_with(|character: char| LEADING_SYMBOLS.contains(character))
        || member
}

fn leading_tabs(line: &str) -> usize {
    line.bytes().take_while(|byte| *byte == b'\t').count()
}

fn kept_continuation(line: &str, computed: usize) -> usize {
    let original = leading_tabs(line);

    if original > 0 && original.abs_diff(computed) <= 1 {
        original
    } else {
        computed
    }
}

/// The lines that a string or a comment goes on into, and the ones it goes on from.
#[derive(Default)]
struct Spanning {
    into: HashSet<usize>,
    from: HashSet<usize>,
}

impl Spanning {
    fn of(source: &str) -> Self {
        let mut found = Self::default();
        let mut line = 0;
        let mut place = 0;

        for token in concrete::tokens(source) {
            line += newlines(&source[place..token.start]);
            let last = line + newlines(&source[token.start..token.end]);
            let holds_text = !matches!(token.kind, TokenKind::Symbol | TokenKind::Unknown);

            if holds_text {
                found.from.extend(line..last);
                found.into.extend(line + 1..=last);
            }

            line = last;
            place = token.end;
        }

        found
    }
}

fn newlines(text: &str) -> usize {
    text.bytes().filter(|byte| *byte == b'\n').count()
}

fn collapse_blank_lines(lines: &[String], spanning: &Spanning) -> String {
    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());

    for (index, line) in lines.iter().enumerate() {
        let repeats = line.is_empty()
            && !spanning.into.contains(&index)
            && kept.last().is_none_or(|last| last.is_empty());

        if !repeats {
            kept.push(line);
        }
    }

    kept.join("\n")
}

/// What the cases of each `switch` hold, up to the next one. It stands deeper than they do.
fn case_bodies(code: &str) -> Vec<std::ops::Range<usize>> {
    if !code.contains("switch") {
        return Vec::new();
    }

    let tree = parse(code);
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];

    while let Some(node) = waiting.pop() {
        waiting.extend(node.children());

        if node.kind() != "switch_statement" {
            continue;
        }

        let parts: Vec<_> = node.children().collect();

        for (index, part) in parts.iter().enumerate() {
            let colon = part.children().find(|child| child.kind() == ":");

            if let Some(colon) = colon.filter(|_| CASES.contains(&part.kind())) {
                let end = parts[index + 1..]
                    .iter()
                    .find(|next| !next.is_missing())
                    .map_or(code.len() + 1, |next| next.start_byte());

                found.push(colon.end_byte()..end);
            }
        }
    }

    found
}

/// How many cases a line that starts at a place belongs to.
fn cases_around(code: &str, bodies: &[std::ops::Range<usize>], start: usize) -> usize {
    let blanks = code.get(start..).map_or(0, |line| {
        line.bytes()
            .take_while(|byte| b" \t".contains(byte))
            .count()
    });

    bodies
        .iter()
        .filter(|body| body.start < start && body.contains(&(start + blanks)))
        .count()
}

/// Indents each line. A line that goes on from the one before it may keep a level more or less.
pub(super) fn layout(renamed: &str, keeps_continued: bool) -> String {
    let masks = masked(renamed);
    let code_lines: Vec<&str> = masks.code.split('\n').collect();
    let value_lines: Vec<&str> = masks.values.split('\n').collect();
    let ends: Vec<usize> = code_lines
        .iter()
        .scan(0, |end, line| {
            *end += line.len() + 1;
            Some(*end)
        })
        .collect();
    let spanning = Spanning::of(renamed);
    let guards = guards(&masks.code);
    let bodies = case_bodies(&masks.code);
    let mut stack = Vec::new();
    let mut previous = String::new();
    let lines: Vec<String> = renamed
        .split('\n')
        .enumerate()
        .map(|(index, line)| {
            let code = value_lines[index].trim();
            let copies_a_record = previous.ends_with('{') && code.starts_with("..");
            let continued = !code.is_empty()
                && !copies_a_record
                && (continues_after(&previous) || continues_before(code));
            let following = &masks.code[ends[index].min(masks.code.len())..];
            let start = index.checked_sub(1).map_or(0, |before| ends[before]);
            let code_line = Line::new(code_lines[index], start, &guards);
            let computed = step(&mut stack, &code_line, following, continued)
                + usize::from(continued)
                + cases_around(renamed, &bodies, start);

            let indent = if continued && keeps_continued {
                kept_continuation(line, computed)
            } else {
                computed
            };

            if !code.is_empty() {
                previous = code.to_owned();
            }

            let line = if spanning.from.contains(&index) {
                line
            } else {
                line.trim_end()
            };

            if spanning.into.contains(&index) {
                return line.to_owned();
            }

            let text = line.trim_start();

            if text.is_empty() {
                String::new()
            } else {
                format!("{}{text}", "\t".repeat(indent))
            }
        })
        .collect();
    let collapsed = collapse_blank_lines(&lines, &spanning);

    format!("{}\n", collapsed.trim_end())
}

/// The cases around a line of code that lacks at most as many `end`s as it has open blocks.
fn unfinished_cases(code: &str, start: usize, open: usize) -> usize {
    if !code.contains("switch") {
        return 0;
    }

    (0..=open)
        .map(|count| format!("{code}{}", "\nend".repeat(count)))
        .find(|finished| errors(finished).is_empty())
        .map_or(0, |finished| {
            cases_around(&finished, &case_bodies(&finished), start)
        })
}

fn levels_after(text_before: &str) -> Vec<Level> {
    let code = code_mask(text_before);
    let guards = guards(&code);
    let mut stack = Vec::new();
    let mut start = 0;

    for line in code.split('\n') {
        step(&mut stack, &Line::new(line, start, &guards), "", false);
        start += line.len() + 1;
    }

    stack
}

pub fn indent_after(text_before: &str) -> String {
    let code = code_mask(text_before);
    let levels = levels_after(text_before);
    let cases = unfinished_cases(&code, code.len(), levels.len());

    "\t".repeat(width(&levels) + cases)
}

pub fn indent_of(text_before: &str, line: &str) -> String {
    let mut stack = levels_after(text_before);

    let code = code_mask(line);
    let whole = code_mask(&format!("{text_before}\n{line}"));
    let cases = unfinished_cases(&whole, text_before.len() + 1, stack.len());

    "\t".repeat(cases + step(&mut stack, &Line::new(&code, 0, &guards(&code)), "", false))
}
