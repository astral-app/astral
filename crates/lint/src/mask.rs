use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Comment,
    Text,
}

/// A text template being read. `braces` counts the open ones while in the code of one of its parts.
struct Interpolated {
    start: usize,
    braces: Option<usize>,
}

struct Masker<'a> {
    bytes: &'a [u8],
    code: Vec<u8>,
    values: Vec<u8>,
    spans: Vec<(usize, usize)>,
    open: Vec<Interpolated>,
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

    fn run(&mut self) {
        let mut index = 0;

        while index < self.bytes.len() {
            index = match self.open.last().map(|text| text.braces) {
                Some(None) => self.interpolated_text(index),
                Some(Some(depth)) => self.interpolated_code(index, depth),
                None => self.skip(index),
            };
        }

        while let Some(text) = self.open.pop() {
            self.spans.push((text.start, self.bytes.len()));
        }
    }

    fn set_braces(&mut self, braces: Option<usize>) {
        if let Some(text) = self.open.last_mut() {
            text.braces = braces;
        }
    }

    fn interpolated_text(&mut self, index: usize) -> usize {
        let end = index + if self.bytes[index] == b'\\' { 2 } else { 1 };
        self.blank(index, end, Fill::Text);

        match self.bytes[index] {
            b'"' | b'\n' => {
                let closed = self.open.pop();
                self.spans.extend(closed.map(|text| (text.start, end)));
            }
            b'{' => self.set_braces(Some(0)),
            _ => {}
        }

        end
    }

    fn interpolated_code(&mut self, index: usize, depth: usize) -> usize {
        match self.bytes[index] {
            b'{' => self.set_braces(Some(depth + 1)),
            b'}' if depth == 0 => {
                self.blank(index, index + 1, Fill::Text);
                self.set_braces(None);
                return index + 1;
            }
            b'}' => self.set_braces(Some(depth - 1)),
            _ => {}
        }

        self.skip(index)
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
            self.open.push(Interpolated {
                start: index,
                braces: None,
            });
            return index + 2;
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
        open: Vec::new(),
    };

    masker.run();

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
