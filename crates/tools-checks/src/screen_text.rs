use std::collections::{BTreeMap, BTreeSet, HashMap};

use memchr::memmem;

pub const PIECE_KEYS: [&str; 8] = [
    "text",
    "paragraphs.text",
    "spans.text",
    "spans.linkName",
    "accessibilityText",
    "accessibilityLabel",
    "forceValue.text",
    "largeContent.title",
];

pub const DISPLAY_KEYS: [&str; 19] = [
    "text",
    "value",
    "paragraphs.text",
    "paragraphs.label",
    "spans.text",
    "spans.linkName",
    "accessibilityText",
    "accessibilityLabel",
    "accessibilityHint",
    "accessibilityValue.text",
    "accessibilityMessageReading",
    "accessibilityActions.label",
    "rowAccessibilityActions.label",
    "accessibilityTapLabel",
    "selectionFormats.items.label",
    "placeholder",
    "forceValue.text",
    "largeContent.title",
    "truncationLabel.text",
];

const MIN_BINARY_MATCH: usize = 6;
const MIN_KEPT_PREFIX: usize = 12;
const MAX_UNIT_LETTERS: usize = 3;
const LABEL_JOINT: &str = ", ";
const NUMBER: char = '#';
const COUNTED: [&str; 79] = [
    "jan",
    "feb",
    "mar",
    "apr",
    "may",
    "jun",
    "jul",
    "aug",
    "sep",
    "oct",
    "nov",
    "dec",
    "january",
    "february",
    "march",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "today",
    "yesterday",
    "at",
    "am",
    "pm",
    "ago",
    "second",
    "seconds",
    "minute",
    "minutes",
    "hour",
    "hours",
    "day",
    "days",
    "week",
    "weeks",
    "month",
    "months",
    "year",
    "years",
    "y",
    "mo",
    "d",
    "h",
    "m",
    "member",
    "members",
    "since",
    "joined",
    "discord",
    "online",
    "offline",
    "comment",
    "comments",
    "message",
    "messages",
    "reply",
    "replies",
    "orb",
    "orbs",
    "balance",
    "badge",
    "badges",
    "more",
    "boost",
    "boosts",
    "bytes",
    "kb",
    "mb",
];
const MIN_SUBSTRING_PIECE: usize = 3;
const MAX_NAME_LENGTH: usize = 24;

const FAKE_NAMES: [&str; 16] = [
    "River", "Juniper", "Pixel", "Marlow", "Sage", "Quill", "Ember", "Rowan", "Wren", "Fable",
    "Orion", "Indigo", "Clover", "Atlas", "Lumen", "Basil",
];

const FILLER: [&str; 12] = [
    "sounds", "good", "see", "you", "later", "thanks", "for", "the", "update", "nice", "work",
    "today",
];

pub struct TextPolicy {
    keep: BTreeSet<String>,
    official: BTreeSet<String>,
    shapes: BTreeSet<String>,
    interface: Vec<u8>,
    known: HashMap<String, bool>,
}

fn letters_only(text: &str) -> String {
    text.chars()
        .filter(|character| {
            character.is_alphanumeric() || character.is_ascii() || character.is_whitespace()
        })
        .collect()
}

fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

fn is_url(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

fn shape(text: &str) -> String {
    let mut shape = String::with_capacity(text.len());
    let mut depth = 0usize;

    for character in text.trim().chars() {
        let hidden = depth > 0 || character == '{' || character.is_ascii_digit();

        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }

        if !hidden {
            shape.push(character);
        } else if !shape.ends_with(NUMBER) {
            shape.push(NUMBER);
        }
    }

    shape
}

fn counts_only(text: &str) -> bool {
    text.split(|character: char| !character.is_alphabetic())
        .filter(|word| !word.is_empty())
        .all(|word| COUNTED.contains(&word.to_lowercase().as_str()))
}

impl TextPolicy {
    pub fn new(keep: &BTreeSet<String>, interface: Vec<u8>) -> Self {
        Self {
            keep: keep.iter().map(|text| letters_only(text)).collect(),
            official: BTreeSet::new(),
            shapes: BTreeSet::new(),
            interface,
            known: HashMap::new(),
        }
    }

    pub fn with_official(mut self, official: impl IntoIterator<Item = String>) -> Self {
        self.official = official.into_iter().collect();
        self.shapes = self.official.iter().map(|text| shape(text)).collect();
        self
    }

    fn in_interface(&mut self, text: &str) -> bool {
        if let Some(found) = self.known.get(text) {
            return *found;
        }

        let found = memmem::find(&self.interface, text.as_bytes()).is_some();
        self.known.insert(text.to_owned(), found);
        found
    }

    pub fn allowed(&mut self, text: &str) -> bool {
        self.allowed_whole(text)
            || (text.contains(LABEL_JOINT)
                && text.split(LABEL_JOINT).all(|part| self.allowed_whole(part)))
    }

