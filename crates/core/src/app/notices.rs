use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::host::{self, Reply, Request};
use super::scheduled_notifications;
use crate::support::{executor, image_cache};

const MAX_PICTURE_BYTES: u64 = 2 << 20;
const BANNER: Duration = Duration::from_secs(5);
const SCHEDULED_AHEAD: Duration = Duration::from_secs(1);

/// The payload field that marks a notification sent again only to add its picture.
pub const REPEATED: &str = "repeated";

struct Awaited {
    post: Instant,
    group: String,
}

static AWAITED: Mutex<BTreeMap<String, Awaited>> = Mutex::new(BTreeMap::new());

/// Which of an addon's notifications to take away: every one under `prefix`, narrowed by an id or a group.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dismissal {
    pub prefix: String,
    pub id: String,
    pub group: String,
}

/// A notification the system still shows; `summary` marks the row Android draws over a group.
#[derive(Debug, Default)]
pub struct Shown {
    pub id: String,
    pub group: String,
    pub summary: bool,
}

fn text(spec: &Value, key: &str) -> String {
    spec[key].as_str().unwrap_or_default().to_owned()
}

impl Dismissal {
    pub fn parse(spec: &str) -> Self {
        let spec: Value = serde_json::from_str(spec).unwrap_or_default();

        Self {
            prefix: text(&spec, "prefix"),
            id: text(&spec, "id"),
            group: text(&spec, "group"),
        }
    }

    pub fn covers(&self, id: &str, group: &str) -> bool {
        !self.prefix.is_empty()
            && id.starts_with(&self.prefix)
            && (self.id.is_empty() || self.id == id)
            && (self.group.is_empty() || self.group == group)
    }

    /// The positions in `shown` to take away, with the summary of each group that would be left empty.
    pub fn withdrawn(&self, shown: &[Shown]) -> Vec<usize> {
        let leaves = |notice: &Shown| !notice.summary && self.covers(&notice.id, &notice.group);

        let empties = |group: &str| {
            let mut members = shown
                .iter()
                .filter(|notice| !notice.summary && notice.group == group)
                .peekable();

            members.peek().is_some() && members.all(leaves)
        };

        shown
            .iter()
            .enumerate()
            .filter(|(_, notice)| {
                if notice.summary {
                    empties(&notice.group)
                } else {
                    leaves(notice)
                }
            })
            .map(|(index, _)| index)
            .collect()
    }
}

fn awaited() -> MutexGuard<'static, BTreeMap<String, Awaited>> {
    AWAITED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn still_awaited(id: &str, post: Instant) -> bool {
    let mut awaited = awaited();
    let current = awaited.get(id).is_some_and(|awaited| awaited.post == post);

    if current {
        awaited.remove(id);
    }

    current
}

fn send(delay: Duration, title: &str, payload: &Value) -> Reply {
    if delay >= SCHEDULED_AHEAD && !scheduled_notifications::has_room(&text(payload, "id")) {
        host::log("Failed to schedule a notification: too many are waiting");
        return Reply::Flag(false);
    }

    host::request(Request::Notify {
        delay_ms: i64::try_from(delay.as_millis()).unwrap_or(i64::MAX),
        title,
        payload: &payload.to_string(),
    })
}

fn picture_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        _ => None,
    }
}

/// The name a picture is stored under once it is turned into a kind every system shows.
fn converted(picture: &str) -> String {
    format!("{picture}#png")
}

/// Where a stored picture can be attached from, and its kind, converting it when the system cannot show it.
fn attachable(picture: &str) -> Option<(String, &'static str)> {
    let bytes = image_cache::read(picture)?;

    if let Some(kind) = picture_type(&bytes) {
        return Some((picture.to_owned(), kind));
    }

    let name = converted(picture);

    let ready = image_cache::contains(&name)
        || crate::render::convert::to_png(&bytes)
            .is_some_and(|png| image_cache::store(&name, &png.data));

    ready.then_some((name, "png"))
}

fn with_picture(payload: &mut Value, picture: &str) -> bool {
    let Some((path, kind)) = image_cache::directory()
        .zip(attachable(picture))
        .map(|(directory, (name, kind))| (directory.join(image_cache::key(&name)), kind))
    else {
        return false;
    };

    payload["image_path"] = json!(path);
    payload["image_type"] = json!(kind);

    true
}

fn add_picture(post: Instant, delay: Duration, title: String, mut payload: Value) {
    let picture = text(&payload, "image");
    let id = text(&payload, "id");

    let fetched = crate::network::http::fetch_https(&picture, MAX_PICTURE_BYTES)
        .is_some_and(|bytes| image_cache::store(&picture, &bytes));

    if !fetched || !with_picture(&mut payload, &picture) {
        still_awaited(&id, post);
        return;
    }

    payload[REPEATED] = json!(true);
    let left = delay.saturating_sub(post.elapsed());

    if left > SCHEDULED_AHEAD {
        if still_awaited(&id, post) {
            send(left, &title, &payload);
        }

        return;
    }

    let banner_gone = (delay + BANNER).saturating_sub(post.elapsed());
    executor::after(banner_gone, move || {
        if still_awaited(&id, post) {
            send(Duration::ZERO, &title, &payload);
        }
    });
}

/// Posts a notification at once; a picture that is not stored yet is added when it arrives.
pub fn post(delay: Duration, title: &str, mut payload: Value) -> Reply {
    let picture = text(&payload, "image");
    let id = text(&payload, "id");
    awaited().remove(&id);

    if picture.is_empty() || id.is_empty() || with_picture(&mut payload, &picture) {
        return send(delay, title, &payload);
    }

    let post = Instant::now();
    let group = text(&payload, "group");
    awaited().insert(id.clone(), Awaited { post, group });
    let reply = send(delay, title, &payload);

    if !matches!(reply, Reply::Flag(true)) {
        still_awaited(&id, post);
        return reply;
    }

    let title = title.to_owned();
    executor::spawn(move || add_picture(post, delay, title, payload));

    reply
}

pub fn dismiss(spec: &Value) -> Reply {
    let spec = spec.to_string();
    let dismissal = Dismissal::parse(&spec);
    awaited().retain(|id, awaited| !dismissal.covers(id, &awaited.group));

    host::request(Request::DismissNotifications { spec: &spec })
}
