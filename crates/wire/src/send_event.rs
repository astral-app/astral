use std::sync::{PoisonError, RwLock};

use serde_json::Value;

use super::children::{self, NodeRecord};
use super::host_send::{HostValue, encode_value};
use super::properties::property_named;

const FRAME: u8 = 1;
const MAX_ANCESTORS: usize = 64;
const MAX_TEXTS: usize = 32;
const MOST_LABEL_WORDS: usize = 6;
const MAX_PAYLOAD: usize = 4 << 10;

const PURCHASE_WORDS: [&str; 18] = [
    "billing",
    "boost",
    "boosting",
    "boosts",
    "buy",
    "checkout",
    "gift",
    "gifting",
    "nitro",
    "payment",
    "payments",
    "premium",
    "purchase",
    "purchases",
    "redeem",
    "shop",
    "subscribe",
    "subscription",
];

const SECRET_WORDS: [&str; 3] = ["mfa", "password", "passkey"];
const ENDING_WORDS: [&str; 5] = ["delete", "deletion", "disable", "deactivate", "remove"];

/// Hands an event frame to Phoenix as if the screen had sent it.
pub type Sender = fn(&[u8]) -> bool;

static SENDER: RwLock<Option<Sender>> = RwLock::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unsupported,
    Missing,
    NotListened,
    OffLimits,
    Payload,
}

impl Refusal {
    pub const fn value(self) -> &'static str {
        match self {
            Refusal::Unsupported => "unsupported",
            Refusal::Missing => "missing",
            Refusal::NotListened => "not_listened",
            Refusal::OffLimits => "off_limits",
            Refusal::Payload => "payload",
        }
    }
}

pub fn set_sender(sender: Option<Sender>) {
    *SENDER.write().unwrap_or_else(PoisonError::into_inner) = sender;
}

fn sender() -> Option<Sender> {
    *SENDER.read().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_supported() -> bool {
    sender().is_some()
}

fn words(text: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut was_lower = false;

    for character in text.chars() {
        let starts_word = character.is_uppercase() && was_lower;
        was_lower = character.is_lowercase();

        if starts_word || !character.is_alphanumeric() {
            found.push(String::new());
        }

        if character.is_alphanumeric()
            && let Some(word) = found.last_mut()
        {
            word.extend(character.to_lowercase());
        }
    }

    found.retain(|word| !word.is_empty());

    found
}

fn is_off_limits(words: &[String]) -> bool {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));

    has(&PURCHASE_WORDS) || has(&SECRET_WORDS) || (has(&["account"]) && has(&ENDING_WORDS))
}

fn short_text_is_off_limits(text: &str) -> bool {
    let words = words(text);

    words.len() <= MOST_LABEL_WORDS && is_off_limits(&words)
}

fn names_a_guarded_control(record: &NodeRecord) -> bool {
    is_off_limits(&words(&record.identifier)) || short_text_is_off_limits(&record.label)
}

fn is_guarded(node: i32, record: &NodeRecord) -> bool {
    let above = core::iter::successors(Some(node), |node| children::discord_parent(*node))
        .skip(1)
        .take(MAX_ANCESTORS)
        .filter_map(children::node_record)
        .any(|record| names_a_guarded_control(&record));

    above
        || names_a_guarded_control(record)
        || texts_under(node)
            .iter()
            .any(|text| short_text_is_off_limits(text))
}

fn texts_under(node: i32) -> Vec<String> {
    let mut pending = vec![node];
    let mut seen = 0;
    let mut texts = Vec::new();

    while let Some(node) = pending.pop()
        && seen < MAX_TEXTS
    {
        seen += 1;
        texts.extend(children::node_record(node).map(|record| record.text));
        pending.extend(children::discord_children(node));
    }

    texts
}

fn named_value(value: &Value) -> Option<HostValue> {
    Some(match value {
        Value::Null => HostValue::Null,
        Value::Bool(flag) => HostValue::Bool(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => i32::try_from(whole).map_or(HostValue::Long(whole), HostValue::Int),
            None => HostValue::Double(number.as_f64()?),
        },
        Value::String(text) => HostValue::Text(text.clone()),
        Value::Array(items) => {
            HostValue::List(items.iter().map(named_value).collect::<Option<_>>()?)
        }
        Value::Object(fields) => HostValue::Fields(
            fields
                .iter()
                .map(|(name, value)| Some((property_named(name)?, named_value(value)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

fn frame(node: i32, event: &str, payload: &Value) -> Result<Vec<u8>, Refusal> {
    let event = property_named(event).ok_or(Refusal::NotListened)?;
    let mut frame = vec![FRAME, FRAME];
    frame.extend(node.to_le_bytes());
    frame.extend(event.to_le_bytes());

    if !payload.is_null() {
        let fields = payload
            .is_object()
            .then(|| named_value(payload))
            .flatten()
            .ok_or(Refusal::Payload)?;
        encode_value(&mut frame, &fields);
    }

    if frame.len() > MAX_PAYLOAD {
        return Err(Refusal::Payload);
    }

    Ok(frame)
}

/// The frame that sends `event` to the newest element Discord listens to it on.
pub fn prepared(
    identifier: &str,
    is_prefix: bool,
    event: &str,
    payload: &Value,
) -> Result<Vec<u8>, Refusal> {
    let found = children::identified(identifier, is_prefix);

    if found.is_empty() {
        return Err(Refusal::Missing);
    }

    let (node, record) = found
        .iter()
        .rev()
        .find(|(_, record)| record.events.iter().any(|name| name == event))
        .ok_or(Refusal::NotListened)?;

    if is_guarded(*node, record) {
        return Err(Refusal::OffLimits);
    }

    frame(*node, event, payload)
}

pub fn send(
    identifier: &str,
    is_prefix: bool,
    event: &str,
    payload: &Value,
) -> Result<(), Refusal> {
    let send = sender().ok_or(Refusal::Unsupported)?;
    let frame = prepared(identifier, is_prefix, event, payload)?;

    if send(&frame) {
        Ok(())
    } else {
        Err(Refusal::Unsupported)
    }
}
