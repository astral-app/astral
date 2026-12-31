use super::{ESCAPE, Matcher, occurs};
use crate::meter::StepLimit;
use crate::vm::Error;

const MOST_EXAMPLES: usize = 3;
const MOST_CHECKS: usize = 3000;
const MOST_STEPS: usize = 400_000;
const LONGEST_TEXT: usize = 400;
const BYTES: usize = 256;

const GROUPS: [&[u8]; 7] = [
    b"abcdefghijklmnopqrstuvwxyz",
    b"1234567890",
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    b" ",
    b"-_.,!:/#@&=+*'\"()[]{}<>?;%$^~|`\\",
    b"\n\t",
    b"\xC3\xE2\xF0\xA9\x9F\x82\x98\x80",
];

const TYPOS: &[u8] = b"x1- .A";

/// What a pattern finds and what it only just doesn't. The matcher itself has judged every text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Examples {
    pub catches: Vec<String>,
    /// Each is one character away from a text that the pattern finds.
    pub misses: Vec<String>,
}

type Set = [bool; BYTES];

/// The bytes one item of a pattern takes, the nicest ones to read first.
#[derive(Clone)]
struct Choice {
    allowed: Set,
    liked: Vec<u8>,
}

impl Choice {
    fn new(allowed: Set, listed: &[u8]) -> Self {
        let count = allowed.iter().filter(|is_allowed| **is_allowed).count();

        if listed.len() == count {
            return Self {
                allowed,
                liked: listed.to_vec(),
            };
        }

        let is_allowed = |byte: &u8| allowed[usize::from(*byte)];
        let mut liked: Vec<u8> = GROUPS.concat().into_iter().filter(is_allowed).collect();
        liked.extend(
            (0..=u8::MAX).filter(|byte| is_allowed(byte) && !GROUPS.concat().contains(byte)),
        );

        Self { allowed, liked }
    }

    fn pick(&self, at: usize, fits: impl Fn(u8) -> bool) -> Option<u8> {
        let fitting: Vec<u8> = self
            .liked
            .iter()
            .copied()
            .filter(|byte| fits(*byte))
            .collect();
        let first = *fitting.first()?;
        let alike = GROUPS
            .iter()
            .find(|group| group.contains(&first))
            .map_or(1, |group| {
                fitting
                    .iter()
                    .take_while(|byte| group.contains(byte))
                    .count()
            });

        Some(fitting[at % alike])
    }
}

enum Piece {
    Item {
        choice: Choice,
        least: usize,
        most: usize,
    },
    Balanced(u8, u8),
    Edge(Set),
    Open,
    Place,
    Close,
    Again(usize),
    End,
}

/// How a text is made: how often repeats repeat, and which of the fitting letters they start at.
#[derive(Clone, Copy)]
struct Style {
    repeats: usize,
    shift: usize,
}

const STYLES: [Style; 10] = [
    Style {
        repeats: 3,
        shift: 0,
    },
    Style {
        repeats: 0,
        shift: 1,
    },
    Style {
        repeats: 1,
        shift: 2,
    },
    Style {
        repeats: 1,
        shift: 0,
    },
    Style {
        repeats: 0,
        shift: 0,
    },
    Style {
        repeats: 2,
        shift: 4,
    },
    Style {
        repeats: 4,
        shift: 1,
    },
    Style {
        repeats: 5,
        shift: 3,
    },
    Style {
        repeats: 8,
        shift: 0,
    },
    Style {
        repeats: 18,
        shift: 0,
    },
];

fn set_of(matcher: &Matcher, at: usize, end: usize) -> Set {
    std::array::from_fn(|byte| {
        let source = [byte as u8];
        Matcher::new(&source, matcher.pattern).single_match(0, at, end)
    })
}

/// The bytes that a set names one by one, in the order it names them.
fn listed(item: &[u8]) -> Vec<u8> {
    let Some(inside) = item
        .strip_prefix(b"[")
        .and_then(|rest| rest.strip_suffix(b"]"))
    else {
        return Vec::new();
    };

    let mut bytes = Vec::new();

    for byte in inside {
        if *byte != ESCAPE && !bytes.contains(byte) {
            bytes.push(*byte);
        }
    }

    bytes
}

