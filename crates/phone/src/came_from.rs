//! Goes back from a word on the screen, through every operation that built its text, to where it
//! entered the addon: an event, a setting, a saved value or an answer from the web.

use astral_core::lua::host::text_origins::{ANSWER, EVENT, FILE, HANDED, SETTING, STORAGE, WEB};
use astral_core::wire::provenance::{self, Claim};
use astral_pluto_vm::origins::{self, Input, Note, Operation, Place, Text};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const LONGEST_SHOWN: usize = 120;
const BEFORE_WORD: usize = 40;
const MOST_BESIDE: usize = 6;
const SHORTEST_PART: usize = 3;
const UNNAMED_CALL: &str = "?";
const API: &str = "astral.";
const EVENT_DATA: &str = "data.";

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "asked", rename_all = "snake_case")]
pub enum Question {
    /// A word of a text that a node shows, with the text in front of it.
    Shown {
        node: i64,
        text: String,
        before: String,
        word: String,
    },
    /// A word of a text that an earlier answer named.
    Note { note: u32, word: String },
}

/// A line of an addon's file, or of one of its modules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub chunk: String,
    pub line: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Done {
    Shown {
        addon: String,
        way: String,
        offset: Option<usize>,
    },
    Joined,
    Called {
        name: String,
        field: Option<String>,
    },
    Kept {
        place: Source,
    },
}

