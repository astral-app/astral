use core::ffi::{c_char, c_int};

use serde_json::Value;

use super::decorate::{
    AstralTag, TAG_BARS, TAG_ICON, TAG_ORIGINAL_POSTER, TAG_TEXT, build_tag, wire_allocate_node,
};

use super::insert::{
    ABSOLUTE, ALIGN, ANIMATED, AstralInsertNode, BACKGROUND, BOLD, COLOR, COVER, FILL, FILL_HEIGHT,
    FIXED, FONT_SIZE, HEIGHT, INSERT_CAPACITY, INSERT_HSCROLL, INSERT_IMAGE, INSERT_INPUT,
    INSERT_LOTTIE, INSERT_NATIVE, INSERT_PLAYER, INSERT_SLIDER, INSERT_TEXT, INSERT_VIEW, JUSTIFY,
    MARGIN, MUTED, NativeProps, PADDING, RADIUS, ROW, TINT, WIDTH, put_node,
};

use super::out::{Out, PropertyOut};
use super::properties;
use astral_base::enums::{Align, InsertNodeType, Justify};

const TOP_LEVEL: c_int = -1;
const EDGE_COUNT: usize = 4;
const MAX_TAGS: usize = 8;
const DEFAULT_PILL: u32 = 0xFF58_65F2;
const DEFAULT_PILL_TEXT: u32 = 0xFFFF_FFFF;
const AUTHOR_COLOR: u32 = 0xFFF2_F3F5;
const PREVIEW_ACTION: &str = "astral.preview.";

fn write(field: &mut [c_char], text: &str) {
    let length = text.len().min(field.len().saturating_sub(1));

    for (slot, byte) in field.iter_mut().zip(&text.as_bytes()[..length]) {
        *slot = *byte as c_char;
    }

    field[length] = 0;
}

fn color(spec: &Value, name: &str) -> Option<u32> {
    spec[name]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
}

fn number(spec: &Value, name: &str, minimum: f64, maximum: f64) -> Option<f64> {
    spec[name]
        .as_f64()
        .filter(|value| (minimum..=maximum).contains(value))
}

fn quad(spec: &Value, name: &str) -> Option<[f32; 4]> {
    let edge = |value: &Value| {
        value
            .as_f64()
            .filter(|edge| (-64.0..=64.0).contains(edge))
            .map(|edge| edge as f32)
    };

    match &spec[name] {
        Value::Array(edges) if edges.len() == EDGE_COUNT => {
            let read: Vec<f32> = edges.iter().filter_map(edge).collect();
            read.try_into().ok()
        }
        value => edge(value).map(|edge| [edge; 4]),
    }
}

fn flag(spec: &Value, name: &str) -> bool {
    spec[name].as_bool() == Some(true)
}

