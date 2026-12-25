//! The simulated phone's keyboard: its keys, what a press does to a field, and its suggestions.

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

const SUGGESTION_BAR: u32 = 44;
const IOS_HEIGHT: u32 = 336;
const ANDROID_HEIGHT: u32 = 316;
const OFFERED_GUESSES: usize = 2;
const SENTENCE_ENDS: [char; 3] = ['.', '!', '?'];

const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const IOS_NUMBERS: [&str; 3] = ["1234567890", "-/:;()$&@\"", ".,?!'"];
const ANDROID_NUMBERS: [&str; 3] = ["1234567890", "@#$_&-+()/", "*\"':;!?"];

const WORDS: &str = "the to and you that it is for this with what have just but not are was can like know do so if they get how about when think there would one good all yeah thanks thank time going want really right now here people server channel message discord plugin please maybe sure today tomorrow tonight though through thought which where why who will work working works well were what's without hello hey help having got great game gonna later last let lol look love make more much need new nice night okay only other over play probably said same see send should some something still stuff test testing than then them these thing things try update very wait way week weekend your you're awesome actually again";

const CORRECTIONS: [(&str, &str); 19] = [
    ("teh", "the"),
    ("dont", "don't"),
    ("cant", "can't"),
    ("wont", "won't"),
    ("im", "I'm"),
    ("ive", "I've"),
    ("i", "I"),
    ("youre", "you're"),
    ("thats", "that's"),
    ("whats", "what's"),
    ("doesnt", "doesn't"),
    ("didnt", "didn't"),
    ("isnt", "isn't"),
    ("recieve", "receive"),
    ("definately", "definitely"),
    ("seperate", "separate"),
    ("untill", "until"),
    ("wierd", "weird"),
    ("thier", "their"),
];

