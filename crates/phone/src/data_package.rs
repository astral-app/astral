use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

const MOST_MESSAGES: usize = 200;
const ME: &str = astral_mirror::ME;
const FRIEND: i64 = 1;

pub type Files = BTreeMap<String, String>;

struct Channel {
    id: String,
    kind: &'static str,
    name: String,
    guild: Option<(String, String)>,
    recipients: Vec<String>,
}

fn read(files: &Files, path: &str) -> Value {
    files
        .get(path)
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or(Value::Null)
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value.as_str().map(str::to_ascii_uppercase).as_deref() {
        Some("DM") => "dm",
        Some("GROUP_DM") => "group",
        Some("GUILD_VOICE" | "GUILD_STAGE_VOICE") => "voice",
        Some("GUILD_FORUM") => "forum",
        Some("PUBLIC_THREAD" | "PRIVATE_THREAD" | "ANNOUNCEMENT_THREAD") => "thread",
        Some(_) => "text",
        None => match value.as_i64() {
            Some(1) => "dm",
            Some(3) => "group",
            Some(2 | 13) => "voice",
            Some(15) => "forum",
            Some(10..=12) => "thread",
            _ => "text",
        },
    }
}

fn channel_folders(files: &Files) -> BTreeSet<String> {
    files
        .keys()
        .filter_map(|path| path.strip_prefix("messages/"))
        .filter_map(|rest| rest.split_once('/').map(|(folder, _)| folder.to_owned()))
        .collect()
}

