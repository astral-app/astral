use serde_json::Value;

use super::decorate::wire_allocate_node;
use super::insert::{
    INPUT_EVENTS, INPUT_PLACEHOLDER_COLOR, encodable, holds_long_action,
    input_placeholder_properties, is_native_kind, property_key, put_native_value,
};
use super::out::Out;
use super::properties::{self, AstralWireProperties};
use super::tag::Tag;
use astral_base::enums::TextStyle;

pub const MAX_NODES: usize = 4096;
const MAX_DEPTH: usize = 16;
const MAX_RUNS: usize = 512;
const EDGES: usize = 4;
const MONOSPACE: &str = "monospace";
const BOLD_WEIGHT: i32 = 600;
const INPUT: &[u8] = b"input";
const TOUCH_EVENTS: &[&[u8]] = &[b"press"];
const SCROLL_EVENTS: &[&[u8]] = &[b"scrollOffset", b"scrollSettle"];
const HOLD_EVENTS: &[&[u8]] = &[b"press", b"longPress"];
const BOLD: u64 = TextStyle::Bold.value() as u64;
const ITALIC: u64 = TextStyle::Italic.value() as u64;
const UNDERLINE: u64 = TextStyle::Underline.value() as u64;

struct Run {
    text: Vec<u8>,
    color: Option<i64>,
    flags: u64,
}

enum Prop {
    Text(u16, Vec<u8>),
    Number(u16, f64),
    Long(u16, i64),
    Int(u16, i32),
    Quad(u16, [f32; 4]),
    Events(u16, &'static [&'static [u8]]),
    Flag(u16, bool),
    Native(u16, Value),
    Runs(u16, Vec<Run>),
}

impl Prop {
    fn id(&self) -> u16 {
        match self {
            Prop::Text(id, _)
            | Prop::Number(id, _)
            | Prop::Long(id, _)
            | Prop::Int(id, _)
            | Prop::Quad(id, _)
            | Prop::Events(id, _)
            | Prop::Flag(id, _)
            | Prop::Native(id, _)
            | Prop::Runs(id, _) => *id,
        }
    }
}

fn put_prop(out: &mut Out, prop: &Prop) {
    let properties = properties::current();

    match prop {
        Prop::Text(id, value) => out.prop_string(*id, value),
        Prop::Number(id, value) => out.prop_number(*id, *value),
        Prop::Long(id, value) => out.prop_long(*id, *value),
        Prop::Int(id, value) => out.prop_int(*id, *value),
        Prop::Quad(id, value) => out.prop_quad(*id, *value),
        Prop::Events(id, events) => {
            out.put16(*id);
            out.put_tag(Tag::Array);
            out.put32(events.len() as u32);

            for event in *events {
                out.put_tag(Tag::String);
                out.put_string(event);
            }
        }
        Prop::Flag(id, value) => out.prop_bool(*id, *value),
        Prop::Native(id, value) => {
            out.put16(*id);
            put_native_value(out, value);
        }
        Prop::Runs(id, runs) => {
            out.put16(*id);
            out.put_tag(Tag::Array);
            out.put32(runs.len() as u32);

            for run in runs {
                let fields = 1
                    + u32::from(run.color.is_some())
                    + u32::from(run.flags & BOLD != 0)
                    + u32::from(run.flags & ITALIC != 0)
                    + u32::from(run.flags & UNDERLINE != 0);
                out.put_tag(Tag::Map);
                out.put32(fields);
                out.prop_string(properties.text, &run.text);

                if let Some(color) = run.color {
                    out.prop_long(properties.color, color);
                }

                if run.flags & BOLD != 0 {
                    out.prop_bool(properties.bold, true);
                }

                if run.flags & ITALIC != 0 {
                    out.prop_bool(properties.italic, true);
                }

                if run.flags & UNDERLINE != 0 {
                    out.prop_bool(properties.underline, true);
                }
            }
        }
    }
}

fn number(spec: &Value, key: &str) -> Option<f64> {
    spec.get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
}

fn color(spec: &Value, key: &str) -> Option<i64> {
    spec.get(key).and_then(Value::as_i64)
}

fn text<'a>(spec: &'a Value, key: &str) -> Option<&'a str> {
    spec.get(key).and_then(Value::as_str)
}

