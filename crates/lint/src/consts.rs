use crate::keywords::is_word_byte;
use crate::mask::code_mask;

const LOCAL: &str = "local";
const ATTRIBUTE: &str = " <const>";
const KEYWORD_LITERALS: [&str; 2] = ["true", "false"];

#[derive(Debug, PartialEq, Eq)]
pub struct Constant {
    pub name: String,
    pub line: usize,
    pub name_end: usize,
}

struct Declaration {
    name_start: usize,
    name_end: usize,
    value_start: usize,
    line_end: usize,
}

fn skip_blanks(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && (bytes[index] == b' ' || bytes[index] == b'\t') {
        index += 1;
    }

    index
}

fn word_end(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && is_word_byte(bytes[index]) {
        index += 1;
    }

    index
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| from + offset)
}

fn declaration_at(mask: &[u8], source: &[u8], line_start: usize) -> Option<Declaration> {
    let start = skip_blanks(mask, line_start);

    if !mask[start..].starts_with(LOCAL.as_bytes()) {
        return None;
    }

    let name_start = skip_blanks(mask, start + LOCAL.len());

    let first = *mask.get(name_start)?;

    if name_start == start + LOCAL.len() || !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }

    let name_end = word_end(mask, name_start);
    let equals = skip_blanks(mask, name_end);

    if mask.get(equals) != Some(&b'=') || mask.get(equals + 1) == Some(&b'=') {
        return None;
    }

    Some(Declaration {
        name_start,
        name_end,
        value_start: skip_blanks(source, equals + 1),
        line_end: line_end(mask, equals),
    })
}

fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);

    if let Some(rest) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        return !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'_');
    }

    digits
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_digit())
        && digits.replace('_', "").parse::<f64>().is_ok()
}

fn is_literal(source: &str, mask: &str, declaration: &Declaration) -> bool {
    let value = mask[declaration.value_start..declaration.line_end].trim_end();

    if value.is_empty() {
        return matches!(
            source.as_bytes().get(declaration.value_start),
            Some(b'"' | b'\'')
        );
    }

    KEYWORD_LITERALS.contains(&value) || is_number(value)
}

fn first_assignment(line: &[u8]) -> Option<usize> {
    (0..line.len()).find(|&index| {
        line[index] == b'='
            && line.get(index + 1) != Some(&b'=')
            && !matches!(
                index.checked_sub(1).map(|before| line[before]),
                Some(b'=' | b'<' | b'>' | b'~')
            )
    })
}

fn assigned_directly(line: &[u8], name_end: usize) -> bool {
    let equals = skip_blanks(line, name_end);

    line.get(equals) == Some(&b'=') && line.get(equals + 1) != Some(&b'=')
}

fn is_member(mask: &[u8], start: usize) -> bool {
    let before = mask[..start]
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace());

    match before {
        Some(index) if mask[index] == b':' => true,
        Some(index) if mask[index] == b'.' => index == 0 || mask[index - 1] != b'.',
        _ => false,
    }
}

fn reassigned(mask: &[u8], name: &[u8], from: usize) -> bool {
    let mut index = from;

    while index < mask.len() {
        if !is_word_byte(mask[index]) {
            index += 1;
            continue;
        }

        let start = index;
        index = word_end(mask, index);

        if &mask[start..index] != name || is_member(mask, start) {
            continue;
        }

        let line_start = mask[..start]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1);
        let line = &mask[line_start..line_end(mask, start)];

        let offset = start - line_start;

        if first_assignment(line).is_some_and(|equals| offset < equals)
            || assigned_directly(line, offset + name.len())
        {
            return true;
        }
    }

    false
}

pub fn constants(source: &str) -> Vec<Constant> {
    let mask = code_mask(source);
    let bytes = mask.as_bytes();
    let mut found = Vec::new();
    let mut line_start = 0;
    let mut line = 1;

    while line_start <= bytes.len() {
        if let Some(declaration) = declaration_at(bytes, source.as_bytes(), line_start)
            && is_literal(source, &mask, &declaration)
        {
            let name = &bytes[declaration.name_start..declaration.name_end];

            if !reassigned(bytes, name, declaration.line_end) {
                found.push(Constant {
                    name: String::from_utf8_lossy(name).into_owned(),
                    line,
                    name_end: declaration.name_end,
                });
            }
        }

        let next = line_end(bytes, line_start);

        if next >= bytes.len() {
            break;
        }

        line_start = next + 1;
        line += 1;
    }

    found
}

pub fn fix(source: &str) -> String {
    let mut fixed = String::with_capacity(source.len());
    let mut copied = 0;

    for constant in constants(source) {
        fixed.push_str(&source[copied..constant.name_end]);
        fixed.push_str(ATTRIBUTE);
        copied = constant.name_end;
    }

    fixed.push_str(&source[copied..]);

    fixed
}
