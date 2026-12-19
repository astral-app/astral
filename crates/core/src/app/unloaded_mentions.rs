use serde_json::{Value, json};

const UNLOADED: &str = "@unknown-user";
const REQUEST_GUILD_MEMBERS: i64 = 8;
const ANCESTORS: usize = 12;
const MAX_REQUESTED: usize = 100;
const SNOWFLAKE_DIGITS: std::ops::RangeInclusive<usize> = 17..=20;

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

fn embed_texts(embed: &Value) -> impl Iterator<Item = &str> {
    let fields = embed
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|field| [text(field.get("name")), text(field.get("value"))]);

    [
        text(embed.pointer("/author/name")),
        text(embed.get("title")),
        text(embed.get("description")),
        text(embed.pointer("/footer/text")),
    ]
    .into_iter()
    .chain(fields)
    .flatten()
}

fn mentioned_ids(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("<@").skip(1).filter_map(|part| {
        let part = part.strip_prefix('!').unwrap_or(part);
        let digits = part.bytes().take_while(u8::is_ascii_digit).count();

        (SNOWFLAKE_DIGITS.contains(&digits) && part[digits..].starts_with('>'))
            .then(|| part[..digits].to_owned())
    })
}

pub fn drawn_mentions(message: &Value) -> Vec<String> {
    let content = message.get("content").and_then(Value::as_str);
    let embeds = message
        .get("embeds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(embed_texts);

    content
        .into_iter()
        .chain(embeds)
        .flat_map(mentioned_ids)
        .collect()
}

pub fn unloaded_users(message: &Value, known: impl Fn(&str) -> bool) -> Vec<String> {
    let resolved: Vec<&str> = message
        .get("mentions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|user| user.get("id").and_then(Value::as_str))
        .collect();
    let mut users: Vec<String> = drawn_mentions(message)
        .into_iter()
        .filter(|id| !resolved.contains(&id.as_str()) && !known(id))
        .collect();
    users.sort_unstable();
    users.dedup();
    users.truncate(MAX_REQUESTED);

    users
}

pub fn shows_unloaded_user(text: &str) -> bool {
    text.contains(UNLOADED)
}

fn message_of_node(node: i32) -> u64 {
    let _held = super::state::wire();
    let mut current = node;

    for _ in 0..ANCESTORS {
        let message = crate::wire::message_menu::astral_wire_message_for_node(current);

        if message != 0 {
            return message;
        }

        let Some(parent) = crate::wire::children::discord_parent(current) else {
            return 0;
        };
        current = parent;
    }

    0
}

pub fn press(node: i32) -> bool {
    let shown = crate::wire::children::node_record(node).map(|record| record.text);

    if !shown.as_deref().is_some_and(shows_unloaded_user) {
        return false;
    }

    let message = message_of_node(node);

    if message == 0 {
        return false;
    }

    let message = message.to_string();
    let channel = crate::discord::cache::message_channel(&message)
        .unwrap_or_else(|| crate::wire::ids::current_channel().to_string());
    let Some(guild) = crate::discord::cache::channel_guild(&channel) else {
        return false;
    };
    let Some(stored) = crate::discord::cache::raw_message(&channel, &message) else {
        return false;
    };
    let users = unloaded_users(&stored, |user| {
        crate::discord::cache::member(&guild, user).is_some()
    });

    if users.is_empty() {
        return false;
    }

    let request = json!({"guild_id": guild, "user_ids": users, "presences": false});

    crate::lua::host::outgoing::send(REQUEST_GUILD_MEMBERS, &request).unwrap_or_else(|error| {
        super::host::log(&format!(
            "Failed to request unloaded mentions in {message}: {error}"
        ));
        false
    })
}
