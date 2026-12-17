use crate::compose::{Composer, children, id_of, named, of_kind};
use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, Prop, node};
use crate::server::channel_icon;
use crate::snapshot::{Channel, Person, Snapshot};
use crate::text::label;
use serde_json::Value;

const PICKER: &str = "destination-picker";
const PREVIEW: &str = "forward-preview-message";
const CORNER: f64 = 12.0;
const TICK_LINE: u32 = 0xa397_979f;
const TICK_FILL: u32 = 0x1400_0000;

struct Destination {
    id: String,
    name: String,
    about: String,
    spoken: String,
    face: Node,
}

fn status_icon(status: &str) -> &'static str {
    match status {
        "online" => "res://rn_status_online",
        "idle" => "res://rn_status_idle",
        "dnd" => "res://rn_status_dnd",
        _ => "res://rn_status_offline",
    }
}

fn person(id: &str, person: &Person, status: &str) -> Destination {
    let badge = node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("paddingBox", true)
        .set("gravity", "bottom|end")
        .set("margin", [0.0, 0.0, -3.0, -3.0])
        .set("width", 16.0)
        .set("height", 16.0)
        .set("align", "center")
        .set("justify", "center")
        .with(picture(status_icon(status), 10.0, 10.0, 0.0).set("scale", "stretch"));
    let face = node("stack")
        .set("width", 32.0)
        .set("height", 32.0)
        .with(
            picture(avatar_uri(person), 32.0, 32.0, 9999.0).set(
                "clipOutline",
                Prop::Map(vec![
                    ("circle", true.into()),
                    (
                        "holes",
                        Prop::List(vec![Prop::List(vec![
                            27.0.into(),
                            27.0.into(),
                            8.0.into(),
                        ])]),
                    ),
                ]),
            ),
        )
        .with(badge);

    Destination {
        id: format!("user:{id}"),
        name: person.name.clone(),
        about: person.username.clone(),
        spoken: format!("{}, {}", person.name, person.username),
        face,
    }
}

fn channel(channel: &Channel, snapshot: &Snapshot) -> Destination {
    let server = &snapshot.server;
    let icon = server.icon.as_deref().map_or_else(
        || {
            node("view")
                .set("width", 24.0)
                .set("height", 24.0)
                .set("background", ink::SELECTED)
                .set("radius", 8.0)
        },
        |icon| picture(icon, 24.0, 24.0, 8.0),
    );
    let kind = node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("paddingBox", true)
        .set("gravity", "top|start")
        .set("margin", [12.0, 12.0, 0.0, 0.0])
        .set("width", 20.0)
        .set("height", 20.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::SELECTED)
        .set("radius", 9999.0)
        .with(
            picture(&format!("res://{}", channel_icon(channel)), 12.0, 12.0, 0.0)
                .set("tint", ink::SUBTLE),
        );

    Destination {
        id: format!("text_channel:{}", channel.id),
        name: channel.name.clone(),
        about: server.name.clone(),
        spoken: format!("{}, {}", channel.name, server.name),
        face: node("stack")
            .set("width", 32.0)
            .set("height", 32.0)
            .set("accessibilityHidden", true)
            .with(icon)
            .with(kind),
    }
}

fn tick(picked: bool) -> Node {
    node("view")
        .set("margin", [18.0, 0.0, 0.0, 0.0])
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("width", 24.0)
                .set("height", 24.0)
                .set("align", "center")
                .set("justify", "center")
                .set("background", if picked { ink::BLURPLE } else { TICK_FILL })
                .set("radius", 4.0)
                .set("borderColor", if picked { ink::BLURPLE } else { TICK_LINE })
                .set("borderWidth", 1.2)
                .with(
                    picture("res://ic_mana_checkmark_small_bold", 20.0, 20.0, 0.0)
                        .set("tint", ink::WHITE)
                        .set("scale", "fit")
                        .set("opacity", if picked { 1.0 } else { 0.0 }),
                ),
        )
}

