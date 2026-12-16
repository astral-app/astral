use crate::ink;
use crate::node::{Node, node};
use crate::text::label;

const FOLLOW: &str = "Follow to get this channel's updates in your own server.";

fn words(text: &str) -> Node {
    node("text")
        .set("text", text)
        .set("color", ink::NORMAL)
        .set("fontSize", 14.0)
        .set("fontWeight", 600)
        .set("lineHeight", 18.0)
        .set("lineHeightExact", true)
}

fn button(name: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::BLURPLE)
        .set("radius", 8.0)
        .set("borderColor", ink::BUTTON_LINE)
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", "guard-action")
}

fn card(padding: [f32; 4], radius: f64, inside: Vec<Node>) -> Node {
    node("view")
        .set("direction", "column")
        .set("padding", padding)
        .set("width", "fill")
        .set("align", "stretch")
        .set("background", ink::CARD)
        .set("radius", radius)
        .set("borderColor", ink::CARD_LINE)
        .set("borderWidth", 1.0)
        .all(inside)
}

pub fn follow() -> Node {
    let action = button("Follow")
        .set("padding", [13.0, 7.0, 13.0, 7.0])
        .set("width", "fill")
        .set("minWidth", 32.0)
        .set("minHeight", 32.0)
        .with(label("Follow", 14.0, 600, 18.0, ink::WHITE));

    card(
        [13.0, 17.0, 13.0, 1.0],
        16.0,
        vec![
            words(FOLLOW).set("textAlign", "center"),
            node("view")
                .set("margin", [0.0, 16.0, 0.0, 16.0])
                .set("width", "fill")
                .set("align", "stretch")
                .with(action),
        ],
    )
}

pub fn done_reading(next_id: &str, next_name: &str) -> Node {
    let text = format!("Done reading? Check out #{next_name}.");
    let arrow = button("Explore")
        .set("padding", [7.0, 7.0, 7.0, 7.0])
        .set("minWidth", 38.0)
        .set("minHeight", 38.0)
        .with(
            node("image")
                .set("uri", "res://ic_mana_arrow_small_right")
                .set("width", 24.0)
                .set("height", 24.0)
                .set("tint", ink::WHITE),
        );
    let row = node("view")
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("direction", "row")
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("align", "center")
        .set("background", ink::CARD_SHEEN)
        .set("radius", 12.0)
        .set("role", "button")
        .set("accessibilityLabel", format!("{text}, Explore"))
        .set("accessibilityId", format!("navigation.channel:{next_id}"))
        .on(&["press"])
        .with(
            node("view")
                .set("direction", "column")
                .set("minWidth", 0.0)
                .set("flex", 1.0)
                .set("align", "start")
                .with(words(&text)),
        )
        .with(
            node("view")
                .set("margin", [18.0, 0.0, 0.0, 0.0])
                .set("align", "stretch")
                .with(arrow),
        );

    card([1.0, 1.0, 1.0, 1.0], 12.0, vec![row])
}

pub fn floating(card: Node) -> [Node; 2] {
    [
        node("view").set("width", "fill").set("height", 25.33),
        node("view")
            .set("direction", "column")
            .set("padding", [12.0, 0.0, 12.0, 42.0])
            .set("width", "fill")
            .set("align", "stretch")
            .with(card),
    ]
}
