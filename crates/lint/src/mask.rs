use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Comment,
    Text,
}

struct Masker<'a> {
    bytes: &'a [u8],
    code: Vec<u8>,
    values: Vec<u8>,
    spans: Vec<(usize, usize)>,
}

pub(crate) fn long_bracket_level(bytes: &[u8], at: usize) -> Option<usize> {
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

impl Masker<'_> {
    fn blank(&mut self, start: usize, end: usize, fill: Fill) {
        let end = end.min(self.code.len());

        for index in start..end {
            if self.bytes[index] == b'\n' {
                continue;
            }

            self.code[index] = b' ';
            self.values[index] = if fill == Fill::Text { b'x' } else { b' ' };
        }
    }

    fn span(&mut self, start: usize, end: usize, fill: Fill) -> usize {
        self.blank(start, end, fill);
        self.spans.push((start, end.min(self.bytes.len())));

        end
    }

    fn interpolated_end(&mut self, start: usize, from: usize) -> usize {
        let mut index = from;

        while index < self.bytes.len() {
            match self.bytes[index] {
                b'\\' => {
                    self.blank(index, index + 2, Fill::Text);
                    index += 2;
                }
                b'"' | b'\n' => {
                    self.blank(index, index + 1, Fill::Text);
                    self.spans.push((start, index + 1));
                    return index + 1;
                }
                b'{' => {
                    self.blank(index, index + 1, Fill::Text);
                    index = self.code_until_brace(index + 1);
                }
                _ => {
                    self.blank(index, index + 1, Fill::Text);
                    index += 1;
                }
            }
        }

        self.spans.push((start, self.bytes.len()));

        self.bytes.len()
    }

    fn code_until_brace(&mut self, from: usize) -> usize {
        let mut depth = 0usize;
        let mut index = from;

        while index < self.bytes.len() {
            match self.bytes[index] {
                b'{' => depth += 1,
                b'}' if depth == 0 => {
                    self.blank(index, index + 1, Fill::Text);
                    return index + 1;
                }
                b'}' => depth -= 1,
                _ => {}
            }

            index = self.skip(index);
        }

        self.bytes.len()
    }

    fn skip(&mut self, index: usize) -> usize {
        let bytes = self.bytes;
        let rest = &bytes[index..];

        if rest.starts_with(b"--") {
            let end = match long_bracket_level(bytes, index + 2) {
                Some(level) => long_bracket_end(bytes, index + 2, level),
                None => rest
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(bytes.len(), |offset| index + offset),
            };

            return self.span(index, end, Fill::Comment);
        }

        if let Some(level) = long_bracket_level(bytes, index) {
            let end = long_bracket_end(bytes, index, level);
            return self.span(index, end, Fill::Text);
        }

        if rest.starts_with(b"$\"") {
            self.blank(index, index + 2, Fill::Text);
            return self.interpolated_end(index, index + 2);
        }

        if matches!(bytes[index], b'"' | b'\'') {
            let end = quoted_end(bytes, index + 1, bytes[index]);
            return self.span(index, end, Fill::Text);
        }

        index + 1
    }
}

pub struct Masked {
    pub code: String,
    pub values: String,
    pub verbatim_lines: BTreeSet<usize>,
}

fn line_starts(bytes: &[u8]) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            bytes
                .iter()
                .enumerate()
                .filter(|(_, byte)| **byte == b'\n')
                .map(|(index, _)| index + 1),
        )
        .collect()
}

pub fn masked(source: &str) -> Masked {
    let bytes = source.as_bytes();

    let mut masker = Masker {
        bytes,
        code: bytes.to_vec(),
        values: bytes.to_vec(),
        spans: Vec::new(),
    };

    let mut index = 0;

    while index < bytes.len() {
        index = masker.skip(index);
    }

    let starts = line_starts(bytes);
    let verbatim_lines = starts
        .iter()
        .enumerate()
        .filter(|(_, start)| {
            masker
                .spans
                .iter()
                .any(|&(from, to)| from < **start && **start < to)
        })
        .map(|(line, _)| line + 1)
        .collect();

    Masked {
        code: String::from_utf8_lossy(&masker.code).into_owned(),
        values: String::from_utf8_lossy(&masker.values).into_owned(),
        verbatim_lines,
    }
}

pub fn code_mask(source: &str) -> String {
    masked(source).code
}
