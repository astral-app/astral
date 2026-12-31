use std::sync::LazyLock;

use astral_base::base64::decode_base64;
use serde_json::{Value, json};

use crate::link_pages;
use crate::mirrored::has_flag;
use crate::permissions::EMBED_LINKS;
use crate::picture_size::picture_size;
use crate::state::{World, text};

const CARDS: &str = include_str!("previews.toml");
const SUPPRESS_EMBEDS: u64 = 1 << 2;
const LINKS_PER_MESSAGE: usize = 5;
const ARRIVES_AFTER_MS: i64 = 700;
const LONGEST_LOOKUP_MS: i64 = 10_000;
const KEPT_MS: i64 = 30 * 60_000;
const VIDEO_ID: usize = 11;
const VIDEO_COLOR: u64 = 0xff_0000;
const VIDEO_WIDTH: u64 = 1280;
const VIDEO_HEIGHT: u64 = 720;
const VIDEO_PATHS: [&str; 4] = ["shorts", "live", "embed", "v"];
const VIDEO_HOSTS: [&str; 3] = ["www.youtube.com", "youtube.com", "m.youtube.com"];

const DISCORD_HOSTS: [&str; 4] = [
    "discord.com",
    "discord.gg",
    "canary.discord.com",
    "ptb.discord.com",
];

static BUILT_IN: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let cards: Value = toml::from_str(CARDS).unwrap_or_default();

    cards["cards"].as_array().cloned().unwrap_or_default()
});

/// A web address the simulated Discord wants to read for a preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    pub id: u64,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Page,
    Details,
    Picture,
}

#[derive(Clone, Debug)]
struct Reading {
    id: u64,
    step: Step,
    until_ms: i64,
    card: Value,
    asks: Option<String>,
}

#[derive(Clone, Debug)]
enum Known {
    Card(Option<Value>),
    Reading(Reading),
}

#[derive(Clone, Debug)]
struct Seen {
    url: String,
    known: Known,
    at_ms: i64,
}

#[derive(Clone, Debug)]
struct Awaited {
    channel: String,
    message: String,
    due_ms: i64,
}

/// The links whose previews are on their way, and those already read.
#[derive(Clone, Debug, Default)]
pub(crate) struct Previews {
    awaited: Vec<Awaited>,
    seen: Vec<Seen>,
    asked: u64,
}

fn host_and_path(url: &str) -> Option<(&str, &str)> {
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());

    Some(rest.split_at(end))
}

fn video_id(url: &str) -> Option<&str> {
    let (host, path) = host_and_path(url)?;
    let ends = |letter: char| "/?&#".contains(letter);

    let id = if host == "youtu.be" {
        path.strip_prefix('/')?.split(ends).next()?
    } else if !VIDEO_HOSTS.contains(&host) {
        return None;
    } else if let Some(query) = path.strip_prefix("/watch?") {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix("v="))?
            .split(ends)
            .next()?
    } else {
        let (kind, rest) = path.strip_prefix('/')?.split_once('/')?;

        VIDEO_PATHS
            .contains(&kind)
            .then(|| rest.split(ends).next())??
    };

    (id.len() == VIDEO_ID).then_some(id)
}

fn canonical(url: &str) -> String {
    match video_id(url) {
        Some(id) => format!("https://www.youtube.com/watch?v={id}"),
        None => url.to_owned(),
    }
}

fn video_card(id: &str) -> Value {
    json!({
        "type": "video",
        "url": format!("https://www.youtube.com/watch?v={id}"),
        "color": VIDEO_COLOR,
        "video": {
            "url": format!("https://www.youtube.com/embed/{id}"),
            "width": VIDEO_WIDTH,
            "height": VIDEO_HEIGHT,
        },
    })
}

fn is_own(url: &str) -> bool {
    host_and_path(url).is_none_or(|(host, _)| DISCORD_HOSTS.contains(&host))
}

fn previewed_links(content: &str) -> Vec<String> {
    let mut links: Vec<String> = Vec::new();

    let written = astral_markdown::parse(content)
        .into_iter()
        .flat_map(|block| block.runs)
        .filter(|run| !run.bracketed)
        .filter_map(|run| run.url)
        .take(LINKS_PER_MESSAGE);

    for url in written {
        let url = canonical(&url);

        if !is_own(&url) && !links.contains(&url) {
            links.push(url);
        }
    }

    links
}

fn wanted_links(message: &Value) -> Vec<String> {
    let mut links = previewed_links(text(message, "content"));
    links.retain(|link| !carries(message, link));

    links
}

