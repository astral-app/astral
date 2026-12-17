use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, node};
use crate::snapshot::{Person, Reaction};
use crate::text::{emoji_uri, label};

const ROW: f64 = 48.0;

pub fn name(reaction: &Reaction) -> String {
    if reaction.image.is_some() {
        return format!(":{}:", reaction.emoji);
    }

    reaction.emoji.clone()
}

pub fn chip(reaction: &Reaction, picked: bool) -> Node {
    let uri = reaction
        .image
        .clone()
        .unwrap_or_else(|| emoji_uri(&reaction.emoji));

    node("view")
        .set("direction", "row")
        .set("padding", [8.0, 8.0, 8.0, 8.0])
        .set("margin", [8.0, 8.0, if picked { 8.0 } else { 0.0 }, 10.0])
        .set("gap", 8.0)
        .set("align", "center")
        .set("background", if picked { ink::SELECTED } else { 0 })
        .set("radius", 8.0)
        .set("role", "tab")
        .set("accessibilityLabel", name(reaction))
        .set("accessibilitySelected", picked)
        .on(&["press"])
        .with(picture(&uri, 24.0, 24.0, 0.0).set("scale", "fit"))
        .with(label(
            reaction.count.to_string(),
            16.0,
            600,
            20.0,
            ink::PRIMARY,
        ))
}

fn row() -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [16.0, 12.0, 16.0, 0.0])
        .set("width", "fill")
        .set("height", ROW)
        .set("align", "start")
}

pub fn person(person: &Person) -> Node {
    row().with(
        node("view")
            .set("direction", "row")
            .set("flex", 1.0)
            .set("align", "center")
            .with(picture(avatar_uri(person), 30.0, 30.0, 9999.0))
            .with(
                label(person.name.clone(), 16.0, 600, 20.0, ink::PRIMARY)
                    .set("margin", [26.0, 0.0, 0.0, 0.0])
                    .set("flex", 1.0),
            ),
    )
}

pub fn others(count: usize) -> Node {
    let plural = if count == 1 { "" } else { "s" };

    row().with(
        label(
            format!("and {count} other{plural}"),
            14.0,
            500,
            18.0,
            ink::SUBTLE,
        )
        .set("margin", [56.0, 6.0, 0.0, 0.0]),
    )
}
