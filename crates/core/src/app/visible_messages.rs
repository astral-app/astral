//! Which messages are on screen in the open chat, from what Phoenix tells its own list while it scrolls.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::lua::enums::Event;
use crate::lua::host::events;
use crate::support::executor;
use crate::wire::children::node_record;
use crate::wire::message_menu::astral_wire_message_for_row;
use crate::wire::view_events;

const CHAT_LIST: &str = "chat.timeline:";
const LANE: &str = "visible messages";
const BETWEEN_WHILE_MOVING: Duration = Duration::from_millis(250);

const MOST_LISTS: usize = 8;

static STATE: Mutex<State> = Mutex::new(State {
    lists: BTreeMap::new(),
    told: None,
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visible {
    pub channel: String,
    pub messages: Vec<u64>,
    pub at_end: bool,
    pub moving: bool,
}

struct Told {
    visible: Visible,
    at: Instant,
}

struct State {
    /// What each chat list Phoenix still keeps showed last.
    lists: BTreeMap<i32, Visible>,
    told: Option<Told>,
}

impl State {
    /// Whether addons should hear of `now`: at once when the chat rests, now and then while it moves.
    fn is_news(&self, now: &Visible, at: Instant) -> bool {
        self.told.as_ref().is_none_or(|told| {
            told.visible != *now
                && (!now.moving || at.duration_since(told.at) >= BETWEEN_WHILE_MOVING)
        })
    }

    fn note(&mut self, visible: Visible, at: Instant) -> Option<Visible> {
        if !self.is_news(&visible, at) {
            return None;
        }

        self.told = Some(Told {
            visible: visible.clone(),
            at,
        });

        Some(visible)
    }

    fn keep(&mut self, list: i32, visible: Visible) {
        self.lists
            .retain(|other, kept| *other == list || kept.channel != visible.channel);
        self.lists.insert(list, visible);

        while self.lists.len() > MOST_LISTS {
            self.lists.pop_first();
        }
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The rows Phoenix's list calls visible. `end` is the first row past them.
pub fn read(channel: &str, range: &Value, message_at: impl Fn(i64) -> u64) -> Option<Visible> {
    let (start, end) = (range["start"].as_i64()?, range["end"].as_i64()?);

    Some(Visible {
        channel: channel.to_owned(),
        messages: (start..end)
            .map(message_at)
            .filter(|message| *message != 0)
            .collect(),
        at_end: range["atEnd"] == true,
        moving: range["scrolling"] == true,
    })
}

pub fn moved(list: i32, payload: &[u8], names: &[(String, u16)]) {
    if !events::subscribed(Event::MessagesVisible) {
        return;
    }

    let Some(record) = node_record(list) else {
        return;
    };

    let Some(channel) = record
        .identifier
        .strip_prefix(CHAT_LIST)
        .and_then(|place| place.rsplit(':').next())
    else {
        return;
    };

    let range = view_events::payload(payload, names).arguments;

    let Some(visible) = read(channel, &range, |row| {
        astral_wire_message_for_row(list, row)
    }) else {
        return;
    };

    let news = {
        let mut state = state();
        state.keep(list, visible.clone());
        state.note(visible, Instant::now())
    };

    tell(news);
}

/// The list came to rest, which Phoenix does not always say in its last report of the rows.
pub fn settled(list: i32) {
    let news = {
        let mut state = state();

        let Some(kept) = state.lists.get_mut(&list) else {
            return;
        };

        kept.moving = false;
        let visible = kept.clone();
        state.note(visible, Instant::now())
    };

    tell(news);
}

/// What a simulated phone shows of the open chat, at rest.
pub fn shown(channel: &str, messages: Vec<u64>, at_end: bool) {
    if !events::subscribed(Event::MessagesVisible) {
        return;
    }

    let news = state().note(
        Visible {
            channel: channel.to_owned(),
            messages,
            at_end,
            moving: false,
        },
        Instant::now(),
    );
    tell(news);
}

/// A chat is open now. One that Phoenix kept says nothing by itself when it is shown again.
pub fn channel_opened(channel: u64) {
    let news = {
        let mut state = state();
        let channel = channel.to_string();

        let Some(visible) = state
            .lists
            .values()
            .find(|visible| visible.channel == channel)
            .cloned()
        else {
            return;
        };

        state.note(visible, Instant::now())
    };

    tell(news);
}

fn tell(news: Option<Visible>) {
    let Some(visible) = news else {
        return;
    };

    executor::spawn_in_order(LANE.to_owned(), move || {
        let messages: Vec<String> = visible.messages.iter().map(u64::to_string).collect();

        events::emit_payload(
            Event::MessagesVisible,
            &json!({
                "channel_id": visible.channel,
                "messages": messages,
                "at_end": visible.at_end,
                "moving": visible.moving,
            }),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(messages: &[u64], moving: bool) -> Visible {
        Visible {
            channel: "7".to_owned(),
            messages: messages.to_vec(),
            at_end: false,
            moving,
        }
    }

    #[test]
    fn rows_without_a_message_are_left_out() {
        let range = json!({ "start": 22, "end": 26, "atEnd": true, "scrolling": false });
        let message_at = |row| if row == 24 { 0 } else { row as u64 * 100 };

        assert_eq!(
            read("7", &range, message_at),
            Some(Visible {
                at_end: true,
                ..seen(&[2200, 2300, 2500], false)
            })
        );
        assert_eq!(read("7", &json!({ "start": 22 }), message_at), None);
    }

    #[test]
    fn a_moving_chat_is_told_now_and_then_and_a_resting_one_at_once() {
        let mut state = State {
            lists: BTreeMap::new(),
            told: None,
        };
        let start = Instant::now();
        let soon = start + Duration::from_millis(10);
        let later = start + BETWEEN_WHILE_MOVING;

        assert!(state.note(seen(&[1, 2], true), start).is_some());
        assert!(state.note(seen(&[2, 3], true), soon).is_none());
        assert!(state.note(seen(&[1, 2], true), later).is_none());
        assert!(state.note(seen(&[1, 2], false), soon).is_some());
        assert!(state.note(seen(&[1, 2], false), later).is_none());
        assert!(
            state
                .note(seen(&[2, 3], true), later + later.duration_since(start))
                .is_some()
        );
    }

    #[test]
    fn only_the_newest_list_of_a_channel_is_kept() {
        let mut state = State {
            lists: BTreeMap::new(),
            told: None,
        };

        state.keep(9, seen(&[1], false));
        state.keep(3, seen(&[2], false));
        assert_eq!(state.lists.keys().copied().collect::<Vec<_>>(), [3]);

        for list in 10..30 {
            state.keep(
                list,
                Visible {
                    channel: list.to_string(),
                    ..seen(&[1], false)
                },
            );
        }

        assert_eq!(state.lists.len(), MOST_LISTS);
        assert!(state.lists.contains_key(&29));
    }
}
