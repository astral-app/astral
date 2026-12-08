use crate::mask::code_mask;

pub const KEYWORD: &str = "fn";
const LONG_KEYWORD: &str = "function";
const RENAMED_IDENTIFIER: &str = "func";

#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

pub fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn previous_code_index(mask: &[u8], before: usize) -> Option<usize> {
    mask[..before]
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
}

fn next_code_bytes(mask: &[u8], after: usize) -> (Option<u8>, Option<u8>) {
    let mut rest = mask[after..]
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace());
    (rest.next().copied(), rest.next().copied())
}

fn is_member(mask: &[u8], start: usize) -> bool {
    match previous_code_index(mask, start) {
        Some(index) if mask[index] == b':' => true,
        Some(index) if mask[index] == b'.' => index == 0 || mask[index - 1] != b'.',
        _ => false,
    }
}

fn words(mask: &str, wanted: &str) -> Vec<Word> {
    let bytes = mask.as_bytes();
    let mut found = Vec::new();
    let mut line = 1;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\n' {
            line += 1;
            index += 1;
            continue;
        }
        if !is_word_byte(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_word_byte(bytes[index]) {
            index += 1;
        }
        let starts_word = start == 0 || !is_word_byte(bytes[start - 1]);
        if starts_word && &mask[start..index] == wanted && !is_member(bytes, start) {
            found.push(Word {
                start,
                end: index,
                line,
            });
        }
    }
    found
}

pub fn long_keywords(source: &str) -> Vec<Word> {
    words(&code_mask(source), LONG_KEYWORD)
}

fn innermost_bracket(mask: &[u8], before: usize) -> Option<u8> {
    let mut stack = Vec::new();
    for byte in &mask[..before] {
        match byte {
            b'(' | b'[' | b'{' => stack.push(*byte),
            b')' | b']' | b'}' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.last().copied()
}

fn is_table_key(mask: &[u8], word: &Word) -> bool {
    let (next, after) = next_code_bytes(mask, word.end);
    next == Some(b'=') && after != Some(b'=') && innermost_bracket(mask, word.start) == Some(b'{')
}

pub fn fix(source: &str) -> String {
    let mask = code_mask(source);
    if words(&mask, LONG_KEYWORD).is_empty() {
        return source.to_owned();
    }
    let bytes = mask.as_bytes();
    let mut replacements: Vec<(usize, usize, &str)> = words(&mask, KEYWORD)
        .into_iter()
        .filter(|word| !is_table_key(bytes, word))
        .map(|word| (word.start, word.end, RENAMED_IDENTIFIER))
        .collect();
    replacements.extend(
        words(&mask, LONG_KEYWORD)
            .into_iter()
            .map(|word| (word.start, word.end, KEYWORD)),
    );
    replacements.sort_by_key(|(start, _, _)| *start);
    let mut fixed = String::with_capacity(source.len());
    let mut copied = 0;
    for (start, end, text) in replacements {
        fixed.push_str(&source[copied..start]);
        fixed.push_str(text);
        copied = end;
    }
    fixed.push_str(&source[copied..]);
    fixed
}
