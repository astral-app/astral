use std::collections::BTreeSet;

use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;

use crate::label::{Label, Run};
use crate::wrap::{Measure, PieceKind};

const EMOJI_SCALE: f64 = 1.25;
const GLUE: [char; 5] = ['\u{a0}', '\u{2007}', '\u{202f}', '\u{2060}', '\u{feff}'];

#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub text: String,
    pub width: f64,
    pub run: usize,
    pub opens: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub kind: PieceKind,
    pub parts: Vec<Part>,
    pub width: f64,
    pub height: f64,
}

pub(crate) fn is_space(character: char) -> bool {
    character.is_whitespace() && character != '\n' && !GLUE.contains(&character)
}

fn breaks_inside_word(text: &str) -> impl Iterator<Item = usize> + '_ {
    let characters: Vec<(usize, char)> = text.char_indices().collect();

    (1..characters.len()).filter_map(move |index| {
        let (offset, next) = characters[index];
        let previous = characters[index - 1].1;
        let after_path = matches!(previous, '/' | '?') && next.is_alphanumeric();
        let after_hyphen = previous == '-'
            && next.is_alphabetic()
            && index >= 2
            && characters[index - 2].1.is_alphabetic();

        (after_path || after_hyphen).then_some(offset)
    })
}

fn writes_without_spaces(character: char) -> bool {
    matches!(
        character,
        '\u{e01}'..='\u{e3a}'
            | '\u{e40}'..='\u{e4e}'
            | '\u{e81}'..='\u{ece}'
            | '\u{edc}'..='\u{edf}'
            | '\u{1000}'..='\u{103f}'
            | '\u{1050}'..='\u{108f}'
            | '\u{109a}'..='\u{109f}'
            | '\u{1780}'..='\u{17d3}'
            | '\u{17d7}'
            | '\u{17dc}'
            | '\u{17dd}'
            | '\u{a9e0}'..='\u{a9ef}'
            | '\u{a9fa}'..='\u{a9fe}'
            | '\u{aa60}'..='\u{aa7f}'
    )
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn listed_word_ends(text: &str) -> Vec<usize> {
    LineSegmenter::new_dictionary(LineBreakOptions::default())
        .segment_str(text)
        .collect()
}

#[cfg(target_family = "wasm")]
pub(crate) fn listed_word_ends(_text: &str) -> Vec<usize> {
    Vec::new()
}

fn unspaced_word_ends(text: &str, measure: &mut dyn Measure) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut start = 0;

    while let Some(offset) = text[start..].find(writes_without_spaces) {
        let from = start + offset;
        let length = text[from..]
            .find(|character| !writes_without_spaces(character))
            .unwrap_or(text.len() - from);
        let words = &text[from..from + length];

        ends.extend(
            measure
                .word_ends(words)
                .into_iter()
                .filter(|end| (1..length).contains(end) && words.is_char_boundary(*end))
                .map(|end| from + end),
        );
        start = from + length;
    }

    ends
}

fn break_offsets(text: &str, measure: &mut dyn Measure) -> Vec<usize> {
    let segmenter = LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());
    let mut offsets: BTreeSet<usize> = segmenter.segment_str(text).collect();

    offsets.extend(breaks_inside_word(text));
    offsets.extend(unspaced_word_ends(text, measure));
    offsets.insert(0);
    offsets.insert(text.len());
    offsets.into_iter().collect()
}

struct Stretch<'l> {
    text: String,
    starts: Vec<(usize, usize)>,
    label: &'l Label,
}

impl Stretch<'_> {
    fn run_at(&self, offset: usize) -> usize {
        let index = self
            .starts
            .partition_point(|(start, _)| *start <= offset)
            .saturating_sub(1);

        self.starts[index].1
    }

    fn split_by_run(&self, from: usize, to: usize) -> Vec<(usize, usize, usize)> {
        let mut pieces = Vec::new();
        let mut start = from;

        while start < to {
            let run = self.run_at(start);
            let end = self
                .starts
                .iter()
                .map(|(offset, _)| *offset)
                .find(|offset| *offset > start)
                .unwrap_or(self.text.len())
                .min(to);

            pieces.push((start, end, run));
            start = end;
        }

        pieces
    }
}

