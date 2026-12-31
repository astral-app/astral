use crate::clock::{Clock, sent_at};
use crate::compose::ME;
use crate::ink;
use crate::message::picture;
use crate::node::{Node, node};
use crate::snapshot::Message;
use crate::text::label;

pub const NEW_LINE: &str = "new-messages";
pub const TO_NEW: &str = "message.new.jump";
const MOST_COUNTED: u64 = 99;
const JUMP_FILL: u32 = 0xff07_2c4b;
const JUMP_EDGE: u32 = 0x0a97_979f;
const JUMP_TINT: u32 = 0xffab_acb2;

fn number(id: &str) -> u64 {
    id.parse().unwrap_or_default()
}

/// The messages nobody read before the channel was opened. Writing something reads them all.
pub fn unseen<'a>(messages: &'a [Message], read_to: Option<&str>) -> &'a [Message] {
    let Some(read_to) = read_to.map(number) else {
        return &[];
    };

    let first = messages
        .iter()
        .position(|message| number(&message.id) > read_to)
        .unwrap_or(messages.len());
    let unseen = &messages[first..];

    if unseen.iter().any(|message| message.author == ME) {
        &[]
    } else {
        unseen
    }
}

pub fn badge(mentions: u64) -> Option<Node> {
    let shown = if mentions > MOST_COUNTED {
        format!("{MOST_COUNTED}+")
    } else {
        mentions.to_string()
    };

    (mentions > 0).then(|| {
        node("view")
            .set("direction", "row")
            .set("align", "center")
            .set("justify", "center")
            .set("padding", [4.0, 0.0, 4.0, 0.0])
            .set("minWidth", 16.0)
            .set("minHeight", 16.0)
            .set("radius", 8.0)
            .set("background", ink::PING)
            .set(
                "accessibilityLabel",
                format!("{mentions} mention{}", if mentions == 1 { "" } else { "s" }),
            )
            .with(label(shown, 12.0, 600, 16.0, ink::WHITE))
    })
}

pub fn new_line(date: Option<String>) -> Node {
    let line = || {
        node("view")
            .set("height", 1.0)
            .set("flex", 1.0)
            .set("background", ink::PING)
    };

    let said = date.as_ref().map_or_else(
        || "New messages".to_owned(),
        |date| format!("New messages, {date}"),
    );

    node("view")
        .set("key", NEW_LINE)
        .set("direction", "row")
        .set("padding", [9.0, 16.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "center")
        .set("pressFeedback", "none")
        .set("role", "text")
        .set("accessibilityLabel", said)
        .set("accessible", true)
        .with(line())
        .all(date.into_iter().flat_map(|date| {
            [
                label(date, 12.0, 600, 16.008, ink::PING).set("margin", [9.0, 0.0, 9.0, 0.0]),
                line(),
            ]
        }))
        .with(
            node("view")
                .set("padding", [4.0, 0.0, 4.0, 0.0])
                .set("radius", 4.0)
                .set("background", ink::PING)
                .with(label("NEW", 10.0, 700, 14.0, ink::WHITE)),
        )
}

pub fn bar(unseen: &[Message], clock: Clock<'_>) -> Option<Node> {
    let first = unseen.first()?;
    let sent = sent_at(&first.id);

    let since = if clock.day(sent) == clock.day(clock.now_ms) {
        clock.time(sent)
    } else {
        clock.date(sent)
    };

    let words = format!(
        "{} new message{} since {since}",
        unseen.len(),
        if unseen.len() == 1 { "" } else { "s" }
    );

    Some(
        node("view")
            .set("absolute", true)
            .set("gravity", "top|start")
            .set("direction", "row")
            .set("align", "center")
            .set("width", "fill")
            .set("margin", [8.0, 8.0, 8.0, 0.0])
            .set("padding", [12.0, 6.0, 12.0, 6.0])
            .set("radius", 8.0)
            .set("background", ink::BLURPLE)
            .set("role", "button")
            .set("accessibilityLabel", words.clone())
            .set("accessibilityId", TO_NEW)
            .on(&["press"])
            .with(label(words, 14.0, 600, 18.0, ink::WHITE).set("flex", 1.0))
            .with(picture("res://ic_mana_arrow_large_up", 16.0, 16.0, 0.0).set("tint", ink::WHITE)),
    )
}

pub fn jump_to_present() -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("width", 40.0)
        .set("height", 40.0)
        .set("padding", [1.0, 1.0, 1.0, 1.0])
        .set("radius", 8.0)
        .set("background", JUMP_FILL)
        .set("borderColor", JUMP_EDGE)
        .set("borderWidth", 1.0)
        .set("role", "button")
        .set("accessibilityLabel", "Jump To Present")
        .on(&["press"])
        .with(picture("res://ic_mana_arrow_large_down", 20.0, 20.0, 0.0).set("tint", JUMP_TINT))
}
