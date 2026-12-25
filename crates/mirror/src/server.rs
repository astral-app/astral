use std::collections::BTreeSet;

use crate::compose::{Composer, all, children, id_of, prop};
use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Channel, InVoice, Person, Server, Snapshot};
use crate::unread::badge;
use serde_json::Value;

const SUGGESTIONS: &str = "Join communities";
const MUTED_OPACITY: f64 = 0.3;
pub const SERVER_ID: &str = "1575508337838006282";

fn icon(name: &str, size: f64, tint: u32) -> Node {
    node("image")
        .set("uri", format!("res://{name}"))
        .set("width", size)
        .set("height", size)
        .set("tint", tint)
}

fn exact(text: &str, size: f64, weight: i32, line: f64, color: u32) -> Node {
    node("text")
        .set("text", text)
        .set("color", color)
        .set("fontSize", size)
        .set("fontWeight", weight)
        .set("lineHeight", line)
        .set("lineHeightExact", true)
        .set("maxLines", 1)
}

pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut shown = String::with_capacity(digits.len() + digits.len() / 3);

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            shown.push(',');
        }

        shown.push(digit);
    }

    shown
}

pub fn members(server: &Server) -> String {
    format!("{} Members", grouped(server.members))
}

pub fn channel_icon(channel: &Channel) -> &'static str {
    match channel.kind.as_str() {
        "announcement" if channel.private => "ic_mana_announcements_lock",
        "voice" if channel.private => "ic_mana_voice_lock",
        "stage" if channel.private => "ic_mana_stage_lock",
        "forum" if channel.private => "ic_mana_forum_lock",
        "text" if channel.private => "ic_mana_text_lock",
        "announcement" => "ic_mana_announcements",
        "voice" => "ic_mana_voice_normal",
        "stage" => "ic_mana_stage",
        "forum" => "ic_mana_forum",
        "post" => "ic_mana_chat",
        "thread" => "ic_mana_thread",
        _ if channel.name == "rules" => "ic_mana_book_check",
        _ => "ic_mana_text",
    }
}

pub fn channel_row(channel: &Channel, selected: bool) -> Node {
    let is_unread = channel.unread && !channel.muted;

    let (tint, color) = if selected || is_unread {
        (ink::PRIMARY, ink::PRIMARY)
    } else {
        (ink::CHANNEL_ICON, ink::MUTED)
    };

    let weight = if is_unread && !selected { 600 } else { 500 };
    let dot = is_unread.then(|| {
        node("stack")
            .set("absolute", true)
            .set("gravity", "center_vertical|start")
            .set("margin", [-4.0, 0.0, 0.0, 0.0])
            .set("width", 8.0)
            .set("height", 8.0)
            .set("background", ink::PRIMARY)
            .set("radius", 9999.0)
    });
    let row = node("view")
        .set(
            "accessibilityId",
            format!("navigation.channel:{}", channel.id),
        )
        .set("accessibilityKeepsChildren", true)
        .set(
            "accessibilityLabel",
            format!("{} ({} channel)", channel.name, channel.kind),
        )
        .set("accessibilitySelected", selected)
        .set("align", "center")
        .set("direction", "row")
        .set("margin", [8.0, 0.0, 8.0, 0.0])
        .set("minHeight", 38.0)
        .set("padding", [8.0, 8.0, 8.0, 8.0])
        .set("pressFeedback", "none")
        .set("radius", 8.0)
        .set("role", "button")
        .set("width", "fill")
        .with(icon(channel_icon(channel), 18.0, tint).set("margin", [0.0, 0.0, 8.0, 0.0]))
        .with(exact(&channel.name, 16.0, weight, 22.0, color).set("flex", 1.0))
        .maybe(badge(channel.mentions));

    let row = if channel.muted && !selected {
        row.set("opacity", MUTED_OPACITY)
    } else if selected {
        row.set("background", ink::SELECTED)
    } else {
        row
    };

    node("stack")
        .set("padding", [0.0, 0.3333, 0.0, 0.3333])
        .set("width", "fill")
        .maybe(dot)
        .with(row)
}

