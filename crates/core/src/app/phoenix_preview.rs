use serde_json::{Map, Value, json};

use crate::app::phoenix_nodes::{self, Node, Prop, SpanRun};
use crate::app::{phoenix_sheets, toasts};
use crate::wire::{preview, properties};

pub fn node(kind: &str, spec: &Value) -> Result<Node, String> {
    match kind {
        "sheet" => Ok(phoenix_sheets::preview(spec)),
        "toast" => Ok(toasts::preview(spec)),
        "insert" => decoded(&preview::insert(spec)),
        "decoration" => decoded(&preview::decoration(spec)),
        other => Err(format!("unknown preview kind {other}")),
    }
}

pub fn sheet_json(spec: &Value) -> Value {
    let targets = phoenix_sheets::preview_targets(spec);

    json!({
        "node": to_json(&targets.node),
        "actions": targets.actions.iter().map(|action| match phoenix_sheets::sent_input(action) {
            Some(input) => json!({ "send": input }),
            None => json!({ "action": action }),
        }).collect::<Vec<_>>(),
        "inputs": targets.inputs.iter().map(|(action, change)| json!({ "action": action, "change": change })).collect::<Vec<_>>(),
    })
}

fn decoded(bytes: &[u8]) -> Result<Node, String> {
    phoenix_nodes::decode(bytes).ok_or_else(|| "the preview produced no nodes".to_owned())
}

fn css_color(argb: u32) -> Value {
    Value::String(format!("#{:06x}{:02x}", argb & 0x00FF_FFFF, argb >> 24))
}

fn span_json(span: &SpanRun) -> Value {
    json!({
        "text": span.text,
        "color": span.color.map(css_color),
        "bold": span.bold,
        "monospace": span.monospace,
        "background": span.background.map(css_color),
        "image": span.image,
    })
}

fn prop_json(prop: &Prop) -> Option<Value> {
    match prop {
        Prop::Text(value) => Some(Value::String(String::from_utf8_lossy(value).into_owned())),
        Prop::Number(value) => Some(json!(value)),
        Prop::Int(value) => Some(json!(value)),
        Prop::Long(value) => Some(css_color(*value)),
        Prop::Flag(value) => Some(Value::Bool(*value)),
        Prop::Quad(value) => Some(json!(value)),
        Prop::Events(_) => None,
        Prop::Spans(spans) => Some(Value::Array(spans.iter().map(span_json).collect())),
        Prop::Gradient(angle, colors) => Some(json!({
            "angle": angle,
            "colors": colors.iter().map(|color| css_color(*color)).collect::<Vec<_>>(),
        })),
    }
}

pub fn to_json(node: &Node) -> Value {
    let mut props = Map::new();

    for (id, value) in node.props() {
        if let (Some(name), Some(value)) = (properties::name_of(*id), prop_json(value)) {
            props.insert(name.to_owned(), value);
        }
    }

    json!({
        "kind": String::from_utf8_lossy(node.kind()),
        "props": props,
        "children": node.children().iter().map(to_json).collect::<Vec<_>>(),
    })
}
