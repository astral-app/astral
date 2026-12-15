use crate::keywords::is_word_byte;
use crate::mask::code_mask;

pub const SAFE_NAVIGATION: &str = "write `a?.b` for `a and a.b`; astral format rewrites it";
pub const NIL_FALLBACK: &str = "write `x ?? y` for `x ~= nil and x or y`";

const BEFORE_WORDS: [&str; 8] = [
    "return", "if", "elseif", "while", "until", "or", "and", "then",
];
const BEFORE_SYMBOLS: [u8; 5] = [b'(', b',', b'{', b'[', b'='];
const AFTER_WORDS: [&str; 6] = ["then", "or", "and", "do", "end", "else"];
const AFTER_SYMBOLS: [u8; 4] = [b')', b',', b'}', b']'];
const NOT_A_NAME: [&str; 4] = ["nil", "true", "false", "not"];
const CLOSERS: [u8; 7] = [b'.', b'[', b'(', b':', b'"', b'\'', b'{'];

#[derive(Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub text: String,
}

fn is_path_byte(byte: u8) -> bool {
    is_word_byte(byte) || byte == b'.'
}

fn word_before(bytes: &[u8], end: usize) -> &[u8] {
    let start = bytes[..end]
        .iter()
        .rposition(|byte| !is_word_byte(*byte))
        .map_or(0, |index| index + 1);
    &bytes[start..end]
}

fn word_after(bytes: &[u8], start: usize) -> &[u8] {
    let end = bytes[start..]
        .iter()
        .position(|byte| !is_word_byte(*byte))
        .map_or(bytes.len(), |offset| start + offset);
    &bytes[start..end]
}

fn skip_spaces_back(bytes: &[u8], end: usize) -> usize {
    bytes[..end]
        .iter()
        .rposition(|byte| *byte != b' ' && *byte != b'\t')
        .map_or(0, |index| index + 1)
}

fn skip_spaces(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .iter()
        .position(|byte| *byte != b' ' && *byte != b'\t')
        .map_or(bytes.len(), |offset| start + offset)
}

fn opens_operand(bytes: &[u8], start: usize) -> bool {
    let end = skip_spaces_back(bytes, start);

    if end == 0 || bytes[end - 1] == b'\n' {
        return true;
    }

    let symbol = bytes[end - 1];

    if BEFORE_SYMBOLS.contains(&symbol) {
        let compares = symbol == b'='
            && end >= 2
            && matches!(bytes[end - 2], b'=' | b'~' | b'<' | b'>' | b'!');
        return !compares;
    }

    let word = word_before(bytes, end);
    BEFORE_WORDS.iter().any(|wanted| wanted.as_bytes() == word)
}

fn closes_operand(bytes: &[u8], end: usize) -> bool {
    let next = skip_spaces(bytes, end);

    if next == bytes.len() || bytes[next] == b'\n' || bytes[next] == b'\r' {
        return true;
    }

    if AFTER_SYMBOLS.contains(&bytes[next]) {
        return true;
    }

    let word = word_after(bytes, next);
    AFTER_WORDS.iter().any(|wanted| wanted.as_bytes() == word)
}

fn path_ending_at(bytes: &[u8], end: usize) -> Option<usize> {
    let start = bytes[..end]
        .iter()
        .rposition(|byte| !is_path_byte(*byte))
        .map_or(0, |index| index + 1);
    let path = &bytes[start..end];
    let first = *path.first()?;

    if first.is_ascii_digit()
        || first == b'.'
        || *path.last()? == b'.'
        || path.windows(2).any(|pair| pair == b"..")
    {
        return None;
    }

    let head = word_after(bytes, start);

    if NOT_A_NAME.iter().any(|word| word.as_bytes() == head) {
        return None;
    }

    Some(start)
}

fn line_of(bytes: &[u8], at: usize) -> usize {
    bytes[..at].iter().filter(|byte| **byte == b'\n').count() + 1
}

pub fn rewrites(source: &str) -> Vec<Rewrite> {
    let mask = code_mask(source);
    let bytes = mask.as_bytes();
    let mut found: Vec<Rewrite> = Vec::new();

    for (at, _) in mask.match_indices(" and ") {
        let left_end = skip_spaces_back(bytes, at);
        let Some(left_start) = path_ending_at(bytes, left_end) else {
            continue;
        };

        if found
            .last()
            .is_some_and(|previous| previous.end > left_start)
        {
            continue;
        }

        let left = &mask[left_start..left_end];
        let right_start = skip_spaces(bytes, at + " and ".len());

        if !mask[right_start..].starts_with(left)
            || bytes.get(right_start + left.len()) != Some(&b'.')
        {
            continue;
        }

        let field_start = right_start + left.len() + 1;
        let field = word_after(bytes, field_start);

        if field.is_empty() || field[0].is_ascii_digit() {
            continue;
        }

        let field_end = field_start + field.len();

        if bytes
            .get(field_end)
            .is_some_and(|byte| CLOSERS.contains(byte))
            || !opens_operand(bytes, left_start)
            || !closes_operand(bytes, field_end)
        {
            continue;
        }

        found.push(Rewrite {
            start: left_start,
            end: field_end,
            line: line_of(bytes, left_start),
            text: format!("{left}?.{}", &mask[field_start..field_end]),
        });
    }

    found
}

pub fn fix(source: &str) -> String {
    let mut fixed = source.to_owned();

    for rewrite in rewrites(source).iter().rev() {
        fixed.replace_range(rewrite.start..rewrite.end, &rewrite.text);
    }

    fixed
}

pub fn nil_fallbacks(source: &str) -> Vec<usize> {
    let mask = code_mask(source);
    let bytes = mask.as_bytes();
    let mut lines = Vec::new();

    for operator in [" ~= nil and ", " != nil and "] {
        for (at, _) in mask.match_indices(operator) {
            let Some(start) = path_ending_at(bytes, at) else {
                continue;
            };
            let name = &mask[start..at];
            let rest = &mask[at + operator.len()..];

            if rest
                .strip_prefix(name)
                .is_some_and(|after| after.starts_with(" or "))
            {
                lines.push(line_of(bytes, start));
            }
        }
    }

    lines.sort_unstable();
    lines
}