fn in_voice_row(person: &Person, state: &InVoice) -> Node {
    let live = state.live.then(|| {
        node("view")
            .set("padding", [6.0, 1.0, 6.0, 1.0])
            .set("margin", [4.0, 0.0, 0.0, 0.0])
            .set("background", ink::PING)
            .set("radius", 8.0)
            .set("align", "center")
            .with(exact("LIVE", 11.0, 700, 14.0, ink::WHITE))
    });

    let sign = |shown: bool, name: &str| {
        shown.then(|| icon(name, 16.0, ink::MUTED).set("margin", [4.0, 0.0, 0.0, 0.0]))
    };

    let state_text = [
        (state.muted, ", muted"),
        (state.deafened, ", deafened"),
        (state.live, ", live"),
    ]
    .into_iter()
    .filter_map(|(shown, text)| shown.then_some(text))
    .collect::<String>();

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("width", "fill")
        .set("minHeight", 32.0)
        .set("padding", [42.0, 4.0, 16.0, 4.0])
        .set("role", "button")
        .set(
            "accessibilityId",
            format!("navigation.voice_user:{}", state.id),
        )
        .set("accessibilityLabel", format!("{}{state_text}", person.name))
        .with(
            picture(avatar_uri(person), 24.0, 24.0, 9999.0)
                .set("placeholder", "res://rn_default_avatar_0")
                .set("margin", [0.0, 0.0, 8.0, 0.0]),
        )
        .with(exact(&person.name, 14.0, 500, 18.0, ink::MUTED).set("flex", 1.0))
        .maybe(live)
        .maybe(sign(state.muted, "ic_mana_microphone_slash"))
        .maybe(sign(state.deafened, "ic_mana_headphones_slash"))
}

fn category_row(category: &Channel, collapsed: bool) -> Node {
    let arrow = if collapsed {
        "ic_mana_chevron_small_right"
    } else {
        "ic_mana_chevron_small_down"
    };

    node("view")
        .set("align", "stretch")
        .set("padding", [0.0, 12.0, 0.0, 4.0])
        .set("pressable", false)
        .set("width", "fill")
        .with(
            node("view")
                .set("accessibilityExpanded", !collapsed)
                .set(
                    "accessibilityId",
                    format!("navigation.category:{}", category.id),
                )
                .set("align", "center")
                .set("direction", "row")
                .set("longPressDuration", 500)
                .set("padding", [16.0, 4.0, 16.0, 4.0])
                .set("pressFeedback", "none")
                .set("role", "header")
                .set("width", "fill")
                .on(&["press", "longPress"])
                .with(exact(&category.name, 14.0, 600, 22.0, ink::SUBTLE).set("shrink", true))
                .with(icon(arrow, 12.0, ink::SUBTLE).set("margin", [4.0, 0.0, 0.0, 0.0])),
        )
}

fn boost_rows(tier: u8) -> [Node; 2] {
    let name = format!("ic_mana_boost_tier{}", tier.clamp(1, 3));
    let words = node("view")
        .set("width", "fill")
        .set("height", "fill")
        .set("splitContent", true)
        .set("direction", "row")
        .set("padding", [8.0, 8.0, 8.0, 8.0])
        .set("align", "center")
        .with(icon(&name, 18.0, ink::CHANNEL_ICON).set("margin", [0.0, 0.0, 8.0, 0.0]))
        .with(exact("Server Boosts", 16.0, 500, 22.0, ink::MUTED).set("flex", 1.0));
    let row = node("stack")
        .set("margin", [8.0, 0.0, 8.0, 0.0])
        .set("radius", 12.0)
        .set("role", "button")
        .set("accessibilityLabel", "Server Boosts")
        .set("accessibilitySelected", false)
        .set("accessibilityId", "guild.action:server_boosts")
        .set("accessible", true)
        .set("accessibilityKeepsChildren", true)
        .with(words);
    let line = node("view")
        .set("margin", [16.0, 8.0, 16.0, 8.0])
        .set("height", 1.0)
        .set("background", ink::LINE)
        .set("align", "stretch");

    [
        node("view")
            .set("direction", "column")
            .set("padding", [0.0, 0.3333, 0.0, 0.3333])
            .set("width", "fill")
            .set("align", "stretch")
            .with(row),
        node("view")
            .set("direction", "column")
            .set("width", "fill")
            .set("align", "stretch")
            .set("pressable", false)
            .with(line),
    ]
}

