use serde::Serialize;

use crate::inline::{Run, Style, inline};

pub const QUOTE_TO_THE_END: &str = ">>> ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Paragraph,
    Heading,
    Subtext,
    Quote,
    Bullet,
    Ordered,
    CodeBlock,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Block {
    pub kind: BlockKind,
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub runs: Vec<Run>,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn block(kind: BlockKind, level: u32, text: &str) -> Block {
    Block {
        kind,
        level,
        number: None,
        language: None,
        runs: inline(text),
    }
}

/// A line without the mark that says what it is.
pub struct Line<'a> {
    pub kind: BlockKind,
    pub level: u32,
    pub number: Option<u32>,
    pub text: &'a str,
}

fn marked(kind: BlockKind, level: u32, text: &str) -> Line<'_> {
    Line {
        kind,
        level,
        number: None,
        text,
    }
}

fn heading(line: &str) -> Option<Line<'_>> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    let text = line[hashes..].strip_prefix(' ')?;

    ((1..=3).contains(&hashes) && !text.trim().is_empty())
        .then(|| marked(BlockKind::Heading, hashes as u32, text))
}

fn list_item(line: &str) -> Option<Line<'_>> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let trimmed = &line[indent..];
    let depth = (indent / 2) as u32 + 1;

    if let Some(text) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        return Some(marked(BlockKind::Bullet, depth, text));
    }

    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    let text = trimmed.get(digits..)?.strip_prefix(". ")?;

    (digits > 0 && digits < 10).then(|| Line {
        number: trimmed[..digits].parse().ok(),
        ..marked(BlockKind::Ordered, depth, text)
    })
}

pub fn read_line(line: &str) -> Line<'_> {
    if let Some(text) = line.strip_prefix("-# ") {
        return marked(BlockKind::Subtext, 0, text);
    }

    if let Some(text) = line.strip_prefix("> ") {
        return marked(BlockKind::Quote, 0, text);
    }

    heading(line)
        .or_else(|| list_item(line))
        .unwrap_or_else(|| marked(BlockKind::Paragraph, 0, line))
}

fn line_block(line: &str) -> Block {
    let line = read_line(line);

    Block {
        number: line.number,
        ..block(line.kind, line.level, line.text)
    }
}

fn code_block(lines: &[&str]) -> Option<(usize, Block)> {
    let first = lines.first()?.strip_prefix("```")?;

    if let Some(inline_end) = first.find("```") {
        return Some((1, code(None, &first[..inline_end])));
    }

    let language = first.trim();
    let close = lines[1..]
        .iter()
        .position(|line| line.trim_end().ends_with("```"))?
        + 1;
    let mut body: Vec<&str> = lines[1..close].to_vec();
    let last = lines[close].trim_end().trim_end_matches("```");

    if !last.is_empty() {
        body.push(last);
    }

    let language = (!language.is_empty() && !language.contains(' ')).then(|| language.to_owned());

    Some((close + 1, code(language, &body.join("\n"))))
}

fn code(language: Option<String>, text: &str) -> Block {
    Block {
        kind: BlockKind::CodeBlock,
        level: 0,
        number: None,
        language,
        runs: vec![Run {
            text: text.to_owned(),
            style: Style {
                code: true,
                ..Style::default()
            },
            ..Run::default()
        }],
    }
}

fn joins_paragraph(blocks: &[Block], next: &Block) -> bool {
    next.kind == BlockKind::Paragraph
        && blocks
            .last()
            .is_some_and(|last| last.kind == BlockKind::Paragraph)
}

fn append_line(paragraph: &mut Block, next: Block) {
    paragraph.runs.push(Run {
        text: "\n".to_owned(),
        ..Run::default()
    });
    paragraph.runs.extend(next.runs);
}

pub fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut blocks: Vec<Block> = Vec::new();
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];

        if let Some((consumed, code)) = code_block(&lines[index..]) {
            blocks.push(code);
            index += consumed;
            continue;
        }

        if let Some(rest) = line.strip_prefix(QUOTE_TO_THE_END) {
            let quoted = std::iter::once(rest)
                .chain(lines[index + 1..].iter().copied())
                .collect::<Vec<_>>()
                .join("\n");
            blocks.push(block(BlockKind::Quote, 0, &quoted));
            break;
        }

        let next = line_block(line);

        if joins_paragraph(&blocks, &next)
            && let Some(last) = blocks.last_mut()
        {
            append_line(last, next);
        } else {
            blocks.push(next);
        }

        index += 1;
    }

    blocks
}
