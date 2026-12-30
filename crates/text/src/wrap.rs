use std::collections::HashSet;

use serde::{Serialize, Serializer};

use crate::bidi::reorder;
use crate::label::{Label, Run, line_height, line_left};
use crate::segment::{Part, listed_word_ends, tokens_of};

pub(crate) const ELLIPSIS: &str = "…";
const FIT_SLACK: f64 = 0.5;

pub trait Measure {
    fn width(&mut self, text: &str, label: &Label, run: &Run) -> f64;

    fn word_ends(&mut self, text: &str) -> Vec<usize> {
        listed_word_ends(text)
    }
}

impl<F: FnMut(&str, &Run) -> f64> Measure for F {
    fn width(&mut self, text: &str, _label: &Label, run: &Run) -> f64 {
        self(text, run)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    Word,
    Space,
    Break,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeasuredText {
    #[serde(serialize_with = "as_tuples")]
    pub pieces: Vec<(PieceKind, f64, f64)>,
    pub line: f64,
    pub indent: f64,
}

fn as_tuples<S: Serializer>(
    pieces: &[(PieceKind, f64, f64)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(
        pieces
            .iter()
            .map(|(kind, width, height)| (kind, width, height)),
    )
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Piece {
    pub text: String,
    pub x: f64,
    pub width: f64,
    pub run: usize,
    pub ending: bool,
    pub right_to_left: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub pieces: Vec<Piece>,
    pub start: f64,
    pub width: f64,
    pub height: f64,
    pub left: f64,
}

pub fn measured(label: &Label, measure: &mut dyn Measure) -> MeasuredText {
    MeasuredText {
        pieces: tokens_of(label, measure)
            .into_iter()
            .map(|token| (token.kind, token.width, token.height))
            .collect(),
        line: line_height(label),
        indent: label.indent,
    }
}

struct Wrapper<'a> {
    label: &'a Label,
    width: f64,
    measure: &'a mut dyn Measure,
    lines: Vec<Line>,
    mid_word: HashSet<usize>,
}

fn room(line: &Line, width: f64) -> f64 {
    width - line.start - line.width
}

fn push_piece(line: &mut Line, text: String, width: f64, run: usize, ending: bool) {
    let x = line.start + line.width;

    line.width += width;

    match line.pieces.last_mut() {
        Some(last) if last.run == run && last.ending == ending && !text.is_empty() => {
            last.text.push_str(&text);
            last.width += width;
        }
        _ => line.pieces.push(Piece {
            text,
            x,
            width,
            run,
            ending,
            right_to_left: false,
        }),
    }
}

impl Wrapper<'_> {
    fn measure(&mut self, text: &str, run: usize) -> f64 {
        self.measure.width(text, self.label, &self.label.runs[run])
    }

    fn fitting(&mut self, text: &str, width: f64, run: usize) -> String {
        let characters: Vec<char> = text.chars().collect();
        let (mut low, mut high) = (0, characters.len());

        while low < high {
            let middle = (low + high).div_ceil(2);
            let prefix: String = characters[..middle].iter().collect();

            if self.measure(&prefix, run) <= width + FIT_SLACK {
                low = middle;
            } else {
                high = middle - 1;
            }
        }

        characters[..low].iter().collect()
    }

    fn trim_end(&mut self, index: usize) {
        let Some(last) = self.lines[index].pieces.last() else {
            return;
        };

        if last.text.is_empty() || self.label.runs[last.run].emoji.is_some() {
            return;
        }

        let trimmed = last.text.trim_end().to_owned();
        let run = last.run;
        let width = self.measure(&trimmed, run);
        let line = &mut self.lines[index];

        let Some(last) = line.pieces.last_mut() else {
            return;
        };

        line.width -= last.width - width;
        last.width = width;
        last.text = trimmed;

        if last.text.is_empty() {
            line.pieces.pop();
        }
    }

    fn add_line(&mut self) -> usize {
        self.lines.push(Line {
            pieces: Vec::new(),
            start: 0.0,
            width: 0.0,
            height: line_height(self.label),
            left: 0.0,
        });
        self.lines.len() - 1
    }

    fn add_long_part(&mut self, part: &Part) {
        let mut line = self.lines.len() - 1;
        let mut text = part.text.clone();
        let mut width = part.width;
        let emoji = self.label.runs[part.run].emoji.is_some();

        while !text.is_empty() && !emoji && width > room(&self.lines[line], self.width) + FIT_SLACK
        {
            let space = room(&self.lines[line], self.width);
            let fitted = self.fitting(&text, space, part.run);

            if fitted.is_empty() && self.lines[line].width == 0.0 {
                break;
            }

            if !fitted.is_empty() {
                let fitted_width = self.measure(&fitted, part.run);
                push_piece(
                    &mut self.lines[line],
                    fitted.clone(),
                    fitted_width,
                    part.run,
                    false,
                );
            }

            line = self.add_line();
            self.mid_word.insert(line);
            text = text[fitted.len()..].to_owned();
            width = self.measure(&text, part.run);
        }

        push_piece(&mut self.lines[line], text, width, part.run, false);
    }

    fn shortened(&mut self, line: usize, pieces: Vec<Piece>) -> Line {
        let (start, height) = (self.lines[line].start, self.lines[line].height);

        let mut cut = Line {
            pieces: Vec::new(),
            start,
            width: 0.0,
            height,
            left: 0.0,
        };

        for piece in pieces {
            let space = self.width - start - cut.width - self.measure(ELLIPSIS, piece.run);

            if piece.width <= space {
                push_piece(&mut cut, piece.text, piece.width, piece.run, piece.ending);
                continue;
            }

            let emoji = self.label.runs[piece.run].emoji.is_some();

            let part = if emoji || piece.text.is_empty() {
                String::new()
            } else {
                self.fitting(&piece.text, space - FIT_SLACK, piece.run)
                    .trim_end()
                    .to_owned()
            };

            let shown = format!("{part}{ELLIPSIS}");
            let width = self.measure(&shown, piece.run);
            push_piece(&mut cut, shown, width, piece.run, true);
            return cut;
        }

        cut
    }

    fn run(mut self) -> Vec<Line> {
        let tokens = tokens_of(self.label, self.measure);

        for token in tokens {
            let mut line = self.lines.len() - 1;

            match token.kind {
                PieceKind::Break => {
                    self.trim_end(line);
                    self.add_line();
                    continue;
                }
                PieceKind::Space => {
                    if self.lines[line].width > 0.0 || self.lines.len() == 1 {
                        for part in token.parts {
                            push_piece(
                                &mut self.lines[line],
                                part.text,
                                part.width,
                                part.run,
                                false,
                            );
                        }
                    }

                    continue;
                }
                PieceKind::Word => {}
            }

            let used = self.lines[line].start + self.lines[line].width;

            if used > 0.0 && token.width > room(&self.lines[line], self.width) + FIT_SLACK {
                self.trim_end(line);
                line = self.add_line();
            }

            self.lines[line].height = self.lines[line].height.max(token.height);

            for part in &token.parts {
                self.add_long_part(part);
            }
        }

        if self.lines.len() > 1 {
            self.trim_end(self.lines.len() - 1);
        }

        self.limited()
    }

    fn limited(mut self) -> Vec<Line> {
        let limit = self
            .label
            .max_lines
            .map_or(self.lines.len(), |limit| limit.max(0.0) as usize);

        if limit == 0 || limit >= self.lines.len() {
            return self.lines;
        }

        let last = limit - 1;
        let cut = &self.lines[limit];
        let run = cut
            .pieces
            .first()
            .or(self.lines[last].pieces.last())
            .map(|piece| piece.run);
        let mut pieces = self.lines[last].pieces.clone();

        if let Some(run) = run.filter(|_| !self.mid_word.contains(&limit)) {
            let width = self.measure(" ", run);
            pieces.push(Piece {
                text: " ".to_owned(),
                x: 0.0,
                width,
                run,
                ending: false,
                right_to_left: false,
            });
        }

        pieces.extend(self.lines[limit].pieces.clone());
        let ending = self.shortened(last, pieces);
        self.lines.truncate(last);
        self.lines.push(ending);
        self.lines
    }
}

pub fn wrap(label: &Label, width: f64, measure: &mut dyn Measure) -> Vec<Line> {
    let wrapper = Wrapper {
        label,
        width,
        measure: &mut *measure,
        lines: vec![Line {
            pieces: Vec::new(),
            start: label.indent,
            width: 0.0,
            height: line_height(label),
            left: 0.0,
        }],
        mid_word: HashSet::new(),
    };

    let mut lines = wrapper.run();
    reorder(label, &mut lines, measure);

    lines
}

pub fn wrap_aligned(
    label: &Label,
    width: f64,
    right_to_left: bool,
    measure: &mut dyn Measure,
) -> Vec<Line> {
    let mut lines = wrap(label, width, measure);

    for line in &mut lines {
        line.left = line_left(label, room(line, width), right_to_left);
    }

    lines
}
