use std::ops::Range;

use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

use crate::label::Label;
use crate::wrap::{ELLIPSIS, Line, Measure, Piece};

const OBJECT: &str = "\u{FFFC}";
const FIRST_STRONG_ISOLATE: char = '\u{2068}';
const POP_ISOLATE: char = '\u{2069}';

fn turns(character: char) -> bool {
    matches!(
        bidi_class(character),
        BidiClass::R
            | BidiClass::AL
            | BidiClass::AN
            | BidiClass::RLE
            | BidiClass::RLO
            | BidiClass::RLI
            | BidiClass::LRO
    )
}

pub fn has_right_to_left(text: &str) -> bool {
    !text.is_ascii() && text.chars().any(turns)
}

struct Source {
    text: String,
    cursors: Vec<usize>,
    ends: Vec<usize>,
}

struct Placed {
    range: Range<usize>,
    piece: usize,
}

impl Source {
    fn of(label: &Label) -> Self {
        let mut source = Self {
            text: String::new(),
            cursors: Vec::new(),
            ends: Vec::new(),
        };

        for run in &label.runs {
            source.cursors.push(source.text.len());
            source.text.push_str(if run.is_atomic() {
                OBJECT
            } else {
                &run.text
            });
            source.ends.push(source.text.len());
        }

        source
    }

    fn place(&mut self, label: &Label, piece: &Piece) -> Option<Range<usize>> {
        let start = self.cursors[piece.run];
        let end = self.ends[piece.run];

        if label.runs[piece.run].is_atomic() {
            self.cursors[piece.run] = end;
            return Some(start..end);
        }

        let text = said(piece);
        let left_out = self.text[start..end].find(text)?;

        if !self.text[start..start + left_out].trim().is_empty() {
            return None;
        }

        let found = start + left_out..start + left_out + text.len();
        self.cursors[piece.run] = found.end;

        Some(found)
    }
}

fn said(piece: &Piece) -> &str {
    if piece.ending {
        piece.text.strip_suffix(ELLIPSIS).unwrap_or(&piece.text)
    } else {
        &piece.text
    }
}

fn overlap(first: &Range<usize>, second: &Range<usize>) -> Option<Range<usize>> {
    let shared = first.start.max(second.start)..first.end.min(second.end);

    (!shared.is_empty()).then_some(shared)
}

struct Order<'a> {
    label: &'a Label,
    info: &'a BidiInfo<'a>,
    measure: &'a mut dyn Measure,
}

impl Order<'_> {
    fn fragment(&mut self, piece: &Piece, text: &str, level: Level) -> Piece {
        let whole = text == piece.text || self.label.runs[piece.run].is_atomic();

        Piece {
            text: if whole {
                piece.text.clone()
            } else {
                text.to_owned()
            },
            x: 0.0,
            width: if whole {
                piece.width
            } else {
                self.measure
                    .width(text, self.label, &self.label.runs[piece.run])
            },
            run: piece.run,
            ending: piece.ending,
            right_to_left: level.is_rtl(),
        }
    }

    fn arranged(&mut self, line: &Line, placed: &[Placed]) -> Option<Vec<Piece>> {
        let whole = placed.first()?.range.start..placed.last()?.range.end;
        let paragraph = self
            .info
            .paragraphs
            .iter()
            .find(|paragraph| paragraph.range.contains(&whole.start))?;
        let base = paragraph.level;
        let (levels, runs) = self
            .info
            .visual_runs(paragraph, whole.start..whole.end.min(paragraph.range.end));
        let mut pieces = Vec::new();

        for run in runs {
            let level = levels[run.start];
            let mut within: Vec<Piece> = placed
                .iter()
                .filter_map(|place| {
                    let shared = overlap(&place.range, &run)?;

                    Some(self.fragment(&line.pieces[place.piece], &self.info.text[shared], level))
                })
                .collect();

            if level.is_rtl() {
                within.reverse();
            }

            pieces.append(&mut within);
        }

        if let Some(cut) = line.pieces.last().filter(|piece| piece.ending) {
            let ellipsis = self.fragment(cut, ELLIPSIS, base);

            if base.is_rtl() {
                pieces.insert(0, ellipsis);
            } else {
                pieces.push(ellipsis);
            }
        }

        Some(pieces)
    }
}

fn places(source: &mut Source, label: &Label, line: &Line) -> Option<Vec<Placed>> {
    line.pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| {
            !said(piece).is_empty() || (!piece.ending && label.runs[piece.run].is_atomic())
        })
        .map(|(index, piece)| {
            Some(Placed {
                range: source.place(label, piece)?,
                piece: index,
            })
        })
        .collect()
}

pub(crate) fn reorder(label: &Label, lines: &mut [Line], measure: &mut dyn Measure) {
    if !label.runs.iter().any(|run| has_right_to_left(&run.text)) {
        return;
    }

    let mut source = Source::of(label);
    let text = source.text.clone();
    let info = BidiInfo::new(&text, None);
    let mut order = Order {
        label,
        info: &info,
        measure,
    };

    for line in lines {
        let Some(placed) = places(&mut source, label, line) else {
            return;
        };

        let Some(pieces) = order.arranged(line, &placed) else {
            continue;
        };

        let mut x = line.start;
        line.pieces = pieces;

        for piece in &mut line.pieces {
            piece.x = x;
            x += piece.width;
        }

        line.width = x - line.start;
    }
}

pub fn as_shown(text: &str) -> String {
    let info = BidiInfo::new(text, None);

    info.paragraphs
        .iter()
        .map(|paragraph| {
            let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());

            runs.into_iter()
                .map(|run| {
                    let part = &text[run.clone()];

                    if levels[run.start].is_rtl() {
                        part.chars().rev().collect()
                    } else {
                        part.to_owned()
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .concat()
}

pub fn isolated(text: &str) -> String {
    format!("{FIRST_STRONG_ISOLATE}{text}{POP_ISOLATE}")
}
