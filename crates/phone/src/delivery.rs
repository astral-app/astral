use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Value;

use crate::{Frame, Tick};

const PICTURE_SCHEME: &str = "phone:";
const PERFORMED: [&str; 7] = [
    "http",
    "cancelHttp",
    "load",
    "socket",
    "socketSend",
    "socketClose",
    "job",
];

#[derive(Clone, Debug, Default, Serialize)]
pub struct Delivery {
    pub frames: Vec<Frame>,
    pub requests: Vec<Value>,
    pub effects: Vec<Value>,
    pub pictures: BTreeSet<String>,
    pub next: Option<f64>,
}

fn collect_pictures(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            if let Some(path) = text.strip_prefix(PICTURE_SCHEME) {
                found.insert(path.to_owned());
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_pictures(item, found)),
        Value::Object(fields) => fields
            .values()
            .for_each(|field| collect_pictures(field, found)),
        _ => {}
    }
}

pub fn pictures(frames: &[Frame]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    frames
        .iter()
        .for_each(|frame| collect_pictures(&frame.tree, &mut found));
    found
}

pub fn performed_by_page(effect: &Value) -> bool {
    effect["kind"]
        .as_str()
        .is_some_and(|kind| PERFORMED.contains(&kind))
}

pub fn delivered(tick: Tick) -> Delivery {
    let (requests, effects) = tick.effects.into_iter().partition(performed_by_page);

    Delivery {
        pictures: pictures(&tick.frames),
        frames: tick.frames,
        requests,
        effects,
        next: tick.next,
    }
}
