use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use super::{Frame, Tree, is_hidden, number, text, visible_children};

const MAX_RADIUS: f32 = 9999.0;
const DEFAULT_FONT_SIZE: f32 = 16.0;
const DEFAULT_TEXT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

#[derive(Debug, Serialize, PartialEq)]
pub struct Label {
    pub text: String,
    pub color: [f32; 4],
    pub size: f32,
    pub weight: f32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Shape {
    pub frame: Frame,
    pub fill: [f32; 4],
    pub radius: f32,
    pub border: f32,
    pub border_color: [f32; 4],
    pub label: Option<Label>,
}

pub fn parse_color(value: &str) -> Option<[f32; 4]> {
    let hex = value.strip_prefix('#')?;
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    let alpha = match hex.len() {
        6 => 255,
        8 => channel(6)?,
        _ => return None,
    };

    Some([channel(0)?, channel(2)?, channel(4)?, alpha].map(|byte| f32::from(byte) / 255.0))
}

fn color(props: &Map<String, Value>, name: &str) -> Option<[f32; 4]> {
    text(props, name).and_then(parse_color)
}

fn faded(color: [f32; 4], opacity: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * opacity]
}

fn label_text(props: &Map<String, Value>) -> String {
    if let Some(Value::Array(spans)) = props.get("spans") {
        return spans
            .iter()
            .filter_map(|span| span.get("text").and_then(Value::as_str))
            .collect();
    }

    text(props, "text")
        .or_else(|| text(props, "value"))
        .unwrap_or_default()
        .to_owned()
}

fn label(tree: &Tree, opacity: f32) -> Option<Label> {
    if tree.kind != "text" && tree.kind != "input" {
        return None;
    }

    let props = &tree.props;
    let text = label_text(props);

    (!text.is_empty()).then(|| Label {
        text,
        color: faded(color(props, "color").unwrap_or(DEFAULT_TEXT_COLOR), opacity),
        size: number(props, "fontSize").unwrap_or(DEFAULT_FONT_SIZE),
        weight: number(props, "fontWeight").unwrap_or(400.0),
    })
}

fn fill(props: &Map<String, Value>) -> Option<[f32; 4]> {
    if props.contains_key("worklet") {
        return None;
    }

    color(props, "background").or_else(|| color(props, "bg"))
}

fn shape(tree: &Tree, frame: Frame, opacity: f32) -> Shape {
    let props = &tree.props;
    let border = number(props, "borderWidth").unwrap_or(0.0).max(0.0);

    Shape {
        frame,
        fill: faded(fill(props).unwrap_or_default(), opacity),
        radius: number(props, "radius")
            .unwrap_or(0.0)
            .clamp(0.0, MAX_RADIUS),
        border,
        border_color: faded(color(props, "borderColor").unwrap_or_default(), opacity),
        label: label(tree, opacity),
    }
}

fn visible(shape: &Shape) -> bool {
    shape.fill[3] > 0.0
        || (shape.border > 0.0 && shape.border_color[3] > 0.0)
        || shape.label.is_some()
}

fn child_path(parent: &str, index: usize) -> String {
    if parent.is_empty() {
        index.to_string()
    } else {
        format!("{parent}.{index}")
    }
}

fn walk(
    tree: &Tree,
    path: &str,
    origin: (f32, f32),
    opacity: f32,
    frames: &BTreeMap<String, Frame>,
    shapes: &mut Vec<Shape>,
) {
    if is_hidden(tree) {
        return;
    }

    let Some(&[x, y, width, height]) = frames.get(path) else {
        return;
    };

    let at = (origin.0 + x, origin.1 + y);
    let opacity = opacity
        * number(&tree.props, "opacity")
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
    let placed = shape(tree, [at.0, at.1, width, height], opacity);

    if visible(&placed) {
        shapes.push(placed);
    }

    for (index, child) in visible_children(tree).iter().enumerate() {
        walk(child, &child_path(path, index), at, opacity, frames, shapes);
    }
}

pub fn draw(tree: &Tree, frames: &BTreeMap<String, Frame>) -> Vec<Shape> {
    let mut shapes = Vec::new();
    walk(tree, "", (0.0, 0.0), 1.0, frames, &mut shapes);

    shapes
}