fn flag(spec: &Value, key: &str) -> bool {
    spec.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn quad(spec: &Value, key: &str) -> Option<[f32; 4]> {
    match spec.get(key)? {
        Value::Number(value) => Some([value.as_f64()? as f32; 4]),
        Value::Array(values) if values.len() == EDGES => {
            let mut quad = [0f32; EDGES];

            for (slot, value) in quad.iter_mut().zip(values) {
                *slot = value.as_f64()? as f32;
            }

            Some(quad)
        }
        _ => None,
    }
}

fn runs(spec: &Value) -> Vec<Run> {
    spec.get("runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_RUNS)
        .filter_map(|run| {
            let text = text(run, "text").filter(|text| !text.is_empty())?;
            let flags = [("bold", BOLD), ("italic", ITALIC), ("underline", UNDERLINE)]
                .iter()
                .filter(|(name, _)| flag(run, name))
                .fold(0, |flags, (_, bit)| flags | bit);
            Some(Run {
                text: text.as_bytes().to_vec(),
                color: color(run, "color"),
                flags,
            })
        })
        .collect()
}

fn radius(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    match spec.get("radius") {
        Some(Value::Array(_)) => {
            let Some([top_left, top_right, bottom_right, bottom_left]) = quad(spec, "radius")
            else {
                return;
            };

            for (id, value) in [
                (properties.radius_top_left, top_left),
                (properties.radius_top_right, top_right),
                (properties.radius_bottom_right, bottom_right),
                (properties.radius_bottom_left, bottom_left),
            ] {
                props.push(Prop::Number(id, f64::from(value)));
            }
        }
        _ => {
            if let Some(value) = number(spec, "radius") {
                props.push(Prop::Number(properties.radius, value));
            }
        }
    }
}

fn layout(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    if let Some(background) = color(spec, "background") {
        props.push(Prop::Long(properties.background, background));
    }

    radius(props, spec, properties);

    for (key, id) in [
        ("padding", properties.padding),
        ("margin", properties.margin),
    ] {
        if let Some(value) = quad(spec, key) {
            props.push(Prop::Quad(id, value));
        }
    }

    if flag(spec, "fill") {
        props.push(Prop::Text(properties.width, b"fill".to_vec()));
    } else if let Some(width) = number(spec, "width") {
        props.push(Prop::Number(properties.width, width));
    }

    if flag(spec, "fill_height") {
        props.push(Prop::Text(properties.height, b"fill".to_vec()));
    } else if let Some(height) = number(spec, "height") {
        props.push(Prop::Number(properties.height, height));
    }

    if flag(spec, "grow") {
        props.push(Prop::Number(properties.flex, 1.0));
    }

    if flag(spec, "fixed") {
        props.push(Prop::Number(properties.shrink, 0.0));
    }

    if flag(spec, "absolute") {
        props.push(Prop::Flag(properties.absolute, true));
    }

    if flag(spec, "row") {
        props.push(Prop::Text(properties.direction, b"row".to_vec()));
    }

    if let Some(justify) = text(spec, "justify") {
        props.push(Prop::Text(properties.justify, justify.as_bytes().to_vec()));
    }

    let align = text(spec, "align").or_else(|| flag(spec, "row").then_some("center"));

    if let Some(align) = align {
        props.push(Prop::Text(properties.align, align.as_bytes().to_vec()));
    }

    if let Some(tap) = text(spec, "tap") {
        props.push(Prop::Text(
            properties.accessibility_id,
            tap.as_bytes().to_vec(),
        ));
        props.push(Prop::Events(properties.on, events_of(spec, tap)));
    }

    if let Some(scrolled) = text(spec, "scrolled") {
        props.push(Prop::Text(
            properties.accessibility_id,
            scrolled.as_bytes().to_vec(),
        ));
        props.push(Prop::Events(properties.on, SCROLL_EVENTS));
        props.extend(
            ["scrollOffset", "scrollSettle"]
                .into_iter()
                .filter_map(property_key)
                .map(|id| Prop::Flag(id, true)),
        );
    }

    if let Some(label) = text(spec, "label") {
        props.push(Prop::Text(
            properties.accessibility_label,
            label.as_bytes().to_vec(),
        ));
    }

    // A label would hide the nodes inside a touch area from screen readers.
    if (flag(spec, "touch") || flag(spec, "watch"))
        && let Some(keeps) = property_key("accessibilityKeepsChildren")
    {
        props.push(Prop::Flag(keeps, true));
    }
}

fn events_of(spec: &Value, tap: &str) -> &'static [&'static [u8]] {
    if text(spec, "type") == Some("input") {
        &INPUT_EVENTS
    } else if holds_long_action(tap.as_bytes()) {
        HOLD_EVENTS
    } else {
        TOUCH_EVENTS
    }
}

fn input_props(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    props.push(Prop::Text(
        properties.value,
        text(spec, "value").unwrap_or_default().as_bytes().to_vec(),
    ));

    if let Some(color) = color(spec, "color") {
        props.push(Prop::Long(properties.color, color));
    }

    if let Some(size) = number(spec, "size") {
        props.push(Prop::Number(properties.font_size, size));
    }

    if let Some(placeholder) = text(spec, "placeholder").filter(|text| !text.is_empty())
        && let Some((text, color)) = input_placeholder_properties()
    {
        props.push(Prop::Text(text, placeholder.as_bytes().to_vec()));
        props.push(Prop::Long(color, i64::from(INPUT_PLACEHOLDER_COLOR)));
    }
}

/// Phoenix's own properties of a `native` node, where astral's style has not set the same one.
fn native_props(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    let reserved = [properties.accessibility_id, properties.on];

    for (name, value) in spec
        .get("props")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some(id) = property_key(name).filter(|id| !reserved.contains(id)) else {
            continue;
        };

        if encodable(value, 0) && !props.iter().any(|prop| prop.id() == id) {
            props.push(Prop::Native(id, value.clone()));
        }
    }
}

