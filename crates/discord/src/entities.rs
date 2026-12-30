use serde_json::{Value, json};

use super::cache;

pub const KINDS: [&str; 4] = ["users", "channels", "guilds", "roles"];
const SCAN_LIMIT: usize = 200;
const DEFAULT_AVATARS: u64 = 6;
const CHANNEL_ICON: &str = "res://ic_mana_text";
const ROLE_ICON: &str = "res://ic_mana_shield_user";
const SERVER_ICON: &str = "res://ic_mana_server";

pub fn valid_kind(kind: &str) -> bool {
    KINDS.contains(&kind)
}

pub fn ids(value: &str) -> Vec<String> {
    let mut seen = Vec::new();

    for id in value
        .lines()
        .map(str::trim)
        .filter(|id| cache::snowflake(id))
    {
        if !seen.iter().any(|existing| existing == id) {
            seen.push(id.to_owned());
        }
    }

    seen
}

pub fn joined(ids: &[String]) -> String {
    ids.join("\n")
}

fn text(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn entity(id: &str, name: &str, detail: &str, image: &str) -> Value {
    json!({ "id": id, "name": name, "detail": detail, "image": image })
}

fn user_entity(user: &Value) -> Option<Value> {
    let id = text(user, "id");
    let username = text(user, "username");

    if id.is_empty() || username.is_empty() {
        return None;
    }

    let global = text(user, "global_name");
    let avatar = text(user, "avatar");

    let image = if avatar.is_empty() {
        let index = id
            .parse::<u64>()
            .map_or(0, |snowflake| (snowflake >> 22) % DEFAULT_AVATARS);
        format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
    } else {
        format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=64")
    };

    let name = if global.is_empty() {
        username.clone()
    } else {
        global
    };

    Some(entity(&id, &name, &format!("@{username}"), &image))
}

fn guild_entity(guild: &Value) -> Option<Value> {
    let id = text(guild, "id");
    let name = text(guild, "name");

    if id.is_empty() || name.is_empty() {
        return None;
    }

    let icon = text(guild, "icon");

    let image = if icon.is_empty() {
        SERVER_ICON.to_owned()
    } else {
        format!("https://cdn.discordapp.com/icons/{id}/{icon}.png?size=64")
    };

    Some(entity(&id, &name, "", &image))
}

fn guild_name(guild_id: &str) -> String {
    cache::guild(guild_id)
        .map(|guild| text(&guild, "name"))
        .unwrap_or_default()
}

fn channel_entity(id: &str) -> Option<Value> {
    let name = cache::channel_name(id).filter(|name| !name.is_empty())?;
    let detail = cache::channel_guild(id)
        .map(|guild| guild_name(&guild))
        .unwrap_or_default();
    Some(entity(id, &format!("#{name}"), &detail, CHANNEL_ICON))
}

fn roles() -> Vec<Value> {
    let guilds = cache::guilds();
    let mut found = Vec::new();

    for listed in guilds.as_array().into_iter().flatten() {
        let Some(guild) = cache::guild(&text(listed, "id")) else {
            continue;
        };

        let server = text(&guild, "name");

        for role in guild
            .get("roles")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|roles| roles.values())
        {
            let name = text(role, "name");

            if !name.is_empty() && name != "@everyone" {
                found.push(entity(&text(role, "id"), &name, &server, ROLE_ICON));
            }
        }
    }

    found
}

pub fn resolve(kind: &str, id: &str) -> Option<Value> {
    match kind {
        "users" => cache::user(id).as_deref().and_then(user_entity),
        "guilds" => cache::guild(id).as_deref().and_then(guild_entity),
        "channels" => channel_entity(id),
        "roles" => roles().into_iter().find(|role| text(role, "id") == id),
        _ => None,
    }
}

fn named(entity: &Value, needle: &str) -> bool {
    [text(entity, "name"), text(entity, "detail")]
        .iter()
        .any(|field| field.to_lowercase().contains(needle))
}

pub fn search(kind: &str, query: &str, limit: usize) -> Vec<Value> {
    let needle = query.trim().trim_start_matches(['@', '#']).to_lowercase();

    if needle.is_empty() || !valid_kind(kind) {
        return Vec::new();
    }

    if cache::snowflake(&needle) {
        return resolve(kind, &needle).into_iter().collect();
    }

    let candidates: Vec<Value> = match kind {
        "users" => cache::stored_matching("users", &needle, SCAN_LIMIT)
            .into_iter()
            .filter_map(|(id, _)| cache::user(&id).as_deref().and_then(user_entity))
            .collect(),
        "guilds" => cache::guilds()
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|guild| {
                cache::guild(&text(guild, "id"))
                    .as_deref()
                    .and_then(guild_entity)
            })
            .collect(),
        "channels" => cache::stored_matching("channels", &needle, SCAN_LIMIT)
            .into_iter()
            .filter_map(|(key, _)| key.rsplit(':').next().and_then(channel_entity))
            .collect(),
        _ => roles(),
    };

    let mut matches: Vec<Value> = candidates
        .into_iter()
        .filter(|entity| named(entity, &needle))
        .collect();
    matches.sort_by_key(|entity| {
        let name = text(entity, "name").to_lowercase();
        (!name.trim_start_matches('#').starts_with(&needle), name)
    });
    matches.dedup_by(|left, right| text(left, "id") == text(right, "id"));
    matches.truncate(limit);
    matches
}
