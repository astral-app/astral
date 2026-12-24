//! What addons get of Discord's first message on accounts where the whole would not fit in the
//! memory an addon has.

use sonic_rs::{JsonValueTrait, LazyValue};

pub(super) const READY: &str = "READY";

/// Above this, reading the server list ran addons out of memory.
const WHOLE_READY: usize = 3 << 20;

const LONGEST_FIELD: usize = 1 << 20;
const LONGEST_SERVER_LIST: usize = 1 << 20;
const SERVERS: &str = "guilds";
const CHANNELS: &str = "channels";
const CHANNEL_FIELDS: [&str; 5] = ["id", "name", "nsfw", "parent_id", "type"];

fn fields_of(object: &str) -> impl Iterator<Item = (String, LazyValue<'_>)> {
    sonic_rs::to_object_iter(object)
        .map_while(Result::ok)
        .map(|(name, value)| (name.to_string(), value))
}

fn object_of(fields: impl Iterator<Item = (String, String)>) -> String {
    let fields: Vec<String> = fields
        .map(|(name, value)| format!("{}:{value}", serde_json::Value::from(name)))
        .collect();

    format!("{{{}}}", fields.join(","))
}

fn list_of(list: &str, change: impl Fn(&str) -> String) -> String {
    let items: Vec<String> = sonic_rs::to_array_iter(list)
        .map_while(Result::ok)
        .map(|item| change(item.as_raw_str()))
        .collect();

    format!("[{}]", items.join(","))
}

fn channel(whole: &str) -> String {
    object_of(
        fields_of(whole)
            .filter(|(name, _)| CHANNEL_FIELDS.contains(&name.as_str()))
            .map(|(name, value)| (name, value.as_raw_str().to_owned())),
    )
}

fn server(whole: &str, with_channels: bool) -> String {
    object_of(fields_of(whole).filter_map(|(name, value)| {
        let text = value.as_raw_str();

        match name.as_str() {
            CHANNELS if with_channels => Some((name, list_of(text, channel))),
            _ => (!value.is_array()).then(|| (name, text.to_owned())),
        }
    }))
}

fn servers(whole: &str) -> String {
    let list = list_of(whole, |whole| server(whole, true));

    if list.len() <= LONGEST_SERVER_LIST {
        list
    } else {
        list_of(whole, |whole| server(whole, false))
    }
}

pub(super) fn shorten(data: &str) -> String {
    let kept = fields_of(data).filter_map(|(name, value)| {
        let text = value.as_raw_str();

        match name.as_str() {
            SERVERS => Some((name, servers(text))),
            _ => (text.len() <= LONGEST_FIELD).then(|| (name, text.to_owned())),
        }
    });

    object_of(kept.chain([("shortened".to_owned(), "true".to_owned())]))
}

pub(super) fn is_too_long(kind: &str, data: &str) -> bool {
    kind == READY && data.len() > WHOLE_READY
}

/// Puts back what an addon was not shown, so that its changes cannot remove it.
pub(super) fn keep_left_out(whole: &serde_json::Value, changed: &mut serde_json::Value) {
    let Some(changed) = changed.as_object_mut() else {
        return;
    };

    if changed.remove("shortened").is_none() {
        return;
    }

    for (name, value) in whole.as_object().into_iter().flatten() {
        if name == SERVERS || !changed.contains_key(name) {
            changed.insert(name.clone(), value.clone());
        }
    }
}
