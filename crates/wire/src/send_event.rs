use std::sync::{PoisonError, RwLock};

use serde_json::{Value, json};

use super::children::{self, NodeRecord};
use super::host_send::{HostValue, encode_value};
use super::message_menu::wire_row_of_message;
use super::properties::property_named;

const FRAME: u8 = 1;
const ROW_ACTION: &str = "rowAccessibilityAction";
const MAX_ANCESTORS: usize = 64;
const MAX_ROW_NODES: usize = 8;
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

/// Keeps an action for a message until Phoenix can take it.
pub type ActQueue = fn(u64, &str) -> bool;

static SENDER: RwLock<Option<Sender>> = RwLock::new(None);
static ACT_QUEUE: RwLock<Option<ActQueue>> = RwLock::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unsupported,
    Missing,
    NotListened,
    NotOffered,
    OffLimits,
    Payload,
}

impl Refusal {
    pub const fn value(self) -> &'static str {
        match self {
            Refusal::Unsupported => "unsupported",
            Refusal::Missing => "missing",
            Refusal::NotListened => "not_listened",
            Refusal::NotOffered => "not_offered",
            Refusal::OffLimits => "off_limits",
            Refusal::Payload => "payload",
        }
    }
}

pub fn set_sender(sender: Option<Sender>) {
    *SENDER.write().unwrap_or_else(PoisonError::into_inner) = sender;
}

/// Where frames are sent later than addons ask for them, the row of a message is looked up only then.
pub fn set_act_queue(queue: Option<ActQueue>) {
    *ACT_QUEUE.write().unwrap_or_else(PoisonError::into_inner) = queue;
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

/// The element an addon wants to send an event to.
pub enum Wanted {
    Identifier { identifier: String, is_prefix: bool },
    Node(i32),
}

impl Wanted {
    fn found(&self) -> Vec<(i32, NodeRecord)> {
        match self {
            Wanted::Identifier {
                identifier,
                is_prefix,
            } => children::identified(identifier, *is_prefix),
            Wanted::Node(node) => children::node_record(*node)
                .map(|record| (*node, record))
                .into_iter()
                .collect(),
        }
    }
}

/// The frame that sends `event` to the newest element Discord listens to it on.
pub fn prepared(wanted: &Wanted, event: &str, payload: &Value) -> Result<Vec<u8>, Refusal> {
    let found = wanted.found();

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

/// Hands Phoenix a finished frame.
pub fn deliver(frame: &[u8]) -> bool {
    sender().is_some_and(|send| send(frame))
}

fn is_omitted(list: i32, index: i64, action: &str) -> bool {
    let row = children::node_record(list)
        .and_then(|record| usize::try_from(index - i64::from(record.first)).ok())
        .and_then(|place| children::discord_children(list).get(place).copied());
    let mut nodes: Vec<i32> = row.into_iter().collect();
    let mut place = 0;

    while place < nodes.len() {
        let node = nodes[place];
        place += 1;

        if children::node_record(node).is_some_and(|record| {
            record
                .omitted_actions
                .iter()
                .any(|omitted| omitted == action)
        }) {
            return true;
        }

        let room = MAX_ROW_NODES - nodes.len();
        nodes.extend(children::discord_children(node).into_iter().take(room));
    }

    false
}

/// The frame that runs one of the actions Discord offers VoiceOver and TalkBack for a message on screen.
pub fn prepared_act(message: u64, action: &str) -> Result<Vec<u8>, Refusal> {
    let (mut list, mut index) = (0, 0);

    if unsafe { wire_row_of_message(message, &mut list, &mut index) } == 0 {
        return Err(Refusal::Missing);
    }

    if !children::node_record(list)
        .is_some_and(|record| record.events.iter().any(|event| event == ROW_ACTION))
    {
        return Err(Refusal::NotListened);
    }

    if is_omitted(list, index, action) {
        return Err(Refusal::NotOffered);
    }

    frame(list, ROW_ACTION, &json!({ "index": index, "name": action }))
}

pub fn act_on_message(message: u64, action: &str) -> Result<(), Refusal> {
    let frame = prepared_act(message, action)?;
    let queue = *ACT_QUEUE.read().unwrap_or_else(PoisonError::into_inner);

    if queue.map_or_else(|| deliver(&frame), |queue| queue(message, action)) {
        Ok(())
    } else {
        Err(Refusal::Unsupported)
    }
}

pub fn send(wanted: &Wanted, event: &str, payload: &Value) -> Result<(), Refusal> {
    if !is_supported() {
        return Err(Refusal::Unsupported);
    }

    if deliver(&prepared(wanted, event, payload)?) {
        Ok(())
    } else {
        Err(Refusal::Unsupported)
    }
}