fn row(shown: Destination, picked: bool, first: bool, last: bool) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(label(shown.name, 16.0, 600, 20.0, ink::PRIMARY).set("shrink", true))
        .with(label(shown.about, 12.0, 500, 16.0, ink::SUBTLE));
    let line = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", "fill")
        .set("height", 56.0)
        .set("align", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, 12.0, 0.0])
                .set("minWidth", 32.0)
                .set("align", "center")
                .set("justify", "center")
                .with(shown.face),
        )
        .with(words)
        .with(tick(picked));
    let mut button = node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("background", ink::TILE_FAINT);

    if first {
        button = button
            .set("radiusTopLeft", CORNER)
            .set("radiusTopRight", CORNER);
    }

    if last {
        button = button
            .set("radiusBottomLeft", CORNER)
            .set("radiusBottomRight", CORNER);
    }

    let button = button
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "switch")
        .set("accessibilityLabel", shown.spoken)
        .set("accessibilitySelected", picked)
        .set("accessibilityChecked", picked)
        .set("accessibilityId", format!("share.destination.{}", shown.id))
        .set("pressDelay", 130)
        .on(&["press"])
        .with(line);
    let divider = (!last).then(|| {
        node("view")
            .set("padding", [56.0, 0.0, 0.0, 0.0])
            .set("margin", [0.0, -1.0, 0.0, 0.0])
            .set("width", "fill")
            .set("height", 1.0)
            .set("align", "stretch")
            .with(
                node("view")
                    .set("width", "fill")
                    .set("height", 1.0)
                    .set("background", ink::LINE)
                    .set("align", "stretch"),
            )
    });

    node("view")
        .set("padding", [0.0, if first { 8.0 } else { 0.0 }, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(
            node("view")
                .set("padding", [16.0, 0.0, 16.0, 0.0])
                .set("width", "fill")
                .set("align", "stretch")
                .with(button)
                .maybe(divider),
        )
}

impl Composer<'_> {
    fn destinations(&self) -> Vec<Destination> {
        let query = self.view.forwarding.query.trim().to_lowercase();
        let writing = self.writing();
        let people = self
            .snapshot
            .directs
            .iter()
            .flat_map(|direct| direct.people.iter())
            .map(|id| person(id, &writing.contact(id), self.snapshot.status(id)));
        let channels = self
            .snapshot
            .channels
            .iter()
            .filter(|channel| channel.writable && channel.kind == "text")
            .map(|shown| channel(shown, self.snapshot));

        people
            .chain(channels)
            .filter(|shown| query.is_empty() || shown.spoken.to_lowercase().contains(&query))
            .collect()
    }

    pub fn forward_sheet(&mut self) {
        let tree = self.tree;
        let Some(sheet) = named(tree, PICKER) else {
            return;
        };
        let forwarding = self.view.forwarding.clone();
        let shown = self.destinations();
        let last = shown.len().saturating_sub(1);
        let rows: Vec<Node> = shown
            .into_iter()
            .enumerate()
            .map(|(place, shown)| {
                let picked = forwarding.picked.contains(&shown.id);

                row(shown, picked, place == 0, place == last)
            })
            .collect();

        if let Some(list) = of_kind(sheet, "list").first() {
            self.fill(list, Vec::new(), &rows);
        }

        self.update(
            named(sheet, "share.search"),
            &[("value", forwarding.query.into())],
        );
        self.update(
            named(sheet, "share-message"),
            &[("value", forwarding.note.into())],
        );
        self.forwarded_preview(sheet);

        if forwarding.picked.is_empty()
            && let Some(id) = id_of(sheet)
        {
            let kept: Vec<i32> = children(sheet)
                .filter(|part| named(part, "share-send").is_none())
                .filter_map(id_of)
                .collect();
            self.writer.children(id, &kept);
        }
    }

    fn forwarded_preview(&mut self, sheet: &Value) {
        let Some(message) = self.pressed_message() else {
            return;
        };
        let blocks: Vec<Node> = if message.content.is_empty() {
            vec![label("Tap to see message", 16.0, 400, 20.0, ink::SUBTLE)]
        } else {
            self.writing()
                .message(&message.content, false)
                .into_iter()
                .take(1)
                .map(|block| block.set("maxLines", 2))
                .collect()
        };

        self.replace(named(sheet, PREVIEW), &blocks);
    }
}
