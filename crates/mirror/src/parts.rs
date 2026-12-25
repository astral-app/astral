use crate::bots;
use crate::gallery;
use crate::ink;
use crate::message::{MEDIA_WIDTH, file, media};
use crate::node::{Node, node};
use crate::snapshot::{Beside, BotContainer, BotPart, BotSection, Divider, Message};
use crate::text::Writing;
use crate::viewer::source;

const RADIUS: f64 = 8.0;
const GAP: f64 = 8.0;
const INSET: f32 = 12.0;
const THUMBNAIL: f64 = 85.0;
const THUMBNAIL_RADIUS: f64 = 8.0;
const EDGE: f64 = 4.0;
const SMALL_SPACE: f64 = 0.0;
const LARGE_SPACE: f64 = 16.0;
const LINE: f64 = 1.0;
const BLUR: f64 = 24.0;

/// Draws the parts of one message, counting the pictures so each opens in the viewer.
struct Drawing<'a> {
    message: &'a Message,
    writing: &'a Writing<'a>,
    place: usize,
    width: f64,
}

fn column(gap: f64) -> Node {
    node("view")
        .set("direction", "column")
        .set("align", "start")
        .set("gap", gap)
        .set("width", "fill")
}

fn words(blocks: Vec<Node>) -> Node {
    node("view")
        .set("align", "stretch")
        .set("width", "fill")
        .all(blocks)
}

fn divider(shown: &Divider) -> Node {
    let space = if shown.is_large {
        LARGE_SPACE
    } else {
        SMALL_SPACE
    };

    let line = shown.is_drawn.then(|| {
        node("view")
            .set("width", "fill")
            .set("height", LINE)
            .set("background", ink::DIVIDER)
    });

    node("view")
        .set("direction", "column")
        .set("justify", "center")
        .set("width", "fill")
        .set("height", space.max(LINE))
        .maybe(line)
}

fn covered(shown: Node) -> Node {
    node("stack")
        .set("width", "fill")
        .set("clip", true)
        .with(shown.set("contentBlur", BLUR))
        .with(gallery::spoiler_cover())
}

impl Drawing<'_> {
    fn next(&mut self, count: usize) -> usize {
        let first = self.place;
        self.place += count;

        first
    }

    fn section(&mut self, shown: &BotSection) -> Node {
        let texts = column(4.0).set("flex", 1.0).all(
            shown
                .texts
                .iter()
                .map(|text| words(self.writing.part(text))),
        );

        let beside = match &shown.beside {
            Some(Beside::Button(button)) => Some(bots::button(&self.message.id, button)),
            Some(Beside::Picture(picture)) => {
                let opens = source(&self.message.id, self.next(1));

                Some(media(
                    picture,
                    &opens,
                    THUMBNAIL,
                    THUMBNAIL,
                    THUMBNAIL_RADIUS,
                ))
            }
            None => None,
        };

        node("view")
            .set("direction", "row")
            .set("align", "start")
            .set("gap", 12.0)
            .set("width", "fill")
            .with(texts)
            .maybe(beside)
    }

    fn container(&mut self, shown: &BotContainer, key: String) -> Node {
        let edge = shown.color.as_deref().and_then(|color| {
            Some(
                node("stack")
                    .set("absolute", true)
                    .set("gravity", "start")
                    .set("height", "fill")
                    .set("width", EDGE)
                    .set("background", ink::of(Some(color))?),
            )
        });
        let around = 2.0 * f64::from(INSET);
        self.width -= around;
        let parts = self.parts(&shown.parts, &key);
        self.width += around;
        let inside = column(GAP)
            .set("padding", [INSET, INSET, INSET, INSET])
            .all(parts);
        let is_covered = shown.is_spoiler && !self.writing.revealed.contains(&key);
        let inside = if is_covered { covered(inside) } else { inside };
        let card = node("stack")
            .set("width", "fill")
            .set("background", ink::TILE_FAINT)
            .set("borderColor", ink::LINE)
            .set("borderWidth", LINE)
            .set("borderCurve", "continuous")
            .set("radius", RADIUS)
            .set("clip", true)
            .with(inside)
            .maybe(edge);

        if is_covered {
            card.set("role", "button")
                .set("accessibilityLabel", "Spoiler")
                .set("accessibilityId", format!("{}{key}", gallery::SPOILER))
                .set("pressFeedback", "none")
                .on(&["press"])
        } else {
            card
        }
    }

    fn part(&mut self, shown: &BotPart, key: String) -> Node {
        match shown {
            BotPart::Controls(row) => bots::control_row(&self.message.id, row),
            BotPart::Words(text) => words(self.writing.part(text)),
            BotPart::Section(section) => self.section(section),
            BotPart::Pictures(items) => {
                let first = self.next(items.len());

                gallery::of_items(&self.message.id, first, items, self.width, self.writing)
            }
            BotPart::File(shared) => file(&shared.name).set("width", self.width),
            BotPart::Divider(shown) => divider(shown),
            BotPart::Container(container) => self.container(container, key),
        }
    }

    fn parts(&mut self, shown: &[BotPart], key: &str) -> Vec<Node> {
        shown
            .iter()
            .enumerate()
            .map(|(place, part)| self.part(part, format!("{key}.{place}")))
            .collect()
    }
}

/// What a bot built its message from, below what the message says itself.
pub fn drawn(message: &Message, writing: &Writing) -> Vec<Node> {
    let mut drawing = Drawing {
        message,
        writing,
        place: message.first_part_picture(),
        width: MEDIA_WIDTH,
    };

    drawing.parts(&message.parts, &format!("{}:part", message.id))
}
