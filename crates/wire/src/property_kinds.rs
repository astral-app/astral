use std::sync::atomic::{AtomicU16, Ordering};

use serde_json::Value;

use super::insert::put_native_value;
use super::out::Out;
use super::tag::Tag;

const TRACKED: usize = 4096;
const QUAD_SIDES: usize = 4;

static SEEN: [AtomicU16; TRACKED] = [const { AtomicU16::new(0) }; TRACKED];

const fn bit(tag: Tag) -> u16 {
    1 << tag as u16
}

/// Notes the kind of value Discord itself gives `property` in the running build.
pub fn learn(property: u16, tag: u8) {
    let Some(tag) = Tag::parse(tag).filter(|tag| *tag != Tag::Null) else {
        return;
    };

    if let Some(seen) = SEEN.get(usize::from(property))
        && seen.load(Ordering::Relaxed) & bit(tag) == 0
    {
        seen.fetch_or(bit(tag), Ordering::Relaxed);
    }
}

pub fn forget() {
    for seen in &SEEN {
        seen.store(0, Ordering::Relaxed);
    }
}

fn kinds(property: u16) -> u16 {
    SEEN.get(usize::from(property))
        .map_or(0, |seen| seen.load(Ordering::Relaxed))
}

pub fn is_known(property: u16) -> bool {
    kinds(property) != 0
}

fn whole(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0 && number.abs() < i64::MAX as f64)
            .map(|number| number as i64)
    })
}

fn number_tag(value: &Value, takes: impl Fn(Tag) -> bool) -> Option<Tag> {
    let whole = whole(value);

    if takes(Tag::Int) && whole.is_some_and(|whole| i32::try_from(whole).is_ok()) {
        return Some(Tag::Int);
    }

    if takes(Tag::Long) && whole.is_some() {
        return Some(Tag::Long);
    }

    takes(Tag::Double).then_some(Tag::Double)
}

fn is_quad(items: &[Value]) -> bool {
    items.len() == QUAD_SIDES && items.iter().all(Value::is_number)
}

fn tag_among(value: &Value, kinds: u16) -> Option<Tag> {
    let takes = |tag: Tag| kinds & bit(tag) != 0;

    match value {
        Value::Null => None,
        Value::Bool(flag) => (takes(Tag::True) || takes(Tag::False)).then_some(Tag::flag(*flag)),
        Value::Number(_) => number_tag(value, takes),
        Value::String(_) => (takes(Tag::String) || takes(Tag::WordRef)).then_some(Tag::String),
        Value::Array(items) if takes(Tag::Quad) && is_quad(items) => Some(Tag::Quad),
        Value::Array(_) => takes(Tag::Array).then_some(Tag::Array),
        Value::Object(_) => takes(Tag::Object).then_some(Tag::Object),
    }
}

/// How to write `value` so that `property` takes it, going by the node's own value first.
pub fn fitting(property: u16, value: &Value, own: Option<u8>) -> Option<Tag> {
    own.and_then(Tag::parse)
        .and_then(|own| tag_among(value, bit(own)))
        .or_else(|| tag_among(value, kinds(property)))
}

pub fn put_value(out: &mut Out, tag: Tag, value: &Value) {
    match (tag, value) {
        (Tag::Int, _) => {
            out.put_tag(tag);
            out.put32(whole(value).unwrap_or_default() as i32 as u32);
        }
        (Tag::Long, _) => {
            out.put_tag(tag);
            out.put(&whole(value).unwrap_or_default().to_le_bytes());
        }
        (Tag::Double, _) => {
            out.put_tag(tag);
            out.put(&value.as_f64().unwrap_or_default().to_le_bytes());
        }
        (Tag::Quad, Value::Array(sides)) => {
            out.put_tag(tag);

            for side in sides {
                out.put(&(side.as_f64().unwrap_or_default() as f32).to_le_bytes());
            }
        }
        _ => put_native_value(out, value),
    }
}
