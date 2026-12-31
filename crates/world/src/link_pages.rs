//! Reads a web page the way Discord does for a link preview: <https://docs.discord.com/developers/link-previews/overview>

use astral_base::entities::entity;
use serde_json::{Value, json};

use crate::ids;
use crate::state::text;

const TITLE_BYTES: usize = 70;
const TITLE_LINES: usize = 3;
const DESCRIPTION_BYTES: usize = 350;
const DESCRIPTION_LINES: usize = 20;
const LONGEST_SITE_NAME: usize = 256;
const LONGEST_ADDRESS: usize = 2048;
const LONGEST_ENTITY: usize = 10;
const MINUTE_MS: i64 = 60_000;
const COMMENT: &str = "<!--";
const PAGE_TYPES: [&str; 2] = ["text/html", "application/xhtml+xml"];
const VIDEO_TYPES: [&str; 3] = ["video/mp4", "video/webm", "video/quicktime"];
const OEMBED: &str = "application/json+oembed";
const RAW_TEXT: [&str; 3] = ["script", "style", "noscript"];

const IMAGE_TYPES: [&str; 6] = [
    "image/png",
    "image/gif",
    "image/jpeg",
    "image/jpg",
    "image/webp",
    "image/avif",
];

const TITLES: [&str; 2] = ["og:title", "twitter:title"];
const DESCRIPTIONS: [&str; 2] = ["og:description", "twitter:description"];
const VIDEO_WIDTHS: [&str; 3] = ["og:video:width", "twitter:player:width", "og:width"];
const VIDEO_HEIGHTS: [&str; 3] = ["og:video:height", "twitter:player:height", "og:height"];
const VIDEO_KINDS: [&str; 2] = ["og:video:type", "twitter:player:stream:content_type"];

const IMAGES: [&str; 5] = [
    "og:image",
    "og:image:url",
    "og:image:secure_url",
    "twitter:image",
    "twitter:image:src",
];

const VIDEOS: [&str; 4] = [
    "og:video",
    "og:video:url",
    "og:video:secure_url",
    "twitter:player:stream",
];

const DATES: [&str; 3] = ["og:pubdate", "pubdate", "iso-8601-publish-date"];

struct Tag {
    name: String,
    attributes: Vec<(String, String)>,
}

impl Tag {
    fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Default)]
struct Head {
    facts: Vec<(String, String)>,
    title: String,
    oembed: Option<String>,
}

pub(crate) struct Read {
    pub card: Value,
    pub oembed: Option<String>,
}

fn decoded(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;

    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest
            .bytes()
            .take(LONGEST_ENTITY)
            .position(|byte| byte == b';');

        match end.and_then(|end| Some((end, entity(&rest.as_bytes()[..end])?))) {
            Some((end, character)) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => out.push('&'),
        }
    }

    out.push_str(rest);
    out
}

fn attribute(rest: &str) -> Option<((String, String), &str)> {
    let rest = rest.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '/');
    let end = rest.find(|letter: char| letter.is_whitespace() || "=>/".contains(letter))?;
    let name = rest[..end].to_ascii_lowercase();

    if name.is_empty() {
        return None;
    }

    let after = rest[end..].trim_start();

    let Some(value) = after.strip_prefix('=').map(str::trim_start) else {
        return Some(((name, String::new()), after));
    };

    let quote = value
        .chars()
        .next()
        .filter(|letter| ['"', '\''].contains(letter));

    let (value, after) = match quote {
        Some(quote) => value[1..].split_once(quote)?,
        None => value.split_at(value.find(|letter: char| letter.is_whitespace() || letter == '>')?),
    };

    Some(((name, decoded(value)), after))
}

fn next_tag(page: &str) -> Option<(Tag, &str)> {
    let mut rest = page;

    loop {
        rest = &rest[rest.find('<')?..];

        if rest.starts_with(COMMENT) {
            rest = rest.split_once("-->")?.1;
            continue;
        }

        rest = &rest[1..];

        if !rest.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
            continue;
        }

        let end = rest.find(|letter: char| letter.is_whitespace() || "/>".contains(letter))?;

        let mut tag = Tag {
            name: rest[..end].to_ascii_lowercase(),
            attributes: Vec::new(),
        };

        rest = &rest[end..];

        while let Some((found, after)) = attribute(rest) {
            tag.attributes.push(found);
            rest = after;
        }

        return Some((tag, rest.split_once('>')?.1));
    }
}

fn past<'a>(rest: &'a str, closed: &str) -> (&'a str, &'a str) {
    let end = rest
        .match_indices("</")
        .map(|(at, _)| at)
        .find(|at| {
            rest.get(at + 2..at + 2 + closed.len())
                .is_some_and(|name| name.eq_ignore_ascii_case(closed))
        })
        .unwrap_or(rest.len());

    rest.split_at(end)
}

