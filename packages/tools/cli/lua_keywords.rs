use crate::repo;

pub const KEYWORD: &str = "fn";
const LONG_KEYWORD: &str = "function";
const RENAMED_IDENTIFIER: &str = "func";

#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

fn long_bracket_level(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let mut level = 0;
    while bytes.get(at + 1 + level) == Some(&b'=') {
        level += 1;
    }
    (bytes.get(at + 1 + level) == Some(&b'[')).then_some(level)
}

fn long_bracket_end(bytes: &[u8], from: usize, level: usize) -> usize {
    let closing = format!("]{}]", "=".repeat(level));
    let rest = &bytes[from.min(bytes.len())..];
    rest.windows(closing.len())
        .position(|window| window == closing.as_bytes())
        .map_or(bytes.len(), |offset| from + offset + closing.len())
}

fn quoted_end(bytes: &[u8], from: usize, quote: u8) -> usize {
    let mut index = from;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'\n' => return index,
            byte if byte == quote => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

fn blank(mask: &mut [u8], start: usize, end: usize) {
    let end = end.min(mask.len());
    for byte in &mut mask[start..end] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

fn interpolated_end(bytes: &[u8], mask: &mut [u8], from: usize) -> usize {
    let mut index = from;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                blank(mask, index, index + 2);
                index += 2;
            }
            b'"' | b'\n' => {
                blank(mask, index, index + 1);
                return index + 1;
            }
            b'{' => {
                blank(mask, index, index + 1);
                index = code_until_brace(bytes, mask, index + 1);
            }
            _ => {
                blank(mask, index, index + 1);
                index += 1;
            }
        }
    }
    bytes.len()
}

fn code_until_brace(bytes: &[u8], mask: &mut [u8], from: usize) -> usize {
    let mut depth = 0usize;
    let mut index = from;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => depth += 1,
            b'}' if depth == 0 => {
                blank(mask, index, index + 1);
                return index + 1;
            }
            b'}' => depth -= 1,
            _ => {}
        }
        index = skip_text(bytes, mask, index);
    }
    bytes.len()
}

fn skip_text(bytes: &[u8], mask: &mut [u8], index: usize) -> usize {
    let rest = &bytes[index..];
    if rest.starts_with(b"--") {
        let end = match long_bracket_level(bytes, index + 2) {
            Some(level) => long_bracket_end(bytes, index + 2, level),
            None => rest
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |offset| index + offset),
        };
        blank(mask, index, end);
        return end;
    }
    if let Some(level) = long_bracket_level(bytes, index) {
        let end = long_bracket_end(bytes, index, level);
        blank(mask, index, end);
        return end;
    }
    if rest.starts_with(b"$\"") {
        blank(mask, index, index + 2);
        return interpolated_end(bytes, mask, index + 2);
    }
    if matches!(bytes[index], b'"' | b'\'') {
        let end = quoted_end(bytes, index + 1, bytes[index]);
        blank(mask, index, end);
        return end;
    }
    index + 1
}

pub fn code_mask(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut mask = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        index = skip_text(bytes, &mut mask, index);
    }
    String::from_utf8_lossy(&mask).into_owned()
}

fn is_word_byte(byte: u8) -> bool {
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

pub fn check(files: &[String]) -> Result<(), String> {
    let mut problems = Vec::new();
    for file in files {
        let source = repo::read(&repo::path(&[file]))?;
        for word in long_keywords(&source) {
            problems.push(format!(
                "{file}:{}: write `fn`, not `function`; `astral format` rewrites it (AGENTS.md)",
                word.line
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("lua keywords:\n{}", problems.join("\n")))
    }
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    for file in files {
        let path = repo::path(&[file]);
        let source = repo::read(&path)?;
        let fixed = fix(&source);
        if fixed != source {
            std::fs::write(&path, fixed).map_err(|error| format!("{file}: {error}"))?;
        }
    }
    Ok(())
}