pub fn channel_rows(
    snapshot: &Snapshot,
    selected: &str,
    collapsed: &BTreeSet<String>,
) -> Vec<Node> {
    let channels = snapshot.channels.iter().flat_map(|channel| {
        let row = if channel.kind == "category" {
            category_row(channel, collapsed.contains(&channel.id))
        } else {
            channel_row(channel, channel.id == selected)
        };

        let people = snapshot.voices.get(&channel.id).into_iter().flatten();

        std::iter::once(row).chain(
            people
                .map(|state| in_voice_row(&snapshot.person(&state.id), state))
                .collect::<Vec<_>>(),
        )
    });

    snapshot
        .server
        .boost_tier
        .into_iter()
        .flat_map(boost_rows)
        .chain(channels)
        .collect()
}

pub fn rail_item(server: &Server, selected: bool) -> Node {
    let pill = node("stack")
        .set("absolute", true)
        .set("background", ink::PRIMARY)
        .set("gravity", "top|start")
        .set("height", 40.0)
        .set("width", 8.0)
        .set("radius", 4.0)
        .set("margin", [0.0, 6.0, 0.0, 0.0])
        .set("translateX", -4.0)
        .set("translateY", 4.0);
    let mark = server.icon.as_ref().map_or_else(
        || {
            node("view")
                .set("background", ink::TILE)
                .set("margin", [12.0, 6.0, 0.0, 0.0])
        },
        |uri| {
            node("image")
                .set("uri", uri.as_str())
                .set("margin", [12.0, 6.0, 0.0, 0.0])
        },
    );
    let mark = mark
        .set("width", 48.0)
        .set("height", 48.0)
        .set("radius", 12.0);

    node("stack")
        .set("accessibilityId", format!("navigation.server:{SERVER_ID}"))
        .set("accessibilityKeepsChildren", true)
        .set("accessibilityLabel", format!(" {}", server.name))
        .set("accessibilityHint", "Actions available")
        .set("accessibilitySelected", selected)
        .set("height", 60.0)
        .set("width", 72.0)
        .set("role", "button")
        .set("on", Prop::List(vec!["accessibilityAction".into()]))
        .maybe(selected.then_some(pill))
        .with(mark)
}

fn rail_tile(label: &str, mark: Node) -> Node {
    node("stack")
        .set("accessibilityLabel", label)
        .set("accessibilitySelected", false)
        .set("height", 60.0)
        .set("width", 72.0)
        .set("role", "button")
        .with(
            node("view")
                .set("direction", "row")
                .set("width", 48.0)
                .set("height", 48.0)
                .set("margin", [12.0, 6.0, 0.0, 0.0])
                .set("align", "center")
                .set("justify", "center")
                .set("background", ink::TILE)
                .set("radius", 12.0)
                .with(mark),
        )
}

pub fn rail_top() -> [Node; 3] {
    let divider = node("view")
        .set("direction", "row")
        .set("align", "stretch")
        .set("margin", [0.0, 6.0, 0.0, 6.0])
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", 72.0)
        .with(
            node("view")
                .set("background", ink::RAIL_DIVIDER)
                .set("height", 1.0)
                .set("width", "fill"),
        );

    [
        rail_tile("Direct Messages", icon("ic_mana_chat", 24.0, ink::SUBTLE))
            .set("accessibilityId", "navigation.messages"),
        rail_tile("Favorites", icon("ic_mana_star", 24.0, ink::SUBTLE)),
        divider,
    ]
}

pub fn add_server() -> Node {
    rail_tile(
        "Add a Server",
        icon("ic_mana_circle_plus", 24.0, ink::SUBTLE),
    )
    .set("accessibilityId", "navigation.add_server")
}

impl Composer<'_> {
    pub fn add_server_page(&mut self) {
        let tree = self.tree;

        let Some(list) = all(tree, &|node| {
            node["kind"] == "list" && !all(node, &is_suggestions_header).is_empty()
        })
        .pop() else {
            return;
        };

        let Some(first) = children(list).next() else {
            return;
        };

        for holder in all(first, &|node| children(node).any(is_suggestions_header)) {
            let kept: Vec<i32> = children(holder)
                .filter(|part| !is_suggestions_header(part))
                .filter_map(id_of)
                .collect();

            if let Some(id) = id_of(holder) {
                self.writer.children(id, &kept);
            }
        }

        self.fill(list, id_of(first).into_iter().collect(), &[]);
    }
}

fn is_suggestions_header(node: &Value) -> bool {
    children(node).any(|part| prop(part, "text") == SUGGESTIONS)
}
