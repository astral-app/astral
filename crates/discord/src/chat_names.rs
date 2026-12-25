use std::path::Path;

use serde_json::Value;

use astral_base::sqlite_api::{self as sqlite, Database};

use crate::cache::{open_read_only, parsed, store_path, unpadded};

const DIRECT: &str = "SELECT k, v FROM channels WHERE k < '00000000000000000000;'";

const NAMED: &str = "SELECT c.k, json_extract(g.v, '$.properties.name'), json_extract(p.v, '$.name') \
     FROM channels c \
     LEFT JOIN guilds g ON g.k = substr(c.k, 1, 20) \
     LEFT JOIN channels p ON p.k = substr(c.k, 1, 21) || \
     substr('00000000000000000000' || json_extract(c.v, '$.parent_id'), -20) \
     WHERE json_extract(c.v, '$.name') = ?1 AND c.k > '00000000000000000000;'";

const NAMES: &str = "SELECT json_extract(u.v, '$.global_name'), json_extract(u.v, '$.username'), \
     json_extract(r.v, '$.nickname') \
     FROM users u LEFT JOIN relationships r ON r.k = u.k WHERE u.k = ?1";

fn text(statement: &sqlite::Statement, column: i32) -> String {
    String::from_utf8_lossy(&statement.text(column)).into_owned()
}

fn channel_of(key: &str) -> String {
    unpadded(key.rsplit(':').next().unwrap_or(key))
}

fn only(mut found: Vec<String>) -> Option<String> {
    found.sort();
    found.dedup();

    (found.len() == 1).then(|| found.remove(0))
}

fn channel_words(shown: &str) -> impl Iterator<Item = &str> {
    shown.split('#').skip(1).filter_map(|rest| {
        rest.split([',', ')', ' ', '\n'])
            .next()
            .filter(|name| !name.is_empty())
    })
}

fn channel_named(database: &Database, name: &str, shown: &str) -> Option<String> {
    let mut statement = database.prepare(NAMED, &[name.as_bytes()]);
    let mut found = Vec::new();
    let mut described = Vec::new();

    while statement.step() == sqlite::ROW {
        let channel = channel_of(&text(&statement, 0));

        let mentioned = [1, 2]
            .into_iter()
            .map(|column| text(&statement, column))
            .any(|place| !place.is_empty() && shown.contains(&place));

        if mentioned {
            described.push(channel.clone());
        }

        found.push(channel);
    }

    only(described).or_else(|| only(found))
}

fn names_of(database: &Database, user_key: &str) -> Vec<String> {
    let mut statement = database.prepare(NAMES, &[user_key.as_bytes()]);

    if statement.step() != sqlite::ROW {
        return Vec::new();
    }

    (0..3).map(|column| text(&statement, column)).collect()
}

fn recipients(channel: &Value) -> Vec<String> {
    let listed = channel["recipient_ids"].as_array().into_iter().flatten();
    let embedded = channel["recipients"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|user| &user["id"]);

    listed
        .chain(embedded)
        .filter_map(Value::as_str)
        .map(|id| format!("{id:0>20}"))
        .collect()
}

fn direct_named(database: &Database, lines: &[&str]) -> Option<String> {
    let is_shown = |name: &str| !name.is_empty() && lines.contains(&name);
    let mut statement = database.prepare(DIRECT, &[]);
    let mut groups = Vec::new();
    let mut direct = Vec::new();

    while statement.step() == sqlite::ROW {
        let Some(channel) = parsed(Some(statement.blob(1)), true) else {
            continue;
        };

        let id = channel_of(&text(&statement, 0));

        if channel["name"].as_str().is_some_and(is_shown) {
            groups.push(id);
            continue;
        }

        if let [person] = recipients(&channel).as_slice()
            && names_of(database, person).iter().any(|name| is_shown(name))
        {
            direct.push(id);
        }
    }

    only(groups).or_else(|| only(direct))
}

/// The chat a notification of Discord names in its title and subtitle, or nothing when more than one fits.
pub fn chat_in(store: &Path, title: &str, subtitle: &str) -> Option<String> {
    let database = open_read_only(store)?;
    let shown = format!("{title}\n{subtitle}");
    let mut channels = channel_words(&shown).peekable();

    if channels.peek().is_some() {
        return channels.find_map(|name| channel_named(&database, name, &shown));
    }

    direct_named(&database, &[title.trim(), subtitle.trim()])
}

pub fn chat(title: &str, subtitle: &str) -> Option<String> {
    chat_in(&store_path()?, title, subtitle)
}
