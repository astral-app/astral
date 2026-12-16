use crate::ink;
use crate::node::{Node, Prop, node};
use crate::text::label;

fn icon(uri: &str, tint: u32) -> Node {
    node("image")
        .set("uri", uri)
        .set("width", 16.0)
        .set("height", 16.0)
        .set("tint", tint)
}

fn words(name: &str) -> Node {
    let person = vec![
        ("text", name.into()),
        ("weight", 600.into()),
        ("color", ink::NORMAL.into()),
    ];

    node("text")
        .set(
            "spans",
            Prop::List(vec![
                Prop::Map(vec![("text", "Replying to ".into())]),
                Prop::Map(person),
            ]),
        )
        .set("color", ink::PRIMARY)
        .set("fontSize", 14.0)
        .set("fontWeight", 400)
        .set("lineHeight", 18.0)
        .set("lineHeightExact", true)
        .set("maxLines", 1)
        .set("minWidth", 0.0)
        .set("shrink", true)
        .set("accessibilityLabel", format!("Replying to {name}"))
}

fn mention() -> Node {
    node("view")
        .set("direction", "row")
        .set("gap", 2.0)
        .set("align", "center")
        .set("accessibilityLabel", "Mention")
        .set("accessibilityId", "composer.reply_mention")
        .with(icon("res://rn_ic_mention_24px", ink::MENTIONS))
        .with(label("ON", 14.0, 600, 18.0, ink::MENTIONS))
}

fn cancel() -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", "Cancel reply")
        .set("accessibilityId", "composer.context.cancel")
        .on(&["press"])
        .with(icon("res://rn_ic_close_circle_24px", ink::SUBTLE))
}

pub fn bar(name: &str) -> [Node; 2] {
    let line = node("view")
        .set("width", 1.0)
        .set("background", ink::LINE)
        .set("align", "stretch");
    let controls = node("view")
        .set("direction", "row")
        .set("gap", 14.0)
        .set("align", "stretch")
        .set("justify", "end")
        .with(mention())
        .with(line)
        .with(cancel());
    let row = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 8.0, 12.0, 8.0])
        .set("gap", 8.0)
        .set("align", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("minWidth", 0.0)
                .set("flex", 1.0)
                .set("align", "center")
                .with(words(name)),
        )
        .with(controls);

    [
        node("view")
            .set("direction", "column")
            .set("width", "fill")
            .set("background", ink::CONTEXT)
            .set("align", "stretch")
            .with(row),
        node("view")
            .set("height", 1.0)
            .set("width", "fill")
            .set("background", ink::CARD_LINE)
            .set("align", "stretch"),
    ]
}
