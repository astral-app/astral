use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::background::once;
use super::visibility::visible;
use super::{host, state};
use crate::lua::host::api::channel_link;
use crate::lua::host::events::{awaits_answers, emit_notification_reply, reply_listeners};
use crate::support::executor;
use crate::support::translations::{tr, tr_with};

const FILE: &str = "held-replies.toml";
const LIMIT: usize = 32;
const KEPT_FOR_MS: i64 = 24 * 60 * 60 * 1000;
const RETRY: Duration = Duration::from_millis(250);

pub const LONGEST_WAIT: Duration = Duration::from_secs(20);

static FILES: Mutex<()> = Mutex::new(());
/// What the file holds, so waiting for a sign-in does not read it again and again.
static KNOWN: Mutex<Option<(PathBuf, Vec<HeldReply>)>> = Mutex::new(None);
static DELIVERING: AtomicBool = AtomicBool::new(false);

type Finished = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldReply {
    pub plugin: String,
    pub channel: String,
    pub message: String,
    pub text: String,
    pub at_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    replies: Vec<HeldReply>,
}

pub struct HeldReplies {
    path: PathBuf,
}

impl HeldReplies {
    pub fn in_directory(state: &Path) -> Self {
        Self {
            path: state.join(FILE),
        }
    }

    pub fn all(&self) -> Vec<HeldReply> {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some((path, replies)) = known.as_ref()
            && *path == self.path
        {
            return replies.clone();
        }

        let replies = self.read();
        *known = Some((self.path.clone(), replies.clone()));

        replies
    }

    fn read(&self) -> Vec<HeldReply> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| toml::from_str::<Stored>(&text).ok())
            .unwrap_or_default()
            .replies
    }

    fn save(&self, replies: Vec<HeldReply>) -> bool {
        *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let saved = toml::to_string(&Stored { replies })
            .is_ok_and(|text| crate::support::files::write_atomically(&self.path, text.as_bytes()));

        if !saved {
            host::log(&format!("Failed to write {}", self.path.display()));
        }

        saved
    }

    pub fn hold(&self, reply: HeldReply) -> bool {
        let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
        let mut replies = self.all();
        replies.push(reply);
        let extra = replies.len().saturating_sub(LIMIT);
        replies.drain(..extra);

        self.save(replies)
    }

    pub fn take_for(&self, plugins: &[String], now_ms: i64) -> Vec<HeldReply> {
        let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
        let stored = self.all();
        let count = stored.len();
        let (taken, kept): (Vec<_>, Vec<_>) = stored
            .into_iter()
            .filter(|reply| now_ms - reply.at_ms < KEPT_FOR_MS)
            .partition(|reply| plugins.contains(&reply.plugin));

        if kept.len() == count || self.save(kept) {
            taken
        } else {
            Vec::new()
        }
    }
}

fn stored() -> Option<HeldReplies> {
    state::app().map(|current| HeldReplies::in_directory(Path::new(&current.state)))
}

fn holds_any(plugin: Option<&str>) -> bool {
    stored().is_some_and(|replies| {
        replies
            .all()
            .iter()
            .any(|reply| plugin.is_none_or(|plugin| reply.plugin == plugin))
    })
}

fn can_send(waited_long: bool) -> bool {
    super::signed_in()
        || (super::started()
            && (state::app().is_some_and(super::in_studio) || (waited_long && visible())))
}

fn deliver(waited_long: bool) {
    if !can_send(waited_long) {
        return;
    }

    let listeners = reply_listeners();

    let taken = stored()
        .filter(|_| !listeners.is_empty())
        .map(|replies| replies.take_for(&listeners, now_ms()))
        .unwrap_or_default();

    for reply in taken {
        emit_notification_reply(&reply.plugin, &reply.channel, &reply.message, &reply.text);
    }
}

fn announce_waiting(reply: &HeldReply) {
    let payload = json!({
        "body": tr_with("ASTRAL_REPLY_WAITING_DETAIL", &[("reply", reply.text.clone())]),
        "link": channel_link(&reply.channel, &reply.message),
    })
    .to_string();

    host::request(host::Request::Notify {
        delay_ms: 0,
        title: tr("ASTRAL_REPLY_WAITING"),
        payload: &payload,
    });
}

fn follow(reply: HeldReply, deadline: Instant, finished: Finished) {
    let waited_long = Instant::now() >= deadline;
    deliver(waited_long);
    let waiting = holds_any(Some(&reply.plugin));

    if !waited_long && (waiting || awaits_answers(&reply.plugin)) {
        executor::after(RETRY, move || follow(reply, deadline, finished));
        return;
    }

    if waiting && !visible() {
        announce_waiting(&reply);
    }

    finished();
}

fn now_ms() -> i64 {
    super::now_seconds().saturating_mul(1000)
}

/// Keeps the reply until its addon runs and Discord is signed in, then calls `finish` once it was sent or `longest_wait` passed.
pub fn receive(
    plugin: String,
    channel: String,
    message: String,
    text: String,
    longest_wait: Duration,
    finish: impl FnOnce() + Send + 'static,
) {
    if plugin.is_empty() || channel.is_empty() || text.trim().is_empty() {
        finish();
        return;
    }

    let reply = HeldReply {
        plugin,
        channel,
        message,
        text,
        at_ms: now_ms(),
    };

    let finished = once(Box::new(finish));
    let deadline = Instant::now() + longest_wait;

    executor::spawn(move || {
        if stored().is_none_or(|replies| !replies.hold(reply.clone())) {
            emit_notification_reply(&reply.plugin, &reply.channel, &reply.message, &reply.text);
        }

        follow(reply, deadline, finished);
    });
}

fn deliver_until(deadline: Instant) {
    let waited_long = Instant::now() >= deadline;
    deliver(waited_long);

    if waited_long || !holds_any(None) {
        DELIVERING.store(false, Ordering::Release);
        return;
    }

    executor::after(RETRY, move || deliver_until(deadline));
}

pub fn deliver_when_signed_in() {
    executor::spawn(|| {
        if holds_any(None) && !DELIVERING.swap(true, Ordering::AcqRel) {
            deliver_until(Instant::now() + LONGEST_WAIT);
        }
    });
}