fn pieces_of(pattern: &[u8]) -> Result<Vec<Piece>, Error> {
    let matcher = Matcher::new(b"", pattern);
    matcher.check()?;

    let mut pieces = Vec::new();
    let mut at = 0;

    while let Some(&byte) = pattern.get(at) {
        let next = pattern.get(at + 1).copied();

        let (piece, end) = match (byte, next) {
            (b'(', Some(b')')) => (Piece::Place, at + 2),
            (b'(', _) => (Piece::Open, at + 1),
            (b')', _) => (Piece::Close, at + 1),
            (b'$', None) => (Piece::End, at + 1),
            (ESCAPE, Some(b'b')) => (Piece::Balanced(pattern[at + 2], pattern[at + 3]), at + 4),
            (ESCAPE, Some(b'f')) => {
                let end = matcher.class_end(at + 2)?;
                (Piece::Edge(set_of(&matcher, at + 2, end)), end)
            }
            (ESCAPE, Some(digit)) if digit.is_ascii_digit() => {
                (Piece::Again(usize::from(digit - b'1')), at + 2)
            }
            _ => {
                let end = matcher.class_end(at)?;
                let choice = Choice::new(set_of(&matcher, at, end), &listed(&pattern[at..end]));

                let (least, most, length) = match pattern.get(end) {
                    Some(b'?') => (0, 1, 1),
                    Some(b'+') => (1, usize::MAX, 1),
                    Some(b'*' | b'-') => (0, usize::MAX, 1),
                    _ => (1, 1, 0),
                };

                (
                    Piece::Item {
                        choice,
                        least,
                        most,
                    },
                    end + length,
                )
            }
        };

        pieces.push(piece);
        at = end;
    }

    Ok(pieces)
}

#[derive(Default)]
struct Writer {
    text: Vec<u8>,
    captures: Vec<(usize, Option<usize>)>,
    /// What the next byte has to be, after a `%f`.
    edge: Option<Set>,
    has_ended: bool,
}

impl Writer {
    fn fits(&self, byte: u8) -> bool {
        self.edge.is_none_or(|edge| edge[usize::from(byte)])
    }

    fn put(&mut self, byte: u8) -> Option<()> {
        if self.has_ended || !self.fits(byte) || self.text.len() >= LONGEST_TEXT {
            return None;
        }

        self.edge = None;
        self.text.push(byte);
        Some(())
    }

    fn write(&mut self, piece: &Piece, coming_edge: Option<&Set>, style: Style) -> Option<()> {
        match piece {
            Piece::Item {
                choice,
                least,
                most,
            } => {
                let count = style.repeats.clamp(*least, *most);

                for index in 0..count {
                    let is_last = index + 1 == count;

                    let is_allowed_before = |byte: u8| {
                        !is_last || coming_edge.is_none_or(|edge| !edge[usize::from(byte)])
                    };

                    let picked = choice.pick(style.shift + index, |byte| {
                        choice.allowed[usize::from(byte)]
                            && self.fits(byte)
                            && is_allowed_before(byte)
                    });

                    match picked {
                        Some(byte) => self.put(byte)?,
                        None if index >= *least => break,
                        None => return None,
                    }
                }
            }
            Piece::Balanced(open, close) => {
                self.put(*open)?;

                for byte in b"abc".iter().take(style.repeats) {
                    self.put(*byte)?;
                }

                self.put(*close)?;
            }
            Piece::Edge(set) => {
                let before = self.text.last().copied().unwrap_or(0);

                if set[usize::from(before)] {
                    if !self.text.is_empty() {
                        return None;
                    }

                    let outside: Set = std::array::from_fn(|byte| !set[byte]);
                    self.put(Choice::new(outside, &[]).pick(0, |_| true)?)?;
                }

                self.edge = Some(*set);
            }
            Piece::Open => self.captures.push((self.text.len(), None)),
            Piece::Place => self.captures.push((self.text.len(), Some(self.text.len()))),
            Piece::Close => {
                let end = self.text.len();
                let open = self
                    .captures
                    .iter_mut()
                    .rev()
                    .find(|(_, end)| end.is_none())?;
                open.1 = Some(end);
            }
            Piece::Again(index) => {
                let (start, end) = *self.captures.get(*index)?;

                for byte in self.text[start..end?].to_vec() {
                    self.put(byte)?;
                }
            }
            Piece::End => {
                self.close_edge()?;
                self.has_ended = true;
            }
        }

        Some(())
    }

    /// The end of a text counts as a zero byte to `%f`; when that doesn't fit, one more letter does.
    fn close_edge(&mut self) -> Option<()> {
        if let Some(edge) = self.edge
            && !edge[0]
        {
            self.put(Choice::new(edge, &[]).pick(0, |_| true)?)?;
        }

        Some(())
    }
}

fn coming_edge(rest: &[Piece]) -> Option<&Set> {
    rest.iter()
        .find(|piece| !matches!(piece, Piece::Open | Piece::Place | Piece::Close))
        .and_then(|piece| match piece {
            Piece::Edge(set) => Some(set),
            _ => None,
        })
}

fn written(pieces: &[Piece], style: Style) -> Option<String> {
    let mut writer = Writer::default();

    for (index, piece) in pieces.iter().enumerate() {
        writer.write(piece, coming_edge(&pieces[index + 1..]), style)?;
    }

    writer.close_edge()?;
    String::from_utf8(writer.text).ok()
}

/// Discord cuts the spaces around a message and refuses an empty one, so such a text can't be sent.
fn is_sendable(text: &str) -> bool {
    !text.is_empty() && text.trim() == text
}

