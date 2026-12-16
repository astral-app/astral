use std::collections::{BTreeMap, BTreeSet, HashMap};

use memchr::memmem;

pub const PIECE_KEYS: [&str; 5] = [
    "text",
    "spans.text",
    "spans.linkName",
    "accessibilityText",
    "accessibilityLabel",
];

pub const DISPLAY_KEYS: [&str; 13] = [
    "text",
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
];

const MIN_BINARY_MATCH: usize = 6;
const MIN_KEPT_PREFIX: usize = 12;
const MAX_UNIT_LETTERS: usize = 3;
const MIN_WORD: usize = 4;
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
    interface: Vec<u8>,
    known: HashMap<String, bool>,
}

fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

fn is_url(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

impl TextPolicy {
    pub fn new(keep: BTreeSet<String>, interface: Vec<u8>) -> Self {
        Self {
            keep,
            interface,
            known: HashMap::new(),
        }
    }

    fn in_interface(&mut self, text: &str) -> bool {
        if let Some(found) = self.known.get(text) {
            return *found;
        }

        let found = memmem::find(&self.interface, text.as_bytes()).is_some();
        self.known.insert(text.to_owned(), found);
        found
    }

    fn words_in_interface(&mut self, text: &str) -> bool {
        text.split(|character: char| !character.is_alphabetic())
            .filter(|word| word.chars().count() >= MIN_WORD)
            .all(|word| self.in_interface(word))
    }

    pub fn allowed(&mut self, text: &str) -> bool {
        let letters_only: String = text
            .chars()
            .filter(|character| {
                character.is_alphanumeric() || character.is_ascii() || character.is_whitespace()
            })
            .collect();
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
            return self.words_in_interface(trimmed);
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

pub struct Pieces {
    exact: BTreeMap<String, String>,
    ordered: Vec<(String, String)>,
}

impl Pieces {
    pub fn new(private: BTreeSet<String>) -> Self {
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
        Self { exact, ordered }
    }

    pub fn apply(&self, key: &str, text: &str) -> String {
        if !DISPLAY_KEYS.contains(&key) {
            return text.to_owned();
        }

        if let Some(replacement) = self.exact.get(text) {
            return replacement.clone();
        }

        let mut replaced = text.to_owned();

        for (private, public) in &self.ordered {
            replaced = replaced.replace(private.as_str(), public);
        }

        replaced
    }

    pub fn replacements(&self) -> impl Iterator<Item = (&String, &String)> {
        self.exact.iter()
    }

    pub fn originals(&self) -> impl Iterator<Item = &String> {
        self.ordered.iter().map(|(private, _)| private)
    }
}
