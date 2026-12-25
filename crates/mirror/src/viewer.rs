use std::collections::BTreeSet;

use crate::clock::sent_at;
use crate::compose::{Composer, id_of};
use crate::ink;
use crate::message::{avatar_uri, fitted, name_color, picture, play_button, sized, still};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Embed, Message, Person, Picture, Seen, Viewing};
use crate::text::label;

pub const OPEN: &str = "message.media:";
pub const AVATAR: &str = "Avatar";
pub const THUMB: &str = "viewer-thumbs:";

/// What the viewer sets that the chat it opens from may never have.
pub const NAMES: [&str; 12] = [
    "absolute", "animated", "gravity", "index", "key", "loop", "muted", "page", "paging",
    "playing", "scale", "seq",
];

const BLACK: u32 = 0xff00_0000;
const ROUND: u32 = 0x8f00_0000;
const PICKED: u32 = 0xffff_ffff;
const ROUND_SIZE: f64 = 44.0;
const ICON_SIZE: f64 = 24.0;
const FACE: f64 = 32.0;
const THUMB_SIZE: f64 = 44.0;
const BIG_PLAY: f64 = 64.0;
const ALL_ROUND: f64 = 9999.0;
const EDGE: f32 = 16.0;
const TOP: f32 = 59.0;
const BOTTOM: f32 = 34.0;

pub fn source(message: &str, place: usize) -> String {
    format!("{OPEN}{message}:{place}")
}

/// Everything in a message that opens in the viewer, in the order the chat shows it.
pub fn viewable(message: &Message, revealed: &BTreeSet<String>) -> Vec<Seen> {
    let parts = message.part_pictures();
    let shared = message
        .images
        .iter()
        .map(|picture| (picture, false, false))
        .chain(message.videos.iter().map(|picture| (picture, true, false)));

    shared
        .chain(message.embeds.iter().flat_map(Embed::opened))
        .chain(
            parts
                .iter()
                .map(|item| (&item.picture, item.is_video, false)),
        )
        .enumerate()
        .filter(|(place, (picture, ..))| {
            !picture.spoiler || revealed.contains(&format!("{}:{place}", message.id))
        })
        .map(|(place, (picture, is_video, is_clip))| Seen {
            source: source(&message.id, place),
            picture: picture.clone(),
            is_video,
            is_clip,
        })
        .collect()
}

fn round(id: &'static str, name: &'static str, icon: &'static str) -> Node {
    node("view")
        .set("direction", "row")
        .set("width", ROUND_SIZE)
        .set("height", ROUND_SIZE)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ROUND)
        .set("radius", ALL_ROUND)
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", id)
        .on(&["press"])
        .with(picture(icon, ICON_SIZE, ICON_SIZE, 0.0).set("tint", ink::WHITE))
}

fn filling(kind: &'static str) -> Node {
    node(kind).set("width", "fill").set("height", "fill")
}

fn video(seen: &Seen, viewing: &Viewing, is_shown: bool) -> Node {
    let poster = still(&seen.picture);

    filling("stack")
        .with(filling("image").set("uri", poster.url).set("scale", "fit"))
        .with(
            filling("player")
                .set("uri", seen.picture.url.as_str())
                .set("loop", seen.is_clip)
                .set("muted", seen.is_clip || viewing.is_muted)
                .set("playing", is_shown && !viewing.is_paused),
        )
        .maybe((is_shown && viewing.is_paused).then(|| {
            play_button(BIG_PLAY)
                .set("role", "button")
                .set("accessibilityLabel", "Play")
                .set("accessibilityId", "viewer-play")
                .on(&["press"])
        }))
}

fn content(seen: &Seen, place: usize, viewing: &Viewing, (width, height): (f64, f64)) -> Node {
    let (shown_width, shown_height) = filled(&seen.picture, width, height);

    let drawn = if seen.is_video {
        video(seen, viewing, place == viewing.place)
    } else {
        filling("image")
            .set("uri", sized(&seen.picture.url, shown_width, shown_height))
            .set("scale", "fit")
    };

    node("view")
        .set("direction", "column")
        .set("align", "center")
        .set("justify", "center")
        .set("width", "fill")
        .set("height", "fill")
        .set("accessibilityId", "viewer-content-tap")
        .set("pressFeedback", "none")
        .on(&["press"])
        .with(
            node("stack")
                .set("width", shown_width)
                .set("height", shown_height)
                .set("accessibilityId", format!("viewer-content-{place}"))
                .set(
                    "accessibilityLabel",
                    if seen.is_video { "Video" } else { "Image" },
                )
                .set("key", seen.source.clone())
                .with(drawn),
        )
}

fn filled(shown: &Picture, width: f64, height: f64) -> (f64, f64) {
    if shown.width == 0 || shown.height == 0 {
        return (width, width);
    }

    let grown = Picture {
        width: shown.width.saturating_mul(16),
        height: shown.height.saturating_mul(16),
        ..Picture::default()
    };

    fitted(&grown, width, height)
}