const EMOJI: &str = "😂 ❤️ 🤣 👍 😭 🙏 😘 🥰 😍 😊 🎉 😁 💕 🥺 😅 🔥 ☺️ 🤦 ♥️ 🤷 🙄 😆 🤗 😉 🎂 🤔 👏 🙂 😳 🥳 😎 👌 💜 😔 💪 ✨ 💖 👀 😋 😏 😢 👉 💗 😩 💯 🌹 💞 🎈";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Ios,
    Android,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct KeyboardRequest {
    pub platform: Platform,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyKind {
    Char,
    Shift,
    Delete,
    Space,
    Return,
    Layer,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Key {
    pub kind: KeyKind,
    pub label: String,
    pub value: String,
    pub width: f64,
}

#[derive(Debug, Serialize)]
pub struct Layers {
    pub letters: Vec<Vec<Key>>,
    pub numbers: Vec<Vec<Key>>,
    pub emoji: Vec<Vec<Key>>,
}

/// A platform's keyboard. Heights are in points, the home indicator or navigation bar included.
#[derive(Debug, Serialize)]
pub struct Keyboard {
    pub height: u32,
    pub suggestion_bar: u32,
    pub layers: Layers,
    pub emoji: Vec<&'static str>,
}

fn special(kind: KeyKind, label: &str, width: f64, value: &str) -> Key {
    Key {
        kind,
        label: label.to_owned(),
        value: value.to_owned(),
        width,
    }
}

fn plain(value: &str) -> Key {
    special(KeyKind::Char, value, 1.0, value)
}

fn letters_key() -> Key {
    special(KeyKind::Layer, "ABC", 1.4, "letters")
}

fn delete_key() -> Key {
    special(KeyKind::Delete, "⌫", 1.4, "")
}

fn bottom_row(platform: Platform, switcher: Key) -> Vec<Key> {
    let emoji = special(KeyKind::Layer, "☺", 1.2, "emoji");

    match platform {
        Platform::Ios => vec![
            switcher,
            emoji,
            special(KeyKind::Space, "space", 5.0, ""),
            special(KeyKind::Return, "return", 2.0, ""),
        ],
        Platform::Android => vec![
            switcher,
            plain(","),
            emoji,
            special(KeyKind::Space, "", 4.0, ""),
            plain("."),
            special(KeyKind::Return, "↵", 2.0, ""),
        ],
    }
}

fn layer(platform: Platform, keys: [&str; 3], shift: Key, switcher: Key) -> Vec<Vec<Key>> {
    let [first, second, third] = keys.map(|row| row.graphemes(true).map(plain).collect::<Vec<_>>());
    let last = std::iter::once(shift)
        .chain(third)
        .chain([delete_key()])
        .collect();

    vec![first, second, last, bottom_row(platform, switcher)]
}

pub fn keyboard(platform: Platform) -> Keyboard {
    let is_ios = platform == Platform::Ios;
    let to_numbers = if is_ios { "123" } else { "?123" };

    Keyboard {
        height: if is_ios { IOS_HEIGHT } else { ANDROID_HEIGHT },
        suggestion_bar: SUGGESTION_BAR,
        layers: Layers {
            letters: layer(
                platform,
                LETTERS,
                special(KeyKind::Shift, "⇧", 1.4, ""),
                special(KeyKind::Layer, to_numbers, 1.4, "numbers"),
            ),
            numbers: layer(
                platform,
                if is_ios { IOS_NUMBERS } else { ANDROID_NUMBERS },
                special(KeyKind::Layer, "#+=", 1.4, "letters"),
                letters_key(),
            ),
            emoji: vec![vec![
                letters_key(),
                special(KeyKind::Space, "space", 5.0, ""),
                delete_key(),
            ]],
        },
        emoji: EMOJI.split(' ').collect(),
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pressing {
    /// Types the text, correcting the word it finishes.
    Type,
    /// Deletes the selection, or the character before the caret.
    Delete,
    /// Corrects the word before the caret.
    Finish,
    /// Puts the picked word in place of the one before the caret.
    Pick,
}

/// A key press in a field. Places in the text count UTF-16 units, as the browser does.
#[derive(Debug, Deserialize)]
pub struct Press {
    pub does: Pressing,
    #[serde(default)]
    pub text: String,
    pub value: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Edited {
    pub value: String,
    pub caret: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub label: String,
    pub word: String,
    pub best: bool,
}

/// What the text before the caret makes the keyboard show.
#[derive(Debug, Serialize)]
pub struct Hints {
    pub suggestions: Vec<Suggestion>,
    pub starts_sentence: bool,
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_at(text: &str, unit: usize) -> usize {
    let mut passed = 0;

    for (place, letter) in text.char_indices() {
        if passed >= unit {
            return place;
        }

        passed += letter.len_utf16();
    }

    text.len()
}

fn joined(before: &str, typed: &str, after: &str) -> Edited {
    Edited {
        value: format!("{before}{typed}{after}"),
        caret: units(before) + units(typed),
    }
}

fn word_before(before: &str) -> &str {
    let rest = before.trim_end_matches(|letter: char| letter.is_alphabetic() || letter == '\'');

    &before[rest.len()..]
}

fn match_case(word: &str, typed: &str) -> String {
    let mut letters = word.chars();

    match (typed.chars().next(), letters.next()) {
        (Some(first), Some(letter)) if !first.is_lowercase() => {
            letter.to_uppercase().chain(letters).collect()
        }
        _ => word.to_owned(),
    }
}

fn corrected(word: &str) -> Option<String> {
    let lower = word.to_lowercase();

    CORRECTIONS
        .iter()
        .find(|(typo, fix)| *typo == lower && *fix != word)
        .map(|(_, fix)| match_case(fix, word))
}

fn autocorrected(before: &str) -> String {
    let word = word_before(before);
    let kept = &before[..before.len() - word.len()];

    corrected(word).map_or_else(|| before.to_owned(), |fix| format!("{kept}{fix}"))
}

fn finishes_word(text: &str) -> bool {
    let mut letters = text.chars();

    matches!(
        (letters.next(), letters.next()),
        (Some(letter), None) if letter.is_whitespace() || ".,!?;:".contains(letter)
    )
}

pub fn press(press: &Press) -> Edited {
    let start = byte_at(&press.value, press.start);
    let end = byte_at(&press.value, press.end).max(start);
    let (before, after) = (&press.value[..start], &press.value[end..]);

    match press.does {
        Pressing::Type if start == end && finishes_word(&press.text) => {
            joined(&autocorrected(before), &press.text, after)
        }
        Pressing::Type => joined(before, &press.text, after),
        Pressing::Delete if start != end => joined(before, "", after),
        Pressing::Delete => {
            let last = before.graphemes(true).next_back().map_or(0, str::len);
            joined(&before[..before.len() - last], "", after)
        }
        Pressing::Finish => joined(&autocorrected(before), "", &press.value[start..]),
        Pressing::Pick => {
            let kept = &before[..before.len() - word_before(before).len()];
            joined(kept, &format!("{} ", press.text), &press.value[start..])
        }
    }
}

fn starters(before: &str) -> Vec<Suggestion> {
    let is_start = before.trim().is_empty() || before.trim_end().ends_with(SENTENCE_ENDS);
    let words = if is_start {
        ["I", "The", "I'm"]
    } else {
        ["I", "the", "and"]
    };

    words
        .iter()
        .enumerate()
        .map(|(index, word)| Suggestion {
            label: (*word).to_owned(),
            word: (*word).to_owned(),
            best: index == 1,
        })
        .collect()
}

fn suggestions(before: &str) -> Vec<Suggestion> {
    let typed = word_before(before);

    if typed.is_empty() {
        return starters(before);
    }

    let lower = typed.to_lowercase();
    let mut guesses: Vec<String> = corrected(typed).into_iter().collect();

    for word in WORDS.split(' ') {
        if guesses.len() >= OFFERED_GUESSES {
            break;
        }

        let guess = match_case(word, typed);

        if word.starts_with(&lower) && word != lower && !guesses.contains(&guess) {
            guesses.push(guess);
        }
    }

    let as_typed = Suggestion {
        label: format!("“{typed}”"),
        word: typed.to_owned(),
        best: guesses.is_empty(),
    };

    std::iter::once(as_typed)
        .chain(
            guesses
                .into_iter()
                .enumerate()
                .map(|(index, word)| Suggestion {
                    label: word.clone(),
                    word,
                    best: index == 0,
                }),
        )
        .collect()
}

pub fn hints(before: &str) -> Hints {
    let ended = before.trim_end();

    Hints {
        suggestions: suggestions(before),
        starts_sentence: ended.is_empty()
            || (ended.len() < before.len() && ended.ends_with(SENTENCE_ENDS)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Edited, KeyKind, Platform, Press, Pressing, hints, keyboard, press};

    fn pressed(does: Pressing, value: &str, start: usize, end: usize, text: &str) -> Edited {
        press(&Press {
            does,
            text: text.to_owned(),
            value: value.to_owned(),
            start,
            end,
        })
    }

    fn edited(value: &str, caret: usize) -> Edited {
        Edited {
            value: value.to_owned(),
            caret,
        }
    }

    #[test]
    fn lays_out_each_platform_like_its_own_keyboard() {
        let ios = keyboard(Platform::Ios);
        let android = keyboard(Platform::Android);
        let labels = |row: &[super::Key]| {
            row.iter()
                .map(|key| key.label.clone())
                .collect::<Vec<_>>()
                .join(" ")
        };

        assert_eq!(labels(&ios.layers.letters[0]), "q w e r t y u i o p");
        assert_eq!(labels(&ios.layers.letters[3]), "123 ☺ space return");
        assert_eq!(labels(&android.layers.letters[3]), "?123 , ☺  . ↵");
        assert_eq!(labels(&android.layers.numbers[1]), "@ # $ _ & - + ( ) /");
        assert_eq!(ios.layers.letters[2][0].kind, KeyKind::Shift);
        assert!(ios.height > android.height);
        assert_eq!(ios.emoji.len(), 48);
    }

    #[test]
    fn types_deletes_whole_emoji_and_corrects_finished_words() {
        assert_eq!(
            pressed(Pressing::Type, "helo", 2, 2, "l"),
            edited("hello", 3)
        );
        assert_eq!(
            pressed(Pressing::Delete, "hi 👍🏽", 7, 7, ""),
            edited("hi ", 3)
        );
        assert_eq!(pressed(Pressing::Delete, "abc", 0, 2, ""), edited("c", 0));
        assert_eq!(
            pressed(Pressing::Type, "i think teh", 11, 11, " "),
            edited("i think the ", 12)
        );
        assert_eq!(
            pressed(Pressing::Finish, "Dont", 4, 4, ""),
            edited("Don't", 5)
        );
        assert_eq!(
            pressed(Pressing::Finish, "fine", 4, 4, ""),
            edited("fine", 4)
        );
        assert_eq!(
            pressed(Pressing::Type, "👍 ab", 3, 5, "é"),
            edited("👍 é", 4)
        );
    }

    #[test]
    fn suggests_the_typed_word_then_completions_and_picks_one() {
        let offered = |before: &str| {
            hints(before)
                .suggestions
                .into_iter()
                .map(|offer| (offer.label, offer.best))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            offered("see you tom"),
            [("“tom”".to_owned(), false), ("tomorrow".to_owned(), true)]
        );
        assert_eq!(offered("Dont")[1], ("Don't".to_owned(), true));
        assert_eq!(offered("")[1], ("The".to_owned(), true));
        assert_eq!(
            pressed(Pressing::Pick, "see you tom", 11, 11, "tomorrow"),
            edited("see you tomorrow ", 17)
        );
        assert!(hints("done. ").starts_sentence);
        assert!(!hints("not yet ").starts_sentence);
        assert!(!hints("done.").starts_sentence);
    }
}