impl Head {
    fn of(page: &str) -> Head {
        let mut head = Head::default();
        let mut rest = page;

        while let Some((tag, after)) = next_tag(rest) {
            rest = after;

            match tag.name.as_str() {
                "meta" => head.note(&tag),
                "link" if tag.get("type") == Some(OEMBED) && head.oembed.is_none() => {
                    head.oembed = tag.get("href").map(str::to_owned);
                }
                "title" if head.title.is_empty() => {
                    let (title, after) = past(rest, "title");
                    head.title = decoded(title).trim().to_owned();
                    rest = after;
                }
                name if RAW_TEXT.contains(&name) => rest = past(rest, name).1,
                _ => {}
            }
        }

        head
    }

    fn note(&mut self, tag: &Tag) {
        let key = tag.get("name").or_else(|| tag.get("property"));
        let value = tag.get("content").or_else(|| tag.get("value"));

        if let (Some(key), Some(value)) = (key, value) {
            self.facts.push((key.to_owned(), value.trim().to_owned()));
        }
    }

    fn first(&self, names: &[&str]) -> Option<&str> {
        self.facts
            .iter()
            .find(|(key, value)| names.contains(&key.as_str()) && !value.is_empty())
            .map(|(_, value)| value.as_str())
    }

    fn last(&self, name: &str) -> &str {
        self.facts
            .iter()
            .rfind(|(key, value)| key == name && !value.is_empty())
            .map(|(_, value)| value.as_str())
            .unwrap_or_default()
    }

    fn words(&self) -> (Option<&str>, Option<&str>) {
        let title = self.first(&TITLES);
        let description = self.first(&DESCRIPTIONS);
        let own = self
            .first(&["description"])
            .filter(|_| title.is_none() && description.is_none() && !self.title.is_empty());

        match own {
            Some(own) => (Some(&self.title), Some(own)),
            None => (title, description),
        }
    }

    fn picture(&self, page: &str) -> Option<Value> {
        let at = self
            .facts
            .iter()
            .position(|(key, value)| IMAGES.contains(&key.as_str()) && !value.is_empty())?;
        let url = absolute(page, &self.facts[at].1)?;
        let mut picture = drawn(&url);

        for (key, value) in self.facts[at + 1..]
            .iter()
            .take_while(|(key, _)| !["og:image", "twitter:image"].contains(&key.as_str()))
        {
            let field = match key.as_str() {
                "og:image:width" | "twitter:image:width" => "width",
                "og:image:height" | "twitter:image:height" => "height",
                "og:image:alt" | "twitter:image:alt" => {
                    picture["description"] = json!(value);
                    continue;
                }
                _ => continue,
            };

            if let Ok(side) = value.parse::<u32>() {
                picture[field] = json!(side);
            }
        }

        Some(picture)
    }

    fn video(&self, page: &str) -> Option<Value> {
        let kind = self.first(&VIDEO_KINDS);

        if kind.is_some_and(|kind| !VIDEO_TYPES.contains(&kind)) {
            return None;
        }

        let mut video = drawn(&absolute(page, self.first(&VIDEOS)?)?);
        let side = |names: &[&str]| self.first(names)?.parse::<u32>().ok();
        video["width"] = json!(side(&VIDEO_WIDTHS)?);
        video["height"] = json!(side(&VIDEO_HEIGHTS)?);

        Some(video)
    }

    fn layout(&self) -> Option<&'static str> {
        let kind = self.last("og:type");

        if kind == "rich" {
            return Some("rich");
        }

        if kind == "video" || kind.starts_with("video.") {
            return Some("video");
        }

        match self.last("twitter:card") {
            "player" => Some("video"),
            "summary_large_image" => Some("article"),
            "photo" => Some("image"),
            _ => None,
        }
    }
}

fn drawn(url: &str) -> Value {
    json!({ "url": url, "proxy_url": url })
}

fn trimmed(words: &str, most_bytes: usize, most_lines: usize) -> String {
    let lines: Vec<&str> = words.lines().take(most_lines).collect();
    let mut words = lines.join("\n");
    words.truncate(words.floor_char_boundary(most_bytes));

    words
}

fn origin(page: &str) -> Option<&str> {
    let (scheme, rest) = page.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;

    Some(&page[..scheme.len() + "://".len() + host.len()])
}

fn absolute(page: &str, address: &str) -> Option<String> {
    if address.starts_with("https://") || address.starts_with("http://") {
        return Some(address.to_owned());
    }

    if let Some(rest) = address.strip_prefix("//") {
        return Some(format!("{}://{rest}", page.split_once("://")?.0));
    }

    address
        .starts_with('/')
        .then(|| Some(format!("{}{address}", origin(page)?)))?
}

fn accent(color: &str) -> Option<u32> {
    let digits = color.strip_prefix('#')?;
    let value = u32::from_str_radix(digits, 16).ok()?;

    match digits.len() {
        6 => Some(value),
        8 => Some(value >> 8),
        _ => None,
    }
}