fn carries(message: &Value, link: &str) -> bool {
    message["embeds"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|embed| embed["url"] == link)
}

fn first_step(url: &str) -> Reading {
    let video = video_id(url);

    Reading {
        id: 0,
        step: if video.is_some() {
            Step::Details
        } else {
            Step::Page
        },
        until_ms: 0,
        card: video.map(video_card).unwrap_or_default(),
        asks: Some(match video {
            Some(_) => format!(
                "https://www.youtube.com/oembed?format=json&url={}",
                url.replace(':', "%3A")
                    .replace('/', "%2F")
                    .replace('?', "%3F")
                    .replace('=', "%3D")
            ),
            None => url.to_owned(),
        }),
    }
}

fn unmeasured(card: &Value) -> Option<String> {
    let picture = &card["thumbnail"];

    (picture.is_object() && (picture["width"].is_null() || picture["height"].is_null()))
        .then(|| text(picture, "url").to_owned())
}

fn body_of(answer: &Value) -> Vec<u8> {
    answer["body_base64"].as_str().map_or_else(
        || text(answer, "body").as_bytes().to_vec(),
        |encoded| decode_base64(encoded).unwrap_or_default(),
    )
}

fn measure(card: &mut Value, bytes: &[u8]) {
    match picture_size(bytes) {
        Some((width, height)) => {
            card["thumbnail"]["width"] = json!(width);
            card["thumbnail"]["height"] = json!(height);
        }
        None => forget_picture(card),
    }
}

fn forget_picture(card: &mut Value) {
    if let Some(fields) = card.as_object_mut() {
        fields.remove("thumbnail");
    }

    if card["type"] == "article" {
        card["type"] = json!("link");
    }
}

impl Reading {
    fn ask(&mut self, step: Step, address: String) {
        self.id = 0;
        self.step = step;
        self.asks = Some(address);
    }

    /// Goes on with what an address answered. Nothing at all means that the time ran out.
    fn hear(&mut self, answer: Option<&Value>) -> Option<Known> {
        let heard = answer.filter(|answer| link_pages::succeeded(answer));
        let mut oembed = None;

        match self.step {
            Step::Page => {
                let url = self.asks.take().unwrap_or_default();

                let Some(read) = heard.and_then(|answer| link_pages::read(&url, answer)) else {
                    return Some(Known::Card(None));
                };

                self.card = read.card;
                oembed = read.oembed;

                if self.card["type"] == "image"
                    && self.card["title"].is_null()
                    && let Some(answer) = heard
                {
                    measure(&mut self.card, &body_of(answer));
                }
            }
            Step::Details => {
                let details = heard
                    .and_then(|answer| serde_json::from_slice(&body_of(answer)).ok())
                    .unwrap_or(Value::Null);

                if details.is_null() && self.card["type"] == "video" && self.card["title"].is_null()
                {
                    return Some(Known::Card(None));
                }

                link_pages::fill(&mut self.card, &details);
            }
            Step::Picture => match heard {
                Some(answer) => measure(&mut self.card, &body_of(answer)),
                None => forget_picture(&mut self.card),
            },
        }

        if let Some(address) = oembed {
            self.ask(Step::Details, address);
            return None;
        }

        if let Some(address) = unmeasured(&self.card) {
            self.ask(Step::Picture, address);
            return None;
        }

        let card = std::mem::take(&mut self.card);

        Some(Known::Card((!link_pages::is_empty(&card)).then_some(card)))
    }
}

impl Previews {
    fn find(&self, url: &str) -> Option<&Known> {
        self.seen
            .iter()
            .find(|seen| seen.url == url)
            .map(|seen| &seen.known)
    }

    fn start(&mut self, url: &str, now_ms: i64) {
        self.seen.retain(|seen| {
            matches!(seen.known, Known::Reading(_)) || now_ms - seen.at_ms < KEPT_MS
        });

        if self.find(url).is_some() {
            return;
        }

        let known = BUILT_IN.iter().find(|card| card["url"] == url).map_or_else(
            || Known::Reading(first_step(url)),
            |card| Known::Card(Some(card.clone())),
        );

        self.seen.push(Seen {
            url: url.to_owned(),
            known,
            at_ms: now_ms,
        });
    }

    fn hear(&mut self, now_ms: i64, is_meant: impl Fn(&Reading) -> bool, answer: Option<&Value>) {
        for seen in &mut self.seen {
            if let Known::Reading(reading) = &mut seen.known
                && is_meant(reading)
                && let Some(known) = reading.hear(answer)
            {
                seen.known = known;
                seen.at_ms = now_ms;
            }
        }
    }
}

