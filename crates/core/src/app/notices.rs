use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::host::{self, Reply, Request};
use super::scheduled_notifications;
use crate::support::{executor, image_cache};

const MAX_PICTURE_BYTES: u64 = 2 << 20;
const BANNER: Duration = Duration::from_secs(5);
const SCHEDULED_AHEAD: Duration = Duration::from_secs(1);

/// The answer field of a notification, and what the answer belongs to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub title: String,
    pub placeholder: String,
    pub send: String,
    pub plugin: String,
    pub channel_id: String,
    pub message_id: String,
}

/// A stored picture the system can show, and its kind, such as `png`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub path: PathBuf,
    pub kind: String,
}

/// A notification. Texts it does not have are empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notice {
    pub id: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub group: String,
    /// The address of its picture.
    pub image: String,
    /// The picture, once it is stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<Answer>,
    /// It was sent before, and comes again only to add its picture.
    pub repeated: bool,
}

struct Awaited {
    post: Instant,
    group: String,
}

static AWAITED: Mutex<BTreeMap<String, Awaited>> = Mutex::new(BTreeMap::new());

/// Which of an addon's notifications to take away: every one under `prefix`, narrowed by an id or a group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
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

impl Dismissal {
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

fn send(delay: Duration, notice: &Notice) -> Reply {
    if delay >= SCHEDULED_AHEAD && !scheduled_notifications::has_room(&notice.id) {
        host::log("Failed to schedule a notification: too many are waiting");
        return Reply::Flag(false);
    }

    host::request(Request::Notify {
        delay_ms: i64::try_from(delay.as_millis()).unwrap_or(i64::MAX),
        notice,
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

fn stored_picture(picture: &str) -> Option<Picture> {
    let directory = image_cache::directory()?;
    let (name, kind) = attachable(picture)?;

    Some(Picture {
        path: directory.join(image_cache::key(&name)),
        kind: kind.to_owned(),
    })
}

fn add_picture(post: Instant, delay: Duration, mut notice: Notice) {
    let fetched = crate::network::http::fetch_https(&notice.image, MAX_PICTURE_BYTES)
        .is_some_and(|bytes| image_cache::store(&notice.image, &bytes));

    notice.picture = fetched.then(|| stored_picture(&notice.image)).flatten();

    if notice.picture.is_none() {
        still_awaited(&notice.id, post);
        return;
    }

    notice.repeated = true;
    let left = delay.saturating_sub(post.elapsed());

    if left > SCHEDULED_AHEAD {
        if still_awaited(&notice.id, post) {
            send(left, &notice);
        }

        return;
    }

    let banner_gone = (delay + BANNER).saturating_sub(post.elapsed());
    executor::after(banner_gone, move || {
        if still_awaited(&notice.id, post) {
            send(Duration::ZERO, &notice);
        }
    });
}

/// Posts a notification at once; a picture that is not stored yet is added when it arrives.
pub fn post(delay: Duration, mut notice: Notice) -> Reply {
    awaited().remove(&notice.id);

    if !notice.image.is_empty() {
        notice.picture = stored_picture(&notice.image);
    }

    if notice.image.is_empty() || notice.id.is_empty() || notice.picture.is_some() {
        return send(delay, &notice);
    }

    let post = Instant::now();
    let group = notice.group.clone();
    awaited().insert(notice.id.clone(), Awaited { post, group });
    let reply = send(delay, &notice);

    if matches!(reply, Reply::Flag(true)) {
        executor::spawn(move || add_picture(post, delay, notice));
    } else {
        still_awaited(&notice.id, post);
    }

    reply
}

/// Posts a notification of astral's own at once.
pub fn announce(notice: &Notice) {
    send(Duration::ZERO, notice);
}

pub fn dismiss(dismissal: &Dismissal) -> Reply {
    awaited().retain(|id, awaited| !dismissal.covers(id, &awaited.group));

    host::request(Request::DismissNotifications { dismissal })
}