fn text_props(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    let runs = runs(spec);

    if runs.is_empty() {
        props.push(Prop::Text(
            properties.text,
            text(spec, "text").unwrap_or_default().as_bytes().to_vec(),
        ));
    } else {
        props.push(Prop::Runs(properties.spans, runs));
    }

    if let Some(color) = color(spec, "color") {
        props.push(Prop::Long(properties.color, color));
    }

    if let Some(size) = number(spec, "size") {
        props.push(Prop::Number(properties.font_size, size));
    }

    if let Some(height) = number(spec, "line_height") {
        props.push(Prop::Number(properties.line_height, height));
    }

    if text(spec, "font") == Some(MONOSPACE) {
        props.push(Prop::Text(
            properties.font_family,
            MONOSPACE.as_bytes().to_vec(),
        ));
    }

    let weight = spec
        .get("weight")
        .and_then(Value::as_i64)
        .and_then(|weight| i32::try_from(weight).ok());

    if let Some(weight) = weight.or_else(|| flag(spec, "bold").then_some(BOLD_WEIGHT)) {
        props.push(Prop::Int(properties.font_weight, weight));
    }

    if let Some(lines) = spec
        .get("max_lines")
        .and_then(Value::as_i64)
        .and_then(|lines| i32::try_from(lines).ok())
    {
        props.push(Prop::Int(properties.max_lines, lines));
    }
}

fn image_props(props: &mut Vec<Prop>, spec: &Value, properties: &AstralWireProperties) {
    if let Some(uri) = text(spec, "icon").or_else(|| text(spec, "uri")) {
        props.push(Prop::Text(properties.uri, uri.as_bytes().to_vec()));
    }

    if let Some(tint) = color(spec, "color") {
        props.push(Prop::Long(properties.tint, tint));
    }

    let scale: &[u8] = if flag(spec, "cover") { b"fill" } else { b"fit" };
    props.push(Prop::Text(properties.scale, scale.to_vec()));

    if flag(spec, "animated") {
        props.push(Prop::Flag(properties.animated, true));
    }
}

/// A node of a tree as an addon describes it, ready to be sent.
struct Planned {
    kind: Vec<u8>,
    key: Option<String>,
    props: Vec<(u16, Vec<u8>)>,
    children: Vec<Planned>,
}

/// A node that is on screen, with what was sent for it.
#[derive(Debug)]
pub struct Drawn {
    id: i32,
    kind: Vec<u8>,
    key: Option<String>,
    props: Vec<(u16, Vec<u8>)>,
    children: Vec<Drawn>,
}

impl Drawn {
    pub fn id(&self) -> i32 {
        self.id
    }

    /// Every node of the tree, its root first.
    pub fn nodes(&self) -> Vec<i32> {
        let mut nodes = vec![self.id];

        for child in &self.children {
            nodes.extend(child.nodes());
        }

        nodes
    }

    pub fn keyed(&self, key: &str) -> Option<i32> {
        if self.key.as_deref() == Some(key) {
            return Some(self.id);
        }

        self.children.iter().find_map(|child| child.keyed(key))
    }

    pub fn holds(&self, node: i32) -> bool {
        self.id == node || self.children.iter().any(|child| child.holds(node))
    }

    fn is(&self, planned: &Planned) -> bool {
        self.key == planned.key && self.kind == planned.kind
    }
}

fn kind_of(spec: &Value) -> Vec<u8> {
    match text(spec, "type").unwrap_or("view") {
        "text" => b"text".to_vec(),
        "image" => b"image".to_vec(),
        "hscroll" => b"hscroll".to_vec(),
        "input" => INPUT.to_vec(),
        "native" => text(spec, "kind")
            .filter(|kind| is_native_kind(kind))
            .map_or_else(|| b"view".to_vec(), |kind| kind.as_bytes().to_vec()),
        _ => b"view".to_vec(),
    }
}

fn encoded(prop: &Prop) -> (u16, Vec<u8>) {
    let mut out = Out::default();
    put_prop(&mut out, prop);
    let bytes = out.written().to_vec();
    out.discard();

    (prop.id(), bytes)
}