fn atomic_part(label: &Label, run: &Run, index: usize) -> (Part, PieceKind) {
    let (text, width, opens) = match (run.emoji, run.image, run.advance) {
        (Some(emoji), image, _) => {
            let shown = if image.is_some() {
                String::new()
            } else {
                run.text.clone()
            };

            (shown, emoji.width, true)
        }
        (None, Some(image), _) => (
            String::new(),
            image.size.unwrap_or(label.size * EMOJI_SCALE),
            false,
        ),
        (None, None, advance) => (String::new(), advance.unwrap_or(0.0), false),
    };

    (
        Part {
            text,
            width,
            run: index,
            opens,
        },
        PieceKind::Word,
    )
}

fn stretch_parts(stretch: &Stretch, measure: &mut dyn Measure, parts: &mut Vec<(Part, PieceKind)>) {
    let offsets = break_offsets(&stretch.text, measure);
    let label = stretch.label;

    for pair in offsets.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let segment = &stretch.text[start..end];
        let newline = segment.ends_with('\n') as usize;
        let body = &segment[..segment.len() - newline];
        let word_end = start + body.trim_end_matches(is_space).len();
        let space_end = end - newline;

        for (index, (from, to, run)) in stretch
            .split_by_run(start, word_end)
            .into_iter()
            .enumerate()
        {
            let text = stretch.text[from..to].to_owned();
            let width = measure.width(&text, label, &label.runs[run]);
            let opens = index == 0 && start > 0;
            parts.push((
                Part {
                    text,
                    width,
                    run,
                    opens,
                },
                PieceKind::Word,
            ));
        }

        for (from, to, run) in stretch.split_by_run(word_end, space_end) {
            let text = stretch.text[from..to].to_owned();
            let width = measure.width(&text, label, &label.runs[run]);
            parts.push((
                Part {
                    text,
                    width,
                    run,
                    opens: false,
                },
                PieceKind::Space,
            ));
        }

        if newline == 1 {
            let run = stretch.run_at(space_end);

            let part = Part {
                text: "\n".to_owned(),
                width: 0.0,
                run,
                opens: false,
            };

            parts.push((part, PieceKind::Break));
        }
    }
}

fn parts_of(label: &Label, measure: &mut dyn Measure) -> Vec<(Part, PieceKind)> {
    let mut parts = Vec::new();
    let mut index = 0;

    while index < label.runs.len() {
        let run = &label.runs[index];

        if run.is_atomic() {
            parts.push(atomic_part(label, run, index));
            index += 1;
            continue;
        }

        let mut stretch = Stretch {
            text: String::new(),
            starts: Vec::new(),
            label,
        };

        while index < label.runs.len() && !label.runs[index].is_atomic() {
            stretch.starts.push((stretch.text.len(), index));
            stretch.text.push_str(&label.runs[index].text);
            index += 1;
        }

        stretch_parts(&stretch, measure, &mut parts);
    }

    parts
}

pub(crate) fn tokens_of(label: &Label, measure: &mut dyn Measure) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();

    for (part, kind) in parts_of(label, measure) {
        let run = &label.runs[part.run];
        let height = run
            .emoji
            .map(|emoji| emoji.size)
            .or(run.image.map(|_| part.width))
            .unwrap_or(0.0);

        let joins = |last: &Token| {
            kind == PieceKind::Word
                && last.kind == PieceKind::Word
                && !part.opens
                && last
                    .parts
                    .last()
                    .is_none_or(|previous| label.runs[previous.run].emoji.is_none())
        };

        match tokens.last_mut() {
            Some(last) if joins(last) => {
                last.width += part.width;
                last.height = last.height.max(height);
                last.parts.push(part);
            }
            _ => tokens.push(Token {
                kind,
                width: part.width,
                height,
                parts: vec![part],
            }),
        }
    }

    tokens
}
