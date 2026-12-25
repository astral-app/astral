use super::fast_map::HashMap;
use std::sync::Mutex;

use super::format::{Span, batch_of, child, find_string, spans_of, type_is};
use super::properties;
use super::tag::Op;

const CAPACITY: usize = 8192;
const MAX_IDENTIFIER: usize = 128;
const MAX_URI: usize = 2048;
const DEPTH: usize = 8;
const LIMIT: usize = 16;
const POSTED: [&str; 4] = [
    "attachments/",
    "ephemeral-attachments/",
    "external/",
    "stickers/",
];

#[derive(Default)]
struct Tracked {
    named: HashMap<Vec<u8>, i32>,
    media: HashMap<i32, String>,
}

static TRACKED: Mutex<Option<Tracked>> = Mutex::new(None);

fn media_uri(data: &[u8], span: &Span) -> Option<String> {
    let properties = properties::current();

    let source = if type_is(data, span, b"lottie") {
        properties.src
    } else if type_is(data, span, b"image") || type_is(data, span, b"player") {
        properties.uri
    } else {
        return None;
    };

    let uri = find_string(data, span, source)?;
    let web = uri.starts_with(b"https://") || uri.starts_with(b"http://");

    (web && uri.len() <= MAX_URI).then(|| String::from_utf8_lossy(uri).into_owned())
}

fn bounded<K: Eq + core::hash::Hash + Clone, V>(map: &mut HashMap<K, V>, key: K, value: V) {
    if map.len() >= CAPACITY && !map.contains_key(&key) {
        map.clear();
    }

    map.insert(key, value);
}

pub unsafe fn wire_track_media(bytes: *const u8, pointer: *const Span, count: usize) {
    let Ok(mut tracked) = TRACKED.lock() else {
        return;
    };

    let tracked = tracked.get_or_insert_with(Tracked::default);
    let identifier = properties::current().accessibility_id;

    for removed in super::children::removed_descendants().iter() {
        tracked.media.remove(removed);
    }

    for span in spans_of(pointer, count) {
        let data = batch_of(bytes, span);

        if span.op == Op::Remove {
            for position in 0..span.child_count {
                tracked.media.remove(&child(data, span, position));
            }

            continue;
        }

        if span.op != Op::Create && span.op != Op::Update {
            continue;
        }

        if let Some(name) =
            find_string(data, span, identifier).filter(|name| name.len() <= MAX_IDENTIFIER)
        {
            bounded(&mut tracked.named, name.to_vec(), span.id);
        }

        if let Some(uri) = media_uri(data, span) {
            bounded(&mut tracked.media, span.id, uri);
        }
    }
}

pub fn media_of(node: i32) -> Option<String> {
    TRACKED.lock().ok()?.as_ref()?.media.get(&node).cloned()
}

/// Whether an address is a picture someone posted, not an avatar, emoji or badge.
fn is_posted(uri: &str) -> bool {
    let address = uri.split_once("://").map_or(uri, |(_, address)| address);
    let (host, path) = address.split_once('/').unwrap_or((address, ""));
    let is_discord = ["discordapp.com", "discordapp.net", "discord.com"]
        .iter()
        .any(|name| host == *name || host.ends_with(&format!(".{name}")));

    !is_discord || POSTED.iter().any(|folder| path.starts_with(folder))
}

/// The posted pictures, videos and GIFs in a node that is smaller than a message.
pub fn posted_under(node: i32) -> Vec<String> {
    let Ok(tracked) = TRACKED.lock() else {
        return Vec::new();
    };

    let Some(tracked) = tracked.as_ref() else {
        return Vec::new();
    };

    let is_message = tracked
        .named
        .iter()
        .any(|(name, holder)| *holder == node && super::message_menu::is_message_boundary(name));

    if is_message {
        return Vec::new();
    }

    let mut found = found_under(tracked, node);
    found.retain(|uri| is_posted(uri));
    found
}

pub fn media_under(identifier: &str) -> Vec<String> {
    let Ok(tracked) = TRACKED.lock() else {
        return Vec::new();
    };

    let Some(tracked) = tracked.as_ref() else {
        return Vec::new();
    };

    let Some(&root) = tracked.named.get(identifier.as_bytes()) else {
        return Vec::new();
    };

    found_under(tracked, root)
}

fn found_under(tracked: &Tracked, root: i32) -> Vec<String> {
    let mut found = Vec::new();
    let mut queue = vec![(root, 0)];
    let mut cursor = 0;

    while cursor < queue.len() && found.len() < LIMIT {
        let (node, depth) = queue[cursor];
        cursor += 1;

        if let Some(uri) = tracked.media.get(&node).filter(|uri| !found.contains(*uri)) {
            found.push(uri.clone());
        }

        if depth < DEPTH {
            queue.extend(
                super::children::discord_children(node)
                    .into_iter()
                    .map(|child| (child, depth + 1)),
            );
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::is_posted;

    #[test]
    fn avatars_emoji_and_badges_are_not_posted_pictures() {
        for uri in [
            "https://cdn.discordapp.com/attachments/1/2/cat.png?ex=1",
            "https://media.discordapp.net/external/abc/https/example.com/cat.gif",
            "https://media.discordapp.net/stickers/5.png",
            "https://static.klipy.com/tile.webp",
        ] {
            assert!(is_posted(uri), "{uri}");
        }

        for uri in [
            "https://cdn.discordapp.com/avatars/1/a.webp",
            "https://cdn.discordapp.com/emojis/2.webp",
            "https://cdn.discordapp.com/badge-icons/3.png",
        ] {
            assert!(!is_posted(uri), "{uri}");
        }
    }
}