fn planned(spec: &Value, depth: usize, count: &mut usize) -> Option<Planned> {
    if depth > MAX_DEPTH || *count >= MAX_NODES || !spec.is_object() {
        return None;
    }

    *count += 1;
    let properties = properties::current();
    let kind = kind_of(spec);
    let mut props = Vec::new();

    match kind.as_slice() {
        b"text" => text_props(&mut props, spec, &properties),
        b"image" => image_props(&mut props, spec, &properties),
        INPUT => input_props(&mut props, spec, &properties),
        _ => {}
    }

    layout(&mut props, spec, &properties);

    if text(spec, "type") == Some("native") {
        native_props(&mut props, spec, &properties);
    }

    let children = spec
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|child| planned(child, depth + 1, count))
        .collect();

    Some(Planned {
        kind,
        key: text(spec, "key").map(str::to_owned),
        props: props.iter().map(encoded).collect(),
        children,
    })
}

fn create(out: &mut Out, planned: Planned) -> Drawn {
    let id = wire_allocate_node();
    out.create(id, &planned.kind, planned.props.len() as u16);

    for (_, prop) in &planned.props {
        out.put(prop);
    }

    let children: Vec<Drawn> = planned
        .children
        .into_iter()
        .map(|child| create(out, child))
        .collect();

    if !children.is_empty() {
        out.put_children(id, &children.iter().map(Drawn::id).collect::<Vec<_>>());
    }

    Drawn {
        id,
        kind: planned.kind,
        key: planned.key,
        props: planned.props,
        children,
    }
}

fn update_props(out: &mut Out, drawn: &Drawn, next: &[(u16, Vec<u8>)]) {
    let changed: Vec<&Vec<u8>> = next
        .iter()
        .filter(|prop| !drawn.props.contains(prop))
        .map(|(_, bytes)| bytes)
        .collect();
    let gone: Vec<u16> = drawn
        .props
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| !next.iter().any(|(known, _)| known == id))
        .collect();

    if changed.is_empty() && gone.is_empty() {
        return;
    }

    out.update(drawn.id, (changed.len() + gone.len()) as u16);

    for prop in changed {
        out.put(prop);
    }

    for id in gone {
        out.prop_unset(id);
    }
}

/// Takes the drawn node that stands for `planned`: the one with its key, or without one the next that has none.
fn take_match(drawn: &mut Vec<Drawn>, planned: &Planned) -> Option<Drawn> {
    let place = drawn.iter().position(|known| known.is(planned))?;

    Some(drawn.remove(place))
}

/// Draws `planned` over `drawn` with the fewest changes, and lists in `removed` the nodes that are gone.
fn redraw(out: &mut Out, mut drawn: Drawn, planned: Planned, removed: &mut Vec<i32>) -> Drawn {
    update_props(out, &drawn, &planned.props);
    let before: Vec<i32> = drawn.children.iter().map(Drawn::id).collect();
    let mut known = core::mem::take(&mut drawn.children);

    drawn.children = planned
        .children
        .into_iter()
        .map(|child| match take_match(&mut known, &child) {
            Some(same) => redraw(out, same, child, removed),
            None => create(out, child),
        })
        .collect();
    drawn.props = planned.props;
    let after: Vec<i32> = drawn.children.iter().map(Drawn::id).collect();

    if before != after {
        out.put_children(drawn.id, &after);
    }

    removed.extend(known.iter().flat_map(Drawn::nodes));

    drawn
}

fn planned_tree(spec: &Value) -> Option<Planned> {
    let mut count = 0;

    match spec {
        Value::Array(nodes) if nodes.len() == 1 => planned(&nodes[0], 0, &mut count),
        Value::Array(nodes) => {
            let wrapper = serde_json::json!({ "type": "view", "fill": true, "children": nodes });
            planned(&wrapper, 0, &mut count)
        }
        _ => planned(spec, 0, &mut count),
    }
}

/// Draws a tree, over the one that is on screen when there is one, so that what stays the same keeps its
/// place, its scrolling and the text being typed in it. `removed` gets the nodes that are gone.
pub fn draw(
    out: &mut Out,
    drawn: Option<Drawn>,
    spec: &Value,
    removed: &mut Vec<i32>,
) -> Option<Drawn> {
    let planned = planned_tree(spec);

    match (drawn, planned) {
        (Some(drawn), Some(planned)) if drawn.is(&planned) => {
            Some(redraw(out, drawn, planned, removed))
        }
        (drawn, planned) => {
            removed.extend(drawn.iter().flat_map(Drawn::nodes));
            planned.map(|planned| create(out, planned))
        }
    }
}

pub fn put_tree(out: &mut Out, created: &mut Vec<i32>, spec: &Value) -> Option<i32> {
    let drawn = draw(out, None, spec, &mut Vec::new())?;
    created.extend(drawn.nodes());

    Some(drawn.id)
}