fn published(date: &str) -> Option<String> {
    let clock = date.split_once(['T', 't'])?.1;

    let offset_minutes = if clock.ends_with(['Z', 'z']) {
        0
    } else {
        let (_, offset) = clock.split_at(clock.rfind(['+', '-'])?);
        let (hours, minutes) = offset[1..].split_once(':')?;
        let ahead = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;

        if offset.starts_with('-') {
            -ahead
        } else {
            ahead
        }
    };

    Some(ids::timestamp(
        ids::moment(date.get(..19)?) - offset_minutes * MINUTE_MS,
    ))
}

fn is_too_long(card: &Value) -> bool {
    let addresses = ["thumbnail", "video"].map(|part| text(&card[part], "url").len());

    text(&card["provider"], "name").chars().count() > LONGEST_SITE_NAME
        || addresses
            .iter()
            .chain([&text(card, "url").len()])
            .any(|length| *length > LONGEST_ADDRESS)
}

fn page_card(url: &str, page: &str) -> Option<Read> {
    let head = Head::of(page);
    let (title, description) = head.words();
    let picture = head.picture(url);
    let layout = head.layout();

    let video = (layout == Some("video") && picture.is_some())
        .then(|| head.video(url))
        .flatten();

    let kind = match layout {
        Some("video") if video.is_none() => "link",
        Some("image") if picture.is_none() => "link",
        Some(kind) => kind,
        None => "link",
    };

    let mut card = json!({ "type": kind, "url": url });

    if let Some(title) = title {
        card["title"] = json!(trimmed(title, TITLE_BYTES, TITLE_LINES));
    }

    if let Some(description) = description.filter(|_| !["video", "image"].contains(&kind)) {
        card["description"] = json!(trimmed(description, DESCRIPTION_BYTES, DESCRIPTION_LINES));
    }

    if let Some(site) = head.first(&["og:site_name"]) {
        card["provider"] = json!({ "name": site });
    }

    if let Some(color) = accent(head.last("theme-color")) {
        card["color"] = json!(color);
    }

    if let Some(date) = head
        .facts
        .iter()
        .rfind(|(key, _)| DATES.contains(&key.as_str()))
        .and_then(|(_, date)| published(date))
    {
        card["timestamp"] = json!(date);
    }

    if let Some(picture) = picture {
        card["thumbnail"] = picture;
    }

    if let Some(video) = video {
        card["video"] = video;
    }

    (!is_too_long(&card)).then(|| Read {
        card,
        oembed: head
            .oembed
            .as_deref()
            .and_then(|address| absolute(url, address)),
    })
}

pub(crate) fn succeeded(answer: &Value) -> bool {
    answer["status"]
        .as_u64()
        .is_some_and(|status| (200..300).contains(&status))
}

fn header<'a>(answer: &'a Value, name: &str) -> &'a str {
    answer["headers"]
        .as_object()
        .into_iter()
        .flatten()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_str())
        .unwrap_or_default()
}

pub(crate) fn read(url: &str, answer: &Value) -> Option<Read> {
    let kind = header(answer, "content-type")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let is_download = header(answer, "content-disposition")
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("attachment");

    if is_download {
        return None;
    }

    if IMAGE_TYPES.contains(&kind.as_str()) {
        let mut picture = drawn(url);
        picture["content_type"] = json!(kind);

        return Some(Read {
            card: json!({ "type": "image", "url": url, "thumbnail": picture }),
            oembed: None,
        });
    }

    PAGE_TYPES
        .contains(&kind.as_str())
        .then(|| page_card(url, text(answer, "body")))?
}

/// Fills what the page itself left open from its oEmbed document.
pub(crate) fn fill(card: &mut Value, document: &Value) {
    if card["title"].is_null()
        && let Some(title) = document["title"].as_str()
    {
        card["title"] = json!(trimmed(title, TITLE_BYTES, TITLE_LINES));
    }

    for (part, name, url) in [
        ("author", "author_name", "author_url"),
        ("provider", "provider_name", "provider_url"),
    ] {
        if let Some(named) = document[name].as_str().filter(|named| !named.is_empty()) {
            card[part] = json!({ "name": named });

            if let Some(url) = document[url].as_str() {
                card[part]["url"] = json!(url);
            }
        }
    }

    if card["thumbnail"].is_null()
        && let Some(url) = document["thumbnail_url"].as_str()
        && document["thumbnail_width"].is_u64()
        && document["thumbnail_height"].is_u64()
    {
        card["thumbnail"] = drawn(url);
        card["thumbnail"]["width"] = document["thumbnail_width"].clone();
        card["thumbnail"]["height"] = document["thumbnail_height"].clone();
    }

    match document["type"].as_str() {
        Some("photo") if card["type"] == "link" && card["thumbnail"].is_object() => {
            card["type"] = json!("image");
        }
        Some("rich") if card["type"] == "link" => card["type"] = json!("rich"),
        _ => {}
    }
}

pub(crate) fn is_empty(card: &Value) -> bool {
    ["title", "description", "thumbnail"]
        .iter()
        .all(|part| card[*part].is_null())
}