/// Every text that is one character away: one left out, one swapped, one added.
fn near(text: &str) -> [Vec<String>; 3] {
    let places: Vec<(usize, char)> = text.char_indices().collect();
    let typos = || TYPOS.iter().map(|byte| char::from(*byte));

    let without = |at: usize, letter: char| {
        let (before, after) = (&text[..at], &text[at + letter.len_utf8()..]);
        (before, after)
    };

    let left_out = places
        .iter()
        .map(|(at, letter)| {
            let (before, after) = without(*at, *letter);
            format!("{before}{after}")
        })
        .collect();
    let swapped = typos()
        .flat_map(|typo| {
            places
                .iter()
                .filter(move |(_, letter)| *letter != typo)
                .map(move |(at, letter)| {
                    let (before, after) = without(*at, *letter);
                    format!("{before}{typo}{after}")
                })
        })
        .collect();
    let added = typos()
        .flat_map(|typo| {
            places
                .iter()
                .map(|(at, _)| *at)
                .chain([text.len()])
                .map(move |at| format!("{}{typo}{}", &text[..at], &text[at..]))
        })
        .collect();

    [left_out, swapped, added]
}

struct Judge<'a> {
    pattern: &'a [u8],
    checks_left: usize,
    steps: StepLimit,
}

impl Judge<'_> {
    /// What the matcher says, or nothing when it gave up or this pattern has had its share of time.
    fn finds(&mut self, text: &str) -> Option<bool> {
        self.checks_left = self.checks_left.checked_sub(1)?;
        occurs(text.as_bytes(), self.pattern, &mut self.steps).ok()
    }
}

/// Texts that can be sent as a message, or any other ones when there are none.
#[derive(Default)]
struct Found {
    sendable: Vec<String>,
    others: Vec<String>,
}

impl Found {
    fn is_full(&self) -> bool {
        self.sendable.len() == MOST_EXAMPLES
    }

    fn keep(&mut self, text: String) {
        let texts = if is_sendable(&text) {
            &mut self.sendable
        } else {
            &mut self.others
        };

        if !text.is_empty() && texts.len() < MOST_EXAMPLES && !texts.contains(&text) {
            texts.push(text);
        }
    }

    fn texts(self) -> Vec<String> {
        if self.sendable.is_empty() {
            self.others
        } else {
            self.sendable
        }
    }
}

/// The text itself, and the same between letters, so that spaces at its ends can be sent.
fn framed(text: &str) -> [String; 5] {
    [
        text.to_owned(),
        text.trim().to_owned(),
        format!("a{text}"),
        format!("{text}b"),
        format!("a{text}b"),
    ]
}

fn catches_of(judge: &mut Judge, pieces: &[Piece]) -> Vec<String> {
    let mut found = Found::default();
    let written: Vec<String> = STYLES
        .iter()
        .filter_map(|style| written(pieces, *style))
        .collect();

    for text in &written {
        if let Some(text) = framed(text)
            .into_iter()
            .find(|text| is_sendable(text) && judge.finds(text) == Some(true))
        {
            found.keep(text);
        } else if judge.finds(text) == Some(true) {
            found.keep(text.clone());
        }
    }

    let first = found.sendable.first().or(found.others.first()).cloned();
    let [_, _, longer] = first.map(|text| near(&text)).unwrap_or_default();

    for text in longer {
        if found.is_full() {
            break;
        }

        if is_sendable(&text) && judge.finds(&text) == Some(true) {
            found.keep(text);
        }
    }

    found.texts()
}

fn near_misses(judge: &mut Judge, catches: &[String]) -> Vec<String> {
    let mut found = Found::default();

    for edits in catches.iter().flat_map(|caught| near(caught)) {
        let missed = edits
            .into_iter()
            .filter(|text| is_sendable(text) && !found.sendable.contains(text))
            .find(|text| judge.finds(text) == Some(false));

        if let Some(text) = missed {
            found.keep(text);
        }
    }

    for text in catches.iter().flat_map(|caught| near(caught)).flatten() {
        if found.is_full() {
            break;
        }

        if judge.finds(&text) == Some(false) {
            found.keep(text);
        }
    }

    found.texts()
}

/// Makes up to three texts that a Lua pattern finds, and three that miss by one character.
///
/// # Errors
///
/// Gives the matcher's message when the pattern is malformed.
pub fn examples(pattern: &[u8]) -> Result<Examples, String> {
    let body = pattern.strip_prefix(b"^").unwrap_or(pattern);
    let pieces = pieces_of(body).map_err(|error| crate::vm::display(&error.value()))?;

    let mut judge = Judge {
        pattern,
        checks_left: MOST_CHECKS,
        steps: StepLimit(MOST_STEPS),
    };

    let catches = catches_of(&mut judge, &pieces);
    let misses = near_misses(&mut judge, &catches);

    Ok(Examples { catches, misses })
}