fn text(spec: &Value, name: &str) -> Option<String> {
    spec[name]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn insert_kind(spec: &Value) -> c_int {
    match spec["type"].as_str().and_then(InsertNodeType::parse) {
        Some(InsertNodeType::Text) => INSERT_TEXT,
        Some(InsertNodeType::Image) => INSERT_IMAGE,
        Some(InsertNodeType::Player) => INSERT_PLAYER,
        Some(InsertNodeType::Lottie) => INSERT_LOTTIE,
        Some(InsertNodeType::Hscroll) => INSERT_HSCROLL,
        Some(InsertNodeType::Slider) => INSERT_SLIDER,
        Some(InsertNodeType::Native) => INSERT_NATIVE,
        Some(InsertNodeType::Input) => INSERT_INPUT,
        Some(InsertNodeType::View) | None => INSERT_VIEW,
    }
}

fn read_style(spec: &Value, node: &mut AstralInsertNode) {
    let mut fields = 0;

    if let Some(value) = color(spec, "color") {
        node.color = value;
        fields |= if node.kind == INSERT_IMAGE {
            TINT
        } else {
            COLOR
        };
    }

    if let Some(value) = color(spec, "background") {
        node.background = value;
        fields |= BACKGROUND;
    }

    if let Some(value) = number(spec, "radius", 0.0, 64.0) {
        node.radius = value;
        fields |= RADIUS;
    }

    if let Some(value) = quad(spec, "padding") {
        node.padding = value;
        fields |= PADDING;
    }

    if let Some(value) = quad(spec, "margin") {
        node.margin = value;
        fields |= MARGIN;
    }

    if let Some(value) = number(spec, "size", 6.0, 48.0) {
        node.font_size = value;
        fields |= FONT_SIZE;
    }

    if let Some(value) = number(spec, "width", 0.0, 1000.0) {
        node.width = value;
        fields |= WIDTH;
    }

    if let Some(value) = number(spec, "height", 0.0, 1000.0) {
        node.height = value;
        fields |= HEIGHT;
    }

    if let Some(value) = spec["justify"].as_str().and_then(Justify::parse) {
        node.justify = value;
        fields |= JUSTIFY;
    }

    if let Some(value) = spec["align"].as_str().and_then(Align::parse) {
        node.align = value;
        fields |= ALIGN;
    }

    if let Some(weight) = number(spec, "weight", 100.0, 900.0) {
        node.font_weight = (weight / 100.0).round() * 100.0;
        fields |= BOLD;
    }

    let flags = [
        ("row", ROW, true),
        ("bold", BOLD, true),
        ("absolute", ABSOLUTE, true),
        ("fixed", FIXED, true),
        ("muted", MUTED, node.kind == INSERT_PLAYER),
        ("cover", COVER, node.kind == INSERT_IMAGE),
        ("animated", ANIMATED, node.kind == INSERT_IMAGE),
    ];

    for (name, field, applies) in flags {
        if applies && flag(spec, name) {
            fields |= field;
        }
    }

    if flag(spec, "fill") {
        fields = (fields | FILL) & !WIDTH;
    }

    if flag(spec, "fill_height") {
        fields = (fields | FILL_HEIGHT) & !HEIGHT;
    }

    node.fields |= fields;
}

fn read_insert(spec: &Value, parent: c_int, nodes: &mut Vec<AstralInsertNode>) {
    if !spec.is_object() || nodes.len() >= INSERT_CAPACITY {
        return;
    }

    let mut node = AstralInsertNode::empty();
    node.kind = insert_kind(spec);
    node.parent = parent;

    if let Some(value) = text(spec, "text") {
        write(&mut node.text, &value);
    }

    if let Some(value) = text(spec, "label") {
        write(&mut node.label, &value);
    }

    if let Some(value) = text(spec, "icon").or_else(|| text(spec, "uri")) {
        write(&mut node.uri, &value);
    }

    if node.kind == INSERT_NATIVE {
        match text(spec, "kind") {
            Some(kind) => {
                write(&mut node.native_kind, &kind);

                if spec["props"].is_object() {
                    node.native_props = NativeProps::new(spec["props"].clone())
                        .ok()
                        .map(std::sync::Arc::new);
                }
            }
            None => node.kind = INSERT_VIEW,
        }
    }

    if node.kind == INSERT_SLIDER {
        node.value = number(spec, "value", 0.0, 1.0).unwrap_or(0.0);
        node.steps = number(spec, "steps", 1.0, 1000.0).map_or(0, |steps| steps.round() as i32);
    }

    read_style(spec, &mut node);

    if let Some(action) = text(spec, "action") {
        write(&mut node.tap, &format!("{PREVIEW_ACTION}{action}"));
    }

    let index = nodes.len() as c_int;
    nodes.push(node);

    for child in spec["children"].as_array().into_iter().flatten() {
        read_insert(child, index, nodes);
    }
}

fn children_of(parent: c_int, nodes: &[AstralInsertNode], ids: &[i32]) -> Vec<i32> {
    nodes
        .iter()
        .zip(ids)
        .filter(|(node, _)| node.parent == parent)
        .map(|(_, id)| *id)
        .collect()
}

fn container(out: &mut Out, row: bool) -> i32 {
    let properties = properties::current();
    let root = wire_allocate_node();
    out.create(root, b"view", if row { 3 } else { 1 });
    out.prop_string(properties.align, if row { b"center" } else { b"start" });

    if row {
        out.prop_string(properties.direction, b"row");
        out.prop_number(properties.gap, 4.0);
    }

    root
}

fn finished(out: Out) -> Vec<u8> {
    let bytes = out.to_vec();
    out.discard();

    bytes
}

pub fn insert(spec: &Value) -> Vec<u8> {
    let mut nodes = Vec::new();

    match spec {
        Value::Array(items) => items
            .iter()
            .for_each(|item| read_insert(item, TOP_LEVEL, &mut nodes)),
        single => read_insert(single, TOP_LEVEL, &mut nodes),
    }

    let mut out = Out::default();
    let root = container(&mut out, false);
    let ids: Vec<i32> = nodes.iter().map(|_| wire_allocate_node()).collect();

    for (node, id) in nodes.iter().zip(&ids) {
        put_node(&mut out, *id, node);
    }

    out.put_children(root, &children_of(TOP_LEVEL, &nodes, &ids));

    for index in 0..nodes.len() {
        let children = children_of(index as c_int, &nodes, &ids);

        if !children.is_empty() {
            out.put_children(ids[index], &children);
        }
    }

    finished(out)
}

fn read_tag(spec: &Value) -> Option<AstralTag> {
    let mut tag = AstralTag::zeroed();

    if let Some(icon) = text(spec, "icon") {
        tag.shape = TAG_ICON;
        write(&mut tag.icon, &icon);
        tag.tint = color(spec, "tint").unwrap_or(0);

        if let Some(label) = text(spec, "text") {
            write(&mut tag.text, &label);
        }

        return Some(tag);
    }

    write(&mut tag.text, &text(spec, "text")?);
    tag.background = color(spec, "color").unwrap_or(DEFAULT_PILL);
    tag.foreground = color(spec, "text_color").unwrap_or(DEFAULT_PILL_TEXT);

    for stop in spec["colors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .take(3)
    {
        tag.gradient[tag.gradient_count as usize] = stop as u32;
        tag.gradient_count += 1;
    }

    tag.sheen = u32::from(flag(spec, "sheen"));

    tag.shape = match spec["shape"].as_str() {
        Some("op") => TAG_ORIGINAL_POSTER,
        Some("text") => TAG_TEXT,
        Some("bars") => TAG_BARS,
        _ => 0,
    };

    Some(tag)
}

pub fn decoration(spec: &Value) -> Vec<u8> {
    let properties = properties::current();

    let tags: Vec<AstralTag> = match spec {
        Value::Array(items) => items.iter().filter_map(read_tag).take(MAX_TAGS).collect(),
        Value::Object(_) if spec["tags"].is_array() => spec["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(read_tag)
            .take(MAX_TAGS)
            .collect(),
        single => read_tag(single).into_iter().collect(),
    };

    let mut out = Out::default();
    let root = container(&mut out, true);
    let author = wire_allocate_node();
    out.create(author, b"text", 4);
    out.prop_string(
        properties.text,
        spec["author"].as_str().unwrap_or("astral").as_bytes(),
    );
    out.prop_long(properties.color, i64::from(AUTHOR_COLOR));
    out.prop_number(properties.font_size, 16.0);
    out.prop_int(properties.font_weight, 600);
    let mut nodes = Vec::new();
    let mut row = vec![author];
    row.extend(
        tags.iter()
            .map(|tag| build_tag(&mut out, tag, &mut nodes))
            .filter(|id| *id != 0),
    );
    out.put_children(root, &row);

    finished(out)
}