/// Another text from outside that went into the same operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Beside {
    pub note: u32,
    pub text: String,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Link {
    #[serde(flatten)]
    pub done: Done,
    pub line: Option<Line>,
    pub text: String,
    pub word: String,
    /// How often in a row the same line did this, as a loop does.
    pub times: usize,
    /// False when the word could also have come from one of the texts beside it.
    pub sure: bool,
    pub beside: Vec<Beside>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Source {
    Event {
        name: String,
        field: Option<String>,
        moment: Option<u64>,
    },
    Setting {
        key: String,
    },
    Storage {
        key: String,
    },
    File {
        name: String,
    },
    Web {
        address: String,
        field: Option<String>,
        moment: Option<u64>,
    },
    /// Something astral gave the addon, such as a text to change.
    Handed {
        to: String,
        field: Option<String>,
        moment: Option<u64>,
    },
    Answer {
        call: String,
        field: Option<String>,
    },
    /// Numbers are not followed.
    Number,
    /// Text made from single bytes or characters, whose origin is lost.
    Bytes,
    /// No followed text went into it.
    Code,
    Discord,
    /// The notes that far back made room for newer ones.
    Forgotten,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Trail {
    pub links: Vec<Link>,
    pub source: Source,
    pub line: Option<Line>,
    pub text: String,
    pub word: String,
}

/// The word looked for, and where it starts in the text at hand when that is known.
#[derive(Clone)]
struct Word {
    bytes: Vec<u8>,
    at: Option<usize>,
}

impl Word {
    fn shown(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

struct Next {
    note: u32,
    word: Word,
    sure: bool,
}

enum Found {
    Followed(Next),
    Ends(Source),
}

fn position(text: &[u8], part: &[u8]) -> Option<usize> {
    if part.is_empty() {
        return None;
    }

    text.windows(part.len()).position(|window| window == part)
}

fn position_in_any_case(text: &[u8], part: &[u8]) -> Option<usize> {
    if part.is_empty() {
        return None;
    }

    text.windows(part.len())
        .position(|window| window.eq_ignore_ascii_case(part))
}

fn longest_part(text: &[u8], word: &[u8]) -> Option<Word> {
    let shortest = SHORTEST_PART.max(word.len().div_ceil(2));

    (shortest..word.len()).rev().find_map(|length| {
        word.windows(length).find_map(|part| {
            position(text, part).map(|at| Word {
                bytes: part.to_vec(),
                at: Some(at),
            })
        })
    })
}

fn line_of(place: Option<&Place>) -> Option<Line> {
    place.map(|place| Line {
        chunk: place.chunk.to_string(),
        line: place.line,
    })
}

fn snippet(text: &Text, word: &Word) -> String {
    let at = word
        .at
        .or_else(|| position(&text.kept, &word.bytes))
        .unwrap_or_default();
    let shown = String::from_utf8_lossy(&text.kept);
    let from = shown.floor_char_boundary(at.saturating_sub(BEFORE_WORD).min(shown.len()));
    let to = shown.floor_char_boundary((from + LONGEST_SHOWN).min(shown.len()));
    let start = if from > 0 { "…" } else { "" };

    let end = if to < shown.len() || !text.is_whole() {
        "…"
    } else {
        ""
    };

    format!("{start}{}{end}", &shown[from..to])
}

fn text_of(id: u32) -> Text {
    origins::note(id).map_or_else(
        || Text {
            kept: [].into(),
            length: 0,
        },
        |note| note.text,
    )
}

fn followed(note: &Note) -> impl Iterator<Item = u32> {
    note.inputs.iter().filter_map(|input| match input {
        Input::Followed { note, .. } => Some(*note),
        Input::Plain(_) | Input::Number(_) => None,
    })
}

fn moment(note: &Note) -> Option<u64> {
    (note.moment > 0).then_some(note.moment)
}

fn outside(kind: &str, label: &str, note: &Note) -> Source {
    let label = label.to_owned();
    let field = note.field.as_deref().map(str::to_owned);

    match kind {
        EVENT => Source::Event {
            name: label,
            field: field.map(|field| {
                field
                    .strip_prefix(EVENT_DATA)
                    .map_or(field.clone(), str::to_owned)
            }),
            moment: moment(note),
        },
        SETTING => Source::Setting { key: label },
        STORAGE => Source::Storage { key: label },
        FILE => Source::File { name: label },
        WEB => Source::Web {
            address: label,
            field,
            moment: moment(note),
        },
        HANDED => Source::Handed {
            to: label,
            field,
            moment: moment(note),
        },
        ANSWER => Source::Answer { call: label, field },
        _ => Source::Code,
    }
}

fn length_of(input: &Input) -> usize {
    match input {
        Input::Followed { length, .. } => *length,
        Input::Plain(text) | Input::Number(text) => text.length,
    }
}

/// The piece of a joined text that the word, or most of it, is in.
fn joined_piece(note: &Note, word: &Word) -> Option<(Input, Word, bool)> {
    let from = word.at.or_else(|| position(&note.text.kept, &word.bytes))?;
    let to = from + word.bytes.len();
    let mut start = 0;
    let mut best: Option<(usize, bool, &Input, usize, usize)> = None;

    for input in &*note.inputs {
        let end = start + length_of(input);
        let (left, right) = (from.max(start), to.min(end));

        if left < right {
            let is_followed = matches!(input, Input::Followed { .. });
            let candidate = (right - left, is_followed, input, left, start);

            if best.is_none_or(|(length, known, ..)| (is_followed, right - left) > (known, length))
            {
                best = Some(candidate);
            }
        }

        start = end;
    }

    let (length, _, input, left, start) = best?;
    let whole = length == word.bytes.len();

    Some((
        input.clone(),
        Word {
            bytes: word.bytes[left - from..left - from + length].to_vec(),
            at: Some(left - start),
        },
        whole,
    ))
}

fn through_join(note: &Note, word: &Word) -> Found {
    match joined_piece(note, word) {
        Some((Input::Followed { note, .. }, word, _)) => Found::Followed(Next {
            note,
            word,
            sure: true,
        }),
        Some((Input::Number(_), ..)) => Found::Ends(Source::Number),
        Some((Input::Plain(_), ..)) => Found::Ends(Source::Code),
        None => through_call(note, word),
    }
}

type Search = fn(&[u8], &[u8]) -> Option<usize>;

fn holding(note: &Note, word: &Word, search: Search) -> Option<Next> {
    let mut found: Vec<(u32, Text, usize)> = followed(note)
        .filter_map(|id| {
            let text = text_of(id);
            let at = search(&text.kept, &word.bytes)?;

            Some((id, text, at))
        })
        .collect();
    found.sort_by_key(|(_, text, _)| text.length);
    let sure = found.len() == 1;
    let (id, text, at) = found.into_iter().next()?;

    Some(Next {
        note: id,
        word: Word {
            bytes: text.kept[at..at + word.bytes.len()].to_vec(),
            at: Some(at),
        },
        sure,
    })
}

fn plain_holding(note: &Note, word: &Word) -> Option<Source> {
    note.inputs.iter().find_map(|input| match input {
        Input::Plain(text) => position(&text.kept, &word.bytes).map(|_| Source::Code),
        Input::Number(text) => position(&text.kept, &word.bytes).map(|_| Source::Number),
        Input::Followed { .. } => None,
    })
}

fn in_part(note: &Note, word: &Word) -> Option<Next> {
    followed(note)
        .filter_map(|id| longest_part(&text_of(id).kept, &word.bytes).map(|part| (id, part)))
        .max_by_key(|(_, part)| part.bytes.len())
        .map(|(note, word)| Next {
            note,
            word,
            sure: true,
        })
}

fn whole_of(id: u32) -> Word {
    Word {
        bytes: text_of(id).kept.to_vec(),
        at: Some(0),
    }
}

fn is_host_call(note: &Note) -> Option<&str> {
    match &note.operation {
        Operation::Call(name) if name.starts_with(API) || **name == *UNNAMED_CALL => Some(name),
        _ => None,
    }
}

fn through_call(note: &Note, word: &Word) -> Found {
    if let Some(next) = holding(note, word, position) {
        return Found::Followed(next);
    }

    if let Some(source) = plain_holding(note, word) {
        return Found::Ends(source);
    }

    if let Some(next) = holding(note, word, position_in_any_case).or_else(|| in_part(note, word)) {
        return Found::Followed(next);
    }

    let mut inputs = followed(note);

    let (Some(only), None) = (inputs.next(), inputs.next()) else {
        return Found::Ends(match is_host_call(note) {
            Some(call) => Source::Answer {
                call: call.to_owned(),
                field: note.field.as_deref().map(str::to_owned),
            },
            None => Source::Code,
        });
    };

    if note.field.is_none()
        && let Some(call) = is_host_call(note)
    {
        return Found::Ends(Source::Answer {
            call: call.to_owned(),
            field: None,
        });
    }

    Found::Followed(Next {
        note: only,
        word: whole_of(only),
        sure: note.field.is_some(),
    })
}

fn beside(note: &Note, chosen: Option<u32>) -> Vec<Beside> {
    let mut known = Vec::new();

    for id in followed(note) {
        if Some(id) != chosen && !known.contains(&id) && known.len() < MOST_BESIDE {
            known.push(id);
        }
    }

    known
        .into_iter()
        .map(|id| {
            let word = whole_of(id);

            Beside {
                note: id,
                text: snippet(&text_of(id), &word),
                source: go_back(id, word).source,
            }
        })
        .collect()
}

fn go_back(id: u32, word: Word) -> Trail {
    let mut trail = Trail {
        links: Vec::new(),
        source: Source::Forgotten,
        line: None,
        text: String::new(),
        word: word.shown(),
    };

    let mut next = Some((id, word));

    while let Some((id, word)) = next.take() {
        let Some(note) = origins::note(id) else {
            trail.source = Source::Forgotten;
            break;
        };

        trail.line = line_of(note.place.as_ref());

        if note.operation != Operation::Together {
            trail.text = snippet(&note.text, &word);
            trail.word = word.shown();
        }

        let (done, found) = match &note.operation {
            Operation::Bytes => {
                trail.source = Source::Bytes;
                break;
            }
            Operation::Outside { kind, label, .. } => {
                let place = outside(kind, label, &note);

                let Some(saved) = holding(&note, &word, position) else {
                    trail.source = place;
                    break;
                };

                (Some(Done::Kept { place }), Found::Followed(saved))
            }
            Operation::Together => (None, through_call(&note, &word)),
            Operation::Join => (Some(Done::Joined), through_join(&note, &word)),
            Operation::Call(name) => (
                Some(Done::Called {
                    name: name.to_string(),
                    field: note.field.as_deref().map(str::to_owned),
                }),
                through_call(&note, &word),
            ),
        };

        let (chosen, sure) = match &found {
            Found::Followed(next) => (Some(next.note), next.sure),
            Found::Ends(_) => (None, true),
        };

        if let Some(done) = done {
            add_link(&mut trail, &note, done, chosen, sure);
        }

        match found {
            Found::Followed(followed) => next = Some((followed.note, followed.word)),
            Found::Ends(source) => trail.source = source,
        }
    }

    trail
}

fn add_link(trail: &mut Trail, note: &Note, done: Done, chosen: Option<u32>, sure: bool) {
    if let Some(last) = trail.links.last_mut()
        && last.done == done
        && last.line == trail.line
    {
        last.times += 1;
        last.sure &= sure;
        return;
    }

    trail.links.push(Link {
        done,
        line: trail.line.clone(),
        text: trail.text.clone(),
        word: trail.word.clone(),
        times: 1,
        sure,
        beside: beside(note, chosen),
    });
}

fn path_to<'a>(node: &'a Value, wanted: i64, path: &mut Vec<&'a Value>) -> bool {
    path.push(node);

    if node["id"].as_i64() == Some(wanted)
        || node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|child| path_to(child, wanted, path))
    {
        return true;
    }

    path.pop();

    false
}

fn claims_from(tree: &Value, node: i64) -> Vec<Claim> {
    let mut path = Vec::new();
    path_to(tree, node, &mut path);

    path.iter()
        .rev()
        .filter_map(|node| i32::try_from(node["id"].as_i64()?).ok())
        .flat_map(|id| provenance::claims_on(id).into_iter().rev())
        .collect()
}

/// Whether the word is in the text of a note, or of one of those it stands for.
fn has_word(id: u32, word: &[u8]) -> bool {
    origins::note(id).is_some_and(|note| match note.operation {
        Operation::Together => followed(&note).any(|id| has_word(id, word)),
        _ => position(&note.text.kept, word).is_some(),
    })
}

fn placed_word(claim: &Claim, text: &str, before: &str, word: &str) -> Word {
    let is_all_of_it =
        origins::note(claim.origin).is_some_and(|note| *note.text.kept == *text.as_bytes());

    Word {
        bytes: word.as_bytes().to_vec(),
        at: is_all_of_it.then_some(before.len()),
    }
}

fn shown(tree: &Value, node: i64, text: &str, before: &str, word: &str) -> Trail {
    let claims = claims_from(tree, node);
    let answered = provenance::who_answered(&Value::from(text));
    let known = claims.iter().chain(&answered);
    let made_it = known
        .clone()
        .find(|claim| has_word(claim.origin, word.as_bytes()));

    let mut trail = match made_it {
        Some(claim) => go_back(claim.origin, placed_word(claim, text, before, word)),
        None => Trail {
            links: Vec::new(),
            source: if known.clone().next().is_some() {
                Source::Code
            } else {
                Source::Discord
            },
            line: None,
            text: text.to_owned(),
            word: word.to_owned(),
        },
    };

    if let Some(claim) = made_it.or_else(|| known.clone().next()) {
        let offset = claims.iter().find_map(|claim| claim.place);
        trail.links.insert(
            0,
            Link {
                done: Done::Shown {
                    addon: claim.owner.clone(),
                    way: claim.way.clone(),
                    offset,
                },
                line: None,
                text: text.to_owned(),
                word: word.to_owned(),
                times: 1,
                sure: true,
                beside: Vec::new(),
            },
        );
    }

    trail
}

/// Follows a word back, or answers nothing while text is not followed.
pub(crate) fn came_from(tree: &Value, question: &Question) -> Option<Trail> {
    if !origins::is_on() {
        return None;
    }

    Some(match question {
        Question::Shown {
            node,
            text,
            before,
            word,
        } => shown(tree, *node, text, before, word),
        Question::Note { note, word } => go_back(
            *note,
            Word {
                bytes: word.as_bytes().to_vec(),
                at: None,
            },
        ),
    })
}
