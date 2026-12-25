use crate::ink;
use crate::message::{avatar_uri, name_color, name_weight, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Channel, Person, ServerTag};
use crate::text::label;
use std::cmp::Reverse;
use std::collections::BTreeMap;

pub const ABOUT_HEIGHT: f64 = 89.0;

pub const UNDERLINE: &str = "#798df9ff";
pub const UNDERLINE_WIDTH: f64 = 59.0;

const ONLINE: &str = "Online";
const FACE: f64 = 32.0;
const ROW: f64 = 56.0;
const CORNER: f64 = 12.0;
const PLATE_WIDTH: f64 = 298.667;

pub fn kind(channel: &Channel) -> &'static str {
    match channel.kind.as_str() {
        "announcement" => "Announcement Channel",
        "forum" => "Forum Channel",
        "voice" => "Voice Channel",
        _ => "Text Channel",
    }
}

pub fn topic(text: &str) -> Node {
    node("view")
        .set("width", "fill")
        .set("clip", true)
        .set("align", "stretch")
        .with(
            label(text, 14.0, 500, 18.0, ink::SUBTLE)
                .set("maxLines", 1)
                .set("padding", [0.0, 5.0, 0.0, 5.0])
                .set("width", "fill"),
        )
}

fn icon(uri: &str, width: f64, height: f64, tint: u32) -> Node {
    node("image")
        .set("uri", uri)
        .set("width", width)
        .set("height", height)
        .set("tint", tint)
        .set("scale", "fit")
}

fn invite() -> Node {
    let face = node("view")
        .set("direction", "row")
        .set("width", FACE)
        .set("height", FACE)
        .set("align", "center")
        .set("justify", "center")
        .with(icon("res://ic_mana_group_plus", 24.0, 24.0, ink::PRIMARY));
    let row = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("width", "fill")
        .set("minHeight", ROW)
        .set("gap", 12.0)
        .set("align", "center")
        .with(face)
        .with(label("Invite Members", 16.0, 500, 20.0, ink::PRIMARY).set("flex", 1.0))
        .with(
            icon("res://ic_mana_chevron_small_right", 12.0, 24.0, ink::SUBTLE)
                .set("margin", [8.0, 0.0, 8.0, 0.0]),
        );

    node("view")
        .set("padding", [16.0, 24.0, 16.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [1.0, 1.0, 1.0, 1.0])
                .set("width", "fill")
                .set("background", ink::LINE)
                .set("radius", CORNER)
                .set("borderColor", ink::CARD_LINE)
                .set("borderWidth", 1.0)
                .set("align", "stretch")
                .set("role", "button")
                .set("accessibilityLabel", "Invite Members")
                .with(row),
        )
}

fn heading(name: &str, count: usize) -> Node {
    node("view")
        .set("padding", [16.0, 24.0, 16.0, 0.0])
        .set("minHeight", 50.0)
        .set("align", "stretch")
        .with(label(
            format!("{name} \u{2014} {count}"),
            16.0,
            500,
            20.0,
            ink::SUBTLE,
        ))
}

fn face(person: &Person) -> Node {
    let decoration = person.decoration.as_deref().map(|worn| {
        picture(worn, 38.0, 38.0, 0.0)
            .set("absolute", true)
            .set("scale", "fit")
    });

    node("stack")
        .set("margin", [-3.0, -3.0, -3.0, -3.0])
        .set("width", 38.0)
        .set("height", 38.0)
        .with(
            picture(avatar_uri(person), FACE, FACE, 9999.0)
                .set("absolute", true)
                .set("gravity", "top|start")
                .set("margin", [3.0, 3.0, 0.0, 0.0]),
        )
        .maybe(decoration)
}

fn server_chip(tag: &ServerTag) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [4.0, 1.0, 4.0, 1.0])
        .set("gap", 2.0)
        .set("align", "center")
        .set("background", ink::SELECTED)
        .set("radius", 4.0)
        .maybe(
            tag.badge
                .as_deref()
                .map(|badge| picture(badge, 12.0, 12.0, 0.0)),
        )
        .with(label(tag.name.clone(), 12.0, 600, 16.0, ink::NORMAL))
}

