//! Which channel a thread or forum post belongs to, learned before Discord stores it.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;

use super::events::EventKind;

const MOST_THREADS: usize = 4096;
const THREAD_FIELD: &[u8] = b"\"thread\"";
const THREADS_FIELD: &[u8] = b"\"threads\"";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Home {
    parent: u64,
    guild: u64,
}

static HOMES: Mutex<BTreeMap<u64, Home>> = Mutex::new(BTreeMap::new());

#[derive(Default, Deserialize)]
#[serde(default)]
struct Thread {
    id: String,
    parent_id: Option<String>,
    guild_id: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Threads {
    id: Option<String>,
    guild_id: Option<String>,
    #[serde(rename = "threads")]
    list: Vec<Thread>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Message {
    guild_id: Option<String>,
    thread: Option<Thread>,
}

fn homes() -> MutexGuard<'static, BTreeMap<u64, Home>> {
    HOMES.lock().unwrap_or_else(PoisonError::into_inner)
}

fn number(id: Option<&str>) -> u64 {
    id.and_then(|id| id.parse().ok()).unwrap_or(0)
}

fn learn(thread: &Thread, guild: Option<&str>) {
    let id = number(Some(&thread.id));
    let parent = number(thread.parent_id.as_deref());

    if id == 0 || parent == 0 {
        return;
    }

    let guild = number(thread.guild_id.as_deref().or(guild));
    let mut homes = homes();
    let known = homes.get(&id).map_or(0, |home| home.guild);
    let guild = if guild == 0 { known } else { guild };
    homes.insert(id, Home { parent, guild });

    if homes.len() > MOST_THREADS {
        homes.pop_first();
    }
}

fn learn_all(threads: &Threads) {
    let guild = threads.guild_id.as_deref().or(threads.id.as_deref());

    for thread in &threads.list {
        learn(thread, guild);
    }
}

fn field<T: serde::de::DeserializeOwned>(message: &[u8], path: &[&str]) -> Option<T> {
    let raw = sonic_rs::get(message, path).ok()?;
    serde_json::from_str(raw.as_raw_str()).ok()
}

/// Follows Discord's events even while no plugin is limited to a place, so that one limited later
/// knows the threads.
pub(super) fn observe_gateway(message: &[u8], kind: &EventKind) {
    let EventKind::Named(kind) = kind else {
        return;
    };

    let has = |name: &[u8]| crate::support::bytes::contains(message, name);

    match kind.as_str() {
        "THREAD_CREATE" | "THREAD_UPDATE" => {
            if let Some(thread) = field(message, &["d"]) {
                learn(&thread, None);
            }
        }
        "THREAD_LIST_SYNC" | "GUILD_CREATE" | "INITIAL_GUILD" if has(THREADS_FIELD) => {
            if let Some(threads) = field(message, &["d"]) {
                learn_all(&threads);
            }
        }
        "READY" if has(THREADS_FIELD) => {
            let guilds: Vec<Threads> = field(message, &["d", "guilds"]).unwrap_or_default();
            guilds.iter().for_each(learn_all);
        }
        "MESSAGE_CREATE" | "MESSAGE_UPDATE" if has(THREAD_FIELD) => {
            if let Some(message) = field(message, &["d"]) {
                learn_message(&message);
            }
        }
        _ => {}
    }
}

fn learn_message(message: &Message) {
    if let Some(thread) = &message.thread {
        learn(thread, message.guild_id.as_deref());
    }
}

/// Learns the threads opened from the messages of a channel's history.
pub(super) fn observe_history(body: &[u8]) {
    if !crate::support::bytes::contains(body, THREAD_FIELD) {
        return;
    }

    let messages: Vec<Message> = serde_json::from_slice(body).unwrap_or_default();
    messages.iter().for_each(learn_message);
}

fn home(channel: &str) -> Option<Home> {
    homes().get(&channel.parse().ok()?).copied()
}

pub(super) fn guild_of(channel: &str) -> Option<String> {
    home(channel)
        .filter(|home| home.guild != 0)
        .map(|home| home.guild.to_string())
}

/// The channel a thread or forum post was opened in. For other channels this is their category.
pub fn parent_of(channel: &str) -> Option<String> {
    home(channel)
        .map(|home| home.parent.to_string())
        .or_else(|| crate::discord::cache::channel_parent(channel))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn see(kind: &str, message: &str) {
        observe_gateway(message.as_bytes(), &EventKind::Named(kind.to_owned()));
    }

    fn place(thread: &str) -> (Option<String>, Option<String>) {
        (
            home(thread).map(|home| home.parent.to_string()),
            guild_of(thread),
        )
    }

    fn known(parent: &str, guild: &str) -> (Option<String>, Option<String>) {
        (Some(parent.to_owned()), Some(guild.to_owned()))
    }

    #[test]
    fn threads_are_learned_from_every_event_that_names_them() {
        see(
            "THREAD_CREATE",
            r#"{"t":"THREAD_CREATE","d":{"id":"31","parent_id":"20","guild_id":"10","type":11}}"#,
        );
        see(
            "THREAD_LIST_SYNC",
            r#"{"t":"THREAD_LIST_SYNC","d":{"guild_id":"10","threads":[{"id":"32","parent_id":"20"},{"id":"bad"}]}}"#,
        );
        see(
            "READY",
            r#"{"t":"READY","d":{"guilds":[{"id":"10","threads":[{"id":"33","parent_id":"21"}]},{"id":"11"}]}}"#,
        );
        see(
            "MESSAGE_UPDATE",
            r#"{"t":"MESSAGE_UPDATE","d":{"id":"34","guild_id":"10","thread":{"id":"34","parent_id":"20"}}}"#,
        );
        observe_history(
            br#"[{"id":"1"},{"id":"35","thread":{"id":"35","parent_id":"20","guild_id":"10"}}]"#,
        );

        assert_eq!(place("31"), known("20", "10"));
        assert_eq!(place("32"), known("20", "10"));
        assert_eq!(place("33"), known("21", "10"));
        assert_eq!(place("34"), known("20", "10"));
        assert_eq!(place("35"), known("20", "10"));
        assert_eq!(place("36"), (None, None));
    }
}