fn channel_in(files: &Files, folder: &str, names: &Value) -> Option<Channel> {
    let raw = read(files, &format!("messages/{folder}/channel.json"));
    let id = text_of(&raw["id"]).or_else(|| folder.strip_prefix('c').map(str::to_owned))?;
    let guild = text_of(&raw["guild"]["id"]).map(|guild| {
        let name = text_of(&raw["guild"]["name"]).unwrap_or_default();
        (guild, name)
    });
    let name = text_of(&raw["name"])
        .or_else(|| text_of(&names[&id]))
        .unwrap_or_else(|| format!("channel-{id}"));
    let recipients = raw["recipients"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(text_of)
        .collect();

    Some(Channel {
        id,
        kind: kind_of(&raw["type"]),
        name,
        guild,
        recipients,
    })
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        match (character, quoted) {
            ('"', true) if characters.peek() == Some(&'"') => {
                field.push('"');
                characters.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            ('\r', false) => {}
            _ => field.push(character),
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }

    rows
}

fn raw_messages(files: &Files, folder: &str) -> Vec<(String, String)> {
    let json = read(files, &format!("messages/{folder}/messages.json"));

    if let Some(list) = json.as_array() {
        return list
            .iter()
            .filter_map(|message| {
                Some((
                    text_of(&message["ID"]).or_else(|| text_of(&message["id"]))?,
                    text_of(&message["Contents"])
                        .or_else(|| text_of(&message["content"]))
                        .unwrap_or_default(),
                ))
            })
            .collect();
    }

    files
        .get(&format!("messages/{folder}/messages.csv"))
        .map(|text| {
            csv_rows(text)
                .into_iter()
                .skip(1)
                .filter_map(|row| {
                    Some((
                        row.first()?.clone(),
                        row.get(2).cloned().unwrap_or_default(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn snowflake(id: &str) -> u128 {
    id.parse().unwrap_or_default()
}

fn messages_of(files: &Files, folder: &str) -> Vec<Value> {
    let mut messages = raw_messages(files, folder);
    messages.sort_by_key(|(id, _)| snowflake(id));
    let skip = messages.len().saturating_sub(MOST_MESSAGES);

    messages
        .into_iter()
        .skip(skip)
        .filter(|(id, content)| !id.is_empty() && !content.is_empty())
        .map(|(id, content)| json!({ "id": id, "author": ME, "content": content }))
        .collect()
}

fn person(user: &Value) -> Value {
    let username = text_of(&user["username"]).unwrap_or_default();
    let name = text_of(&user["global_name"])
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| username.clone());

    json!({ "name": name, "username": username })
}

fn guild_names(files: &Files) -> BTreeMap<String, String> {
    let mut names: BTreeMap<String, String> = read(files, "servers/index.json")
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, name)| Some((id.clone(), text_of(name)?)))
        .collect();

    for path in files.keys().filter(|path| path.ends_with("/guild.json")) {
        let guild = read(files, path);

        if let (Some(id), Some(name)) = (text_of(&guild["id"]), text_of(&guild["name"])) {
            names.insert(id, name);
        }
    }

    names
}

fn friends_of(account: &Value) -> (Vec<Value>, Map<String, Value>) {
    let mut friends = Vec::new();
    let mut contacts = Map::new();

    for relationship in account["relationships"].as_array().into_iter().flatten() {
        let Some(id) =
            text_of(&relationship["id"]).or_else(|| text_of(&relationship["user"]["id"]))
        else {
            continue;
        };

        contacts.insert(id.clone(), person(&relationship["user"]));

        if relationship["type"].as_i64() == Some(FRIEND) {
            friends.push(json!({ "id": id, "since_ms": 0 }));
        }
    }

    (friends, contacts)
}

/// Turns the JSON and CSV files of a Discord data package into the simulated phone's world: one server and the DMs.
/// Paths are lowercased and relative to the package root, like `messages/c123/messages.json`.
pub fn snapshot(files: &Files, chosen: Option<&str>) -> Value {
    let account = read(files, "account/user.json");
    let me = text_of(&account["id"]).unwrap_or_default();
    let names = read(files, "messages/index.json");
    let guilds = guild_names(files);
    let channels: Vec<(String, Channel)> = channel_folders(files)
        .into_iter()
        .filter_map(|folder| Some((folder.clone(), channel_in(files, &folder, &names)?)))
        .collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();

    for (folder, channel) in &channels {
        if let Some((guild, _)) = &channel.guild {
            *counts.entry(guild.clone()).or_default() += raw_messages(files, folder).len();
        }
    }

    let servers: Vec<Value> = guilds
        .iter()
        .map(|(id, name)| json!({ "id": id, "name": name, "messages": counts.get(id).copied().unwrap_or(0) }))
        .collect();
    let server = chosen.map(str::to_owned).or_else(|| {
        counts
            .iter()
            .max_by_key(|(_, count)| **count)
            .map(|(id, _)| id.clone())
    });
    let (friends, contacts) = friends_of(&account);
    let mine = person(&account);
    let mut people = Map::new();
    people.insert(ME.to_owned(), mine.clone());
    let mut server_channels = Vec::new();
    let mut directs = Vec::new();
    let mut messages = Map::new();

    for (folder, channel) in &channels {
        let in_server = channel.guild.as_ref().map(|(guild, _)| guild) == server.as_ref();
        let direct = matches!(channel.kind, "dm" | "group");

        if !in_server && !direct || channel.kind == "thread" {
            continue;
        }

        let kept = messages_of(files, folder);

        if direct {
            let others: Vec<&String> = channel.recipients.iter().filter(|id| **id != me).collect();
            let people: Vec<&str> = others.iter().map(|id| id.as_str()).collect();
            let name = others
                .first()
                .and_then(|id| contacts.get(*id))
                .and_then(|person| person["name"].as_str())
                .map_or_else(|| channel.name.clone(), str::to_owned);
            directs.push(json!({
                "id": channel.id, "name": name, "kind": channel.kind, "writable": true,
                "people": people,
            }));
        } else {
            server_channels.push(json!({
                "id": channel.id, "name": channel.name, "kind": channel.kind, "writable": true,
            }));
        }

        if !kept.is_empty() {
            messages.insert(channel.id.clone(), Value::Array(kept));
        }
    }

    let server_name = server
        .as_ref()
        .and_then(|id| {
            guilds.get(id).cloned().or_else(|| {
                channels.iter().find_map(|(_, channel)| {
                    channel
                        .guild
                        .as_ref()
                        .filter(|(guild, _)| guild == id)
                        .map(|(_, name)| name.clone())
                })
            })
        })
        .unwrap_or_else(|| "Your data package".to_owned());

    json!({
        "servers": servers,
        "server": server,
        "me": { "id": me, "name": mine["name"], "username": mine["username"] },
        "snapshot": {
            "server": { "name": server_name, "members": people.len(), "online": 1 },
            "channels": server_channels,
            "people": people,
            "messages": messages,
            "me": me,
            "directs": directs,
            "contacts": contacts,
            "friends": friends,
        },
    })
}