fn app_chip(verified: bool) -> Node {
    let check =
        verified.then(|| icon("res://ic_mana_checkmark_small_bold", 16.0, 16.0, ink::WHITE));
    let start = if verified { 1.0 } else { 4.0 };

    node("view")
        .set("direction", "row")
        .set("padding", [start, 0.0, 4.0, 0.0])
        .set("gap", 1.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::BLURPLE)
        .set("radius", 4.0)
        .maybe(check)
        .with(label("APP", 12.0, 600, 16.0, ink::WHITE))
}

fn names(person: &Person) -> Node {
    let name = node("text")
        .set("text", person.name.clone())
        .set("color", name_color(person))
        .set("fontSize", 16.0)
        .set("fontWeight", name_weight(person))
        .set("maxLines", 1)
        .set("shrink", true);

    node("view")
        .set("direction", "row")
        .set("gap", 4.0)
        .set("flex", 1.0)
        .set("align", "center")
        .with(name)
        .maybe(person.tag.as_ref().map(server_chip))
        .maybe(person.bot.then(|| app_chip(person.verified)))
}

fn plate(uri: &str) -> Node {
    node("stack")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("width", "fill")
        .set("height", "fill")
        .set("clip", true)
        .with(
            picture(uri, PLATE_WIDTH, ROW, 0.0)
                .set("absolute", true)
                .set("gravity", "top|end")
                .set("opacity", 0.6),
        )
}

fn member(id: &str, person: &Person, first: bool, last: bool) -> Node {
    let end = if person.nameplate.is_some() {
        52.0
    } else {
        12.0
    };

    let row = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 0.0, end, 0.0])
        .set("width", "fill")
        .set("height", ROW)
        .set("gap", 12.0)
        .set("align", "center")
        .set("role", "button")
        .set("accessibilityLabel", person.name.clone())
        .set("accessibilityId", format!("channel.details.member:{id}"))
        .with(node("view").set("align", "stretch").with(face(person)))
        .with(match &person.doing {
            None => names(person),
            Some(doing) => node("view")
                .set("direction", "column")
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(names(person).set("flex", Prop::Unset))
                .with(label(doing.clone(), 12.0, 400, 16.0, ink::SUBTLE).set("maxLines", 1)),
        });
    let line = node("view")
        .set("padding", [56.0, 0.0, 0.0, 0.0])
        .set("margin", [0.0, -1.0, 0.0, 0.0])
        .set("width", "fill")
        .set("height", 1.0)
        .set("align", "stretch")
        .with(
            node("view")
                .set("width", "fill")
                .set("height", "fill")
                .set("background", ink::LINE)
                .set("align", "stretch"),
        );
    let rounded = |edge: bool| if edge { CORNER } else { 0.0 };

    node("view")
        .set("margin", [16.0, 0.0, 16.0, 0.0])
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "column")
                .set("width", "fill")
                .set("align", "start")
                .set("background", ink::TILE_FAINT)
                .set("radiusTopLeft", rounded(first))
                .set("radiusTopRight", rounded(first))
                .set("radiusBottomLeft", rounded(last))
                .set("radiusBottomRight", rounded(last))
                .set("clip", true)
                .with(
                    node("stack")
                        .set("width", "fill")
                        .maybe(person.nameplate.as_deref().map(plate))
                        .with(row),
                )
                .maybe((!last).then_some(line)),
        )
}

type Group<'a> = (&'a str, Vec<(&'a String, &'a Person)>);

pub fn rows(people: &BTreeMap<String, Person>) -> Vec<Node> {
    let mut groups: BTreeMap<Reverse<i64>, Group> = BTreeMap::new();

    for (id, person) in people {
        let (position, name) = person
            .group
            .as_ref()
            .map_or((i64::MIN, ONLINE), |group| (group.position, &group.name));

        groups
            .entry(Reverse(position))
            .or_insert_with(|| (name, Vec::new()))
            .1
            .push((id, person));
    }

    let mut rows = vec![invite()];

    for (name, mut members) in groups.into_values() {
        members.sort_by_key(|(_, person)| person.name.to_lowercase());
        rows.push(heading(name, members.len()));

        let last = members.len() - 1;

        rows.extend(
            members
                .iter()
                .enumerate()
                .map(|(index, (id, person))| member(id, person, index == 0, index == last)),
        );
    }

    rows
}