impl World {
    /// Keeps in mind that a message has links Discord shows a preview of.
    pub(crate) fn await_preview(&mut self, message: &Value) {
        let channel = text(message, "channel_id");
        let id = text(message, "id");
        self.previews
            .awaited
            .retain(|awaited| awaited.message != id || awaited.channel != channel);

        if has_flag(message, SUPPRESS_EMBEDS)
            || wanted_links(message).is_empty()
            || !self.may_embed(message, channel)
        {
            return;
        }

        self.previews.awaited.push(Awaited {
            channel: channel.to_owned(),
            message: id.to_owned(),
            due_ms: self.now_ms + ARRIVES_AFTER_MS,
        });
    }

    fn may_embed(&self, message: &Value, channel: &str) -> bool {
        self.permissions(text(&message["author"], "id"), channel) & EMBED_LINKS != 0
    }

    fn awaited_links(&self) -> Vec<String> {
        self.previews
            .awaited
            .iter()
            .filter_map(|awaited| self.message(&awaited.channel, &awaited.message))
            .flat_map(wanted_links)
            .collect()
    }

    /// The addresses to read next, for whoever can reach the internet. Each one is handed out once.
    pub fn take_lookups(&mut self) -> Vec<Lookup> {
        let now_ms = self.now_ms;
        let mut lookups = Vec::new();

        for url in self.awaited_links() {
            self.previews.start(&url, now_ms);
        }

        for seen in &mut self.previews.seen {
            if let Known::Reading(reading) = &mut seen.known
                && reading.id == 0
                && let Some(url) = reading.asks.clone()
            {
                self.previews.asked += 1;
                reading.id = self.previews.asked;

                if reading.until_ms == 0 {
                    reading.until_ms = now_ms + LONGEST_LOOKUP_MS;
                }

                lookups.push(Lookup {
                    id: reading.id,
                    url,
                });
            }
        }

        lookups
    }

    /// Takes the answer to a lookup, in the form `astral.net` gives it.
    pub fn look_up_answered(&mut self, id: u64, answer: &Value) {
        self.previews
            .hear(self.now_ms, |reading| reading.id == id, Some(answer));
    }

    pub(crate) fn keep_previews(&mut self) {
        let now_ms = self.now_ms;

        for url in self.awaited_links() {
            self.previews.start(&url, now_ms);
        }

        self.previews.hear(
            now_ms,
            |reading| reading.id != 0 && reading.until_ms <= now_ms,
            None,
        );

        let awaited = std::mem::take(&mut self.previews.awaited);

        for one in awaited {
            let Some(message) = self.message(&one.channel, &one.message).cloned() else {
                continue;
            };

            let known: Vec<Option<&Known>> = wanted_links(&message)
                .iter()
                .map(|link| self.previews.find(link))
                .collect();

            if one.due_ms > now_ms
                || known
                    .iter()
                    .any(|known| !matches!(known, Some(Known::Card(_))))
            {
                self.previews.awaited.push(one);
                continue;
            }

            let mut embeds = message["embeds"].as_array().cloned().unwrap_or_default();
            let carried = embeds.len();
            embeds.extend(known.into_iter().filter_map(|known| match known {
                Some(Known::Card(card)) => card.clone(),
                _ => None,
            }));

            if embeds.len() > carried {
                self.edit_message(&one.channel, &one.message, &json!({ "embeds": embeds }));
            }
        }
    }

    pub(crate) fn next_preview_ms(&self) -> Option<i64> {
        let awaited = self.previews.awaited.iter().map(|awaited| awaited.due_ms);
        let read = self
            .previews
            .seen
            .iter()
            .filter_map(|seen| match &seen.known {
                Known::Reading(reading) if reading.id != 0 => Some(reading.until_ms),
                _ => None,
            });

        awaited
            .filter(|due_ms| *due_ms > self.now_ms)
            .chain(read)
            .min()
    }
}

/// Takes the previews away whose links an edit removed.
pub(crate) fn drop_unlinked(message: &mut Value, before: &Value) {
    let old = previewed_links(text(before, "content"));
    let new = previewed_links(text(message, "content"));

    if let Some(embeds) = message["embeds"].as_array_mut() {
        embeds.retain(|embed| {
            !old.iter()
                .any(|link| embed["url"] == link.as_str() && !new.contains(link))
        });
    }
}

pub(crate) fn without_suppressed(message: &mut Value) {
    if has_flag(message, SUPPRESS_EMBEDS) {
        message["embeds"] = json!([]);
    }
}