fn thumb(seen: &Seen, place: usize, is_picked: bool) -> Node {
    let shown = if seen.is_video {
        still(&seen.picture)
    } else {
        seen.picture.clone()
    };

    node("stack")
        .set("width", THUMB_SIZE)
        .set("height", THUMB_SIZE)
        .set("radius", 8.0)
        .set("clip", true)
        .set("borderWidth", 2.0)
        .set("borderColor", if is_picked { PICKED } else { 0 })
        .set("role", "button")
        .set("accessibilityLabel", format!("Item {}", place + 1))
        .set("accessibilitySelected", is_picked)
        .set("accessibilityId", format!("{THUMB}{place}"))
        .on(&["press"])
        .with(
            picture(
                &sized(&shown.url, THUMB_SIZE, THUMB_SIZE),
                THUMB_SIZE,
                THUMB_SIZE,
                8.0,
            )
            .set("scale", "crop"),
        )
}

fn thumbs(viewing: &Viewing) -> Option<Node> {
    let shown = viewing
        .media
        .iter()
        .enumerate()
        .map(|(place, seen)| thumb(seen, place, place == viewing.place));

    (viewing.media.len() > 1).then(|| {
        node("view")
            .set("direction", "row")
            .set("justify", "center")
            .set("gap", 6.0)
            .set("width", "fill")
            .set("accessibilityId", "viewer-thumbs")
            .all(shown)
    })
}

fn header(viewing: &Viewing, person: &Person, context: String) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("align", "start")
        .set("flex", 1.0)
        .with(label(person.name.clone(), 16.0, 600, 20.0, name_color(person)).set("maxLines", 1))
        .with(
            label(context, 12.0, 500, 16.0, ink::SUBTLE)
                .set("maxLines", 1)
                .set("accessibilityId", "viewer-context-name"),
        );
    let author = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 8.0)
        .set("flex", 1.0)
        .set("accessibilityId", "viewer-author")
        .with(picture(avatar_uri(person), FACE, FACE, ALL_ROUND))
        .with(words);
    let more = viewing.message.as_ref().map(|_| {
        node("view")
            .set("direction", "row")
            .set("align", "center")
            .with(round(
                "viewer-more",
                "More",
                "res://ic_mana_more_horizontal",
            ))
    });

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 12.0)
        .set("width", "fill")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("margin", [0.0, TOP, 0.0, 0.0])
        .set("padding", [EDGE, 8.0, EDGE, 8.0])
        .set("accessibilityId", "viewer-header")
        .with(round("viewer-close", "Close", "res://ic_mana_x_small"))
        .with(author)
        .maybe(more)
}

fn footer(viewing: &Viewing) -> Node {
    let has_sound = viewing
        .media
        .get(viewing.place)
        .is_some_and(|seen| seen.is_video && !seen.is_clip);
    let mute = has_sound.then(|| {
        let (name, icon) = if viewing.is_muted {
            ("Unmute", "res://ic_mana_voice_x")
        } else {
            ("Mute", "res://ic_mana_voice_normal")
        };

        node("view")
            .set("direction", "row")
            .set("justify", "end")
            .set("width", "fill")
            .set("padding", [EDGE, 0.0, EDGE, 0.0])
            .with(round("viewer-mute", name, icon))
    });

    node("view")
        .set("direction", "column")
        .set("gap", 12.0)
        .set("width", "fill")
        .set("absolute", true)
        .set("gravity", "bottom|start")
        .set("margin", [0.0, 0.0, 0.0, BOTTOM])
        .set("padding", [0.0, 8.0, 0.0, 8.0])
        .set("accessibilityId", "viewer-footer")
        .maybe(mute)
        .maybe(thumbs(viewing))
}

fn pages(viewing: &Viewing, size: (f64, f64)) -> Node {
    let place = i32::try_from(viewing.place).unwrap_or_default();
    let shown = viewing
        .media
        .iter()
        .enumerate()
        .map(|(place, seen)| content(seen, place, viewing, size));

    filling("hscroll")
        .set("paging", true)
        .set("accessibilityId", "viewer-pages")
        .set(
            "page",
            Prop::Map(vec![
                ("seq", place.into()),
                ("index", place.into()),
                ("animated", true.into()),
            ]),
        )
        .with(
            node("view")
                .set("direction", "row")
                .set("height", "fill")
                .all(shown),
        )
}

impl Composer<'_> {
    /// Puts the full-screen viewer in place of the screen it opened from.
    pub fn viewer(&mut self, viewing: &Viewing) {
        let Some(root) = id_of(self.tree) else {
            return;
        };

        let person = self.writing().person(&viewing.author);
        let context = viewing.message.as_ref().map_or_else(
            || person.username.clone(),
            |message| self.writing().clock.short(sent_at(message)),
        );
        let bars = (!viewing.is_bare).then(|| [header(viewing, &person, context), footer(viewing)]);
        let screen = filling("stack")
            .set("background", BLACK)
            .with(pages(viewing, self.view.screen))
            .all(bars.into_iter().flatten());
        let shown = self.writer.create(&screen);

        self.writer.children(root, &[shown]);
        self.update(Some(self.tree), &[]);
    }
}