    fn allowed_whole(&mut self, text: &str) -> bool {
        if self.official.contains(text.trim()) {
            return true;
        }

        let letters_only = letters_only(text);
        let trimmed = letters_only.trim();

        if self.keep.contains(trimmed) || FAKE_NAMES.contains(&trimmed) || !has_letters(trimmed) {
            return true;
        }

        if self.keep.iter().any(|kept| {
            kept.len() >= MIN_KEPT_PREFIX && !is_url(kept) && trimmed.starts_with(kept.as_str())
        }) {
            return true;
        }

        if is_url(trimmed) {
            return self
                .keep
                .iter()
                .any(|kept| is_url(kept) && trimmed.starts_with(kept.as_str()));
        }

        let has_digits = trimmed.chars().any(|character| character.is_ascii_digit());

        if has_digits
            && trimmed
                .chars()
                .filter(|character| character.is_alphabetic())
                .count()
                <= MAX_UNIT_LETTERS
        {
            return true;
        }

        if trimmed.contains(' ') && has_digits {
            return counts_only(trimmed) || self.shapes.contains(&shape(trimmed));
        }

        trimmed.len() >= MIN_BINARY_MATCH && self.in_interface(trimmed)
    }
}

fn filler(length: usize, seed: usize) -> String {
    let mut words = Vec::new();
    let mut size = 0;
    let mut index = seed;

    while size < length.max(3) {
        let word = FILLER[index % FILLER.len()];
        size += word.len() + 1;
        words.push(word);
        index += 1;
    }

    words.join(" ")
}

fn fake(original: &str, index: usize) -> String {
    let trimmed = original.trim();

    if is_url(trimmed) {
        return "https://example.com/".to_owned();
    }

    let sentence = trimmed.contains([':', '.', '?', '!', '\n']);

    let fake = if trimmed.chars().count() <= MAX_NAME_LENGTH && !sentence {
        FAKE_NAMES[index % FAKE_NAMES.len()].to_owned()
    } else {
        filler(trimmed.len(), index)
    };

    let leading = &original[..original.len() - original.trim_start().len()];
    let trailing = &original[original.trim_end().len()..];
    format!("{leading}{fake}{trailing}")
}

fn whole_word(text: &str, start: usize, end: usize) -> bool {
    let joins = |edge: Option<char>| edge.is_some_and(|edge| edge.is_ascii_alphanumeric());
    let word = &text[start..end];
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();

    !(joins(before) && joins(word.chars().next())
        || joins(after) && joins(word.chars().next_back()))
}

pub fn finds_word(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(start, found)| whole_word(text, start, start + found.len()))
}

fn replace_words(text: &str, private: &str, public: &str) -> String {
    let mut replaced = String::with_capacity(text.len());
    let mut copied = 0;

    for (start, found) in text.match_indices(private) {
        if whole_word(text, start, start + found.len()) {
            replaced.push_str(&text[copied..start]);
            replaced.push_str(public);
            copied = start + found.len();
        }
    }

    replaced.push_str(&text[copied..]);
    replaced
}

pub struct Pieces {
    own: BTreeSet<String>,
    exact: BTreeMap<String, String>,
    ordered: Vec<(String, String)>,
}

impl Pieces {
    pub fn new(private: BTreeSet<String>, own: BTreeSet<String>) -> Self {
        let exact: BTreeMap<String, String> = private
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                let replacement = fake(&text, index);
                (text, replacement)
            })
            .filter(|(private, public)| private.trim() != public.trim())
            .collect();
        let mut ordered: Vec<(String, String)> = exact
            .iter()
            .map(|(private, public)| (private.trim().to_owned(), public.trim().to_owned()))
            .filter(|(private, _)| private.chars().count() >= MIN_SUBSTRING_PIECE)
            .collect();
        ordered.sort_by_key(|(private, _)| std::cmp::Reverse(private.len()));
        Self {
            own,
            exact,
            ordered,
        }
    }

    pub fn apply(&self, key: &str, text: &str) -> String {
        if !DISPLAY_KEYS.contains(&key) || self.own.contains(text) {
            return text.to_owned();
        }

        if let Some(replacement) = self.exact.get(text) {
            return replacement.clone();
        }

        let mut replaced = text.to_owned();

        for (private, public) in &self.ordered {
            replaced = replace_words(&replaced, private, public);
        }

        replaced
    }

    pub fn owns(&self, text: &str) -> bool {
        self.own.contains(text)
    }

    pub fn replacements(&self) -> impl Iterator<Item = (&String, &String)> {
        self.exact.iter()
    }

    pub fn originals(&self) -> impl Iterator<Item = &String> {
        self.ordered.iter().map(|(private, _)| private)
    }
}
