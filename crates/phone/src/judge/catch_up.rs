use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use super::heights::{Chat, Row, chat_of};
use super::movement::{Maker, maker_of};

/// How many unread messages the comparison is about.
pub const MESSAGES: usize = 100;

/// The part of the chat that one swipe moves, so that a line or two stay in view to read on from.
const SWIPE: f64 = 0.8;

const SAME_HEIGHT: f64 = 0.5;

const LINES: [&str; 14] = [
    "morning!",
    "did anyone get the new build running? mine stops right after the logo",
    "yeah",
    "same here, but it worked after I cleared the cache and started it again. Took a good minute though, so don't lose patience with it",
    "lol",
    "ok that did it, thanks",
    "who is up for the raid tonight? we still need two healers and somebody who knows the last boss",
    "me",
    "I can heal but only until eleven, I have to be up early tomorrow",
    "works for me 👍",
    "can we move it to nine? I'm still on the train and the connection here is terrible, I would drop out every five minutes",
    "nine is fine",
    "I wrote down what we need to bring:\n- potions\n- the blue keys\n- food for two hours",
    "see you there",
];

const SPEAKERS: [usize; 9] = [0, 1, 1, 2, 0, 0, 3, 1, 4];

/// What catching up on the unread messages costs with the addons and without them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CatchUp {
    pub messages: usize,
    pub swipes: usize,
    pub swipes_before: usize,
    /// How many messages fit on one screen.
    pub shown: f64,
    pub shown_before: f64,
    pub taller: Vec<Taller>,
}

/// What one place in an addon's code adds to the messages.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Taller {
    pub addon: String,
    pub call: String,
    /// Where in the addon's main file the element is made, in bytes.
    pub offset: Option<usize>,
    pub messages: usize,
    /// How many points taller each of those messages is, on average.
    pub points: f64,
    pub nodes: Vec<i64>,
}

/// Who writes each unread message, as a place among `people`, and what it says.
pub fn unread(people: usize) -> Vec<(usize, &'static str)> {
    (0..MESSAGES)
        .filter(|_| people > 0)
        .map(|index| {
            (
                SPEAKERS[index % SPEAKERS.len()] % people,
                LINES[index % LINES.len()],
            )
        })
        .collect()
}

fn swipes(chat: &Chat) -> usize {
    ((chat.length - chat.view).max(0.0) / (chat.view * SWIPE)).ceil() as usize
}

fn shown(chat: &Chat, messages: usize) -> f64 {
    chat.view * messages as f64 / chat.length
}

fn is_message(key: &str) -> bool {
    key.bytes().all(|digit| digit.is_ascii_digit())
}

fn heights(chat: &Chat) -> HashMap<&str, f64> {
    chat.rows
        .iter()
        .filter_map(|Row { key, height }| Some((key.as_deref()?, *height)))
        .filter(|(key, _)| is_message(key))
        .collect()
}

fn rows_by_key<'a>(node: &'a Value, found: &mut HashMap<&'a str, &'a Value>) {
    if let Some(key) = node["props"]["key"].as_str() {
        found.insert(key, node);
    }

    for child in node["children"].as_array().into_iter().flatten() {
        rows_by_key(child, found);
    }
}

fn first_made(node: &Value) -> Option<(i64, Maker)> {
    let id = node["id"].as_i64()?;

    maker_of(id).map(|maker| (id, maker)).or_else(|| {
        node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(first_made)
    })
}

fn blame(screen: &Value, with: &Chat, without: &Chat) -> Vec<Taller> {
    let before = heights(without);
    let mut rows = HashMap::new();
    rows_by_key(screen, &mut rows);
    let mut found: Vec<Taller> = Vec::new();

    for (key, height) in heights(with) {
        let added = before.get(key).map_or(0.0, |before| height - before);

        let Some((node, maker)) = rows
            .get(key)
            .filter(|_| added > SAME_HEIGHT)
            .and_then(|row| first_made(row))
        else {
            continue;
        };

        match found.iter_mut().find(|taller| {
            taller.addon == maker.addon
                && taller.call == maker.call
                && taller.offset == maker.offset
        }) {
            Some(taller) => {
                taller.messages += 1;
                taller.points += added;
                taller.nodes.push(node);
            }
            None => found.push(Taller {
                addon: maker.addon,
                call: maker.call,
                offset: maker.offset,
                messages: 1,
                points: added,
                nodes: vec![node],
            }),
        }
    }

    found.sort_by(|left, right| right.points.total_cmp(&left.points));

    for taller in &mut found {
        taller.points /= taller.messages as f64;
        taller.nodes.sort_unstable();
    }

    found
}

/// Compares how far a person has to swipe through the chat on `screen` and on the same one without addons.
pub fn compare(screen: &Value, plain: &Value, width: f64, height: f64) -> Option<CatchUp> {
    let with = chat_of(screen, width, height)?;
    let without = chat_of(plain, width, height)?;
    let messages = heights(&without).len();

    Some(CatchUp {
        messages,
        swipes: swipes(&with),
        swipes_before: swipes(&without),
        shown: shown(&with, messages),
        shown_before: shown(&without, messages),
        taller: blame(screen, &with, &without),
    })
}
