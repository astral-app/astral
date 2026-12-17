use astral_mirror::{Command, CommandGroup, ME, NamedEmoji, Snapshot, Suggested};
use serde_json::{Value, json};

const EMOJI: &str = include_str!(concat!(env!("OUT_DIR"), "/emoji.txt"));
const MIN_EMOJI_LETTERS: usize = 2;
const MAX_EMOJI: usize = 10;
const MAX_PEOPLE: usize = 10;
const BUILT_IN: &str = "Built-In";
const BUILT_IN_ICON: &str = "res://rn_ic_emoji_recent_color_24px";
const APP_ICONS: &str = "https://cdn.discordapp.com/app-icons";
const NO_ICON: &str = "res://rn_no_app_icon";
const CHAT_INPUT: u64 = 1;
const STRING: u64 = 3;
const INTEGER: u64 = 4;
const BOOLEAN: u64 = 5;
const NUMBER: u64 = 10;

const BUILT_INS: [(&str, &str); 5] = [
    ("me", "Displays text with emphasis."),
    ("shrug", "Appends ¯\\_(ツ)_/¯ to your message."),
    ("spoiler", "Marks your message as a spoiler."),
    ("tableflip", "Appends (╯°□°)╯︵ ┻━┻ to your message."),
    ("unflip", "Appends ┬─┬ノ( º _ ºノ) to your message."),
];

enum Token<'a> {
    Command(&'a str),
    Emoji(&'a str),
    Person(&'a str),
}

fn token(draft: &str) -> Option<Token<'_>> {
    if let Some(typed) = draft.strip_prefix('/') {
        return (!typed.contains(char::is_whitespace)).then_some(Token::Command(typed));
    }

    let word = draft.rsplit(char::is_whitespace).next()?;

    if let Some(typed) = word.strip_prefix(':') {
        let named = typed
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '+' | '-'));
        return (named && typed.len() >= MIN_EMOJI_LETTERS).then_some(Token::Emoji(typed));
    }

    word.strip_prefix('@').map(Token::Person)
}

pub fn wants_commands(draft: &str) -> bool {
    matches!(token(draft), Some(Token::Command(_)))
}

fn emoji_named(typed: &str) -> Vec<NamedEmoji> {
    let typed = typed.to_lowercase();
    let mut found: Vec<(bool, NamedEmoji)> = EMOJI
        .lines()
        .filter_map(|line| {
            let (surrogates, names) = line.split_once(' ')?;
            let name = names.split(' ').find(|name| name.contains(&typed))?;

            Some((
                !name.starts_with(&typed),
                NamedEmoji {
                    name: name.to_owned(),
                    surrogates: surrogates.to_owned(),
                },
            ))
        })
        .collect();
    found.sort_by_key(|(inside, _)| *inside);

    found
        .into_iter()
        .take(MAX_EMOJI)
        .map(|(_, emoji)| emoji)
        .collect()
}

pub fn name_of(emoji: &str) -> Option<&'static str> {
    let bare = emoji.trim_end_matches('\u{fe0f}');

    EMOJI.lines().find_map(|line| {
        let (surrogates, names) = line.split_once(' ')?;

        (surrogates.trim_end_matches('\u{fe0f}') == bare)
            .then(|| names.split(' ').next())
            .flatten()
    })
}

fn people_named(snapshot: &Snapshot, typed: &str) -> Vec<String> {
    let typed = typed.to_lowercase();
    let mut found: Vec<(bool, String, String)> = snapshot
        .people
        .iter()
        .filter_map(|(id, person)| {
            let name = person.name.to_lowercase();
            let username = person.username.to_lowercase();
            let starts = name.starts_with(&typed) || username.starts_with(&typed);

            (starts || name.contains(&typed) || username.contains(&typed))
                .then(|| (!starts, name, id.clone()))
        })
        .collect();
    found.sort();

    found
        .into_iter()
        .take(MAX_PEOPLE)
        .map(|(_, _, id)| id)
        .collect()
}

pub fn suggested(draft: &str, snapshot: &Snapshot, index: &Value) -> Suggested {
    match token(draft) {
        Some(Token::Command(typed)) => {
            let groups = groups(index, typed);

            if groups.is_empty() {
                Suggested::Nothing
            } else {
                Suggested::Commands(groups)
            }
        }
        Some(Token::Emoji(typed)) => {
            let found = emoji_named(typed);

            if found.is_empty() {
                Suggested::Nothing
            } else {
                Suggested::Emoji(typed.to_owned(), found)
            }
        }
        Some(Token::Person(typed)) => {
            let people = people_named(snapshot, typed);

            if people.is_empty() {
                Suggested::Nothing
            } else {
                Suggested::People(people)
            }
        }
        None => Suggested::Nothing,
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

fn listed(index: &Value) -> impl Iterator<Item = &Value> {
    index["application_commands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|command| command["type"].as_u64().unwrap_or(CHAT_INPUT) == CHAT_INPUT)
}

fn groups(index: &Value, typed: &str) -> Vec<CommandGroup> {
    let typed = typed.to_lowercase();
    let matches = |name: &str| name.to_lowercase().starts_with(&typed);
    let apps = index["applications"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|app| {
            let id = text(app, "id");

            CommandGroup {
                name: text(app, "name").to_owned(),
                icon: app["icon"].as_str().map_or_else(
                    || NO_ICON.to_owned(),
                    |icon| format!("{APP_ICONS}/{id}/{icon}.png?size=96"),
                ),
                commands: listed(index)
                    .filter(|command| command["application_id"] == id)
                    .filter(|command| matches(text(command, "name")))
                    .map(|command| Command {
                        id: text(command, "id").to_owned(),
                        name: text(command, "name").to_owned(),
                        description: text(command, "description").to_owned(),
                    })
                    .collect(),
            }
        });
    let built_in = CommandGroup {
        name: BUILT_IN.to_owned(),
        icon: BUILT_IN_ICON.to_owned(),
        commands: BUILT_INS
            .iter()
            .filter(|(name, _)| matches(name))
            .map(|(name, description)| Command {
                id: (*name).to_owned(),
                name: (*name).to_owned(),
                description: (*description).to_owned(),
            })
            .collect(),
    };

    apps.chain(std::iter::once(built_in))
        .filter(|group| !group.commands.is_empty())
        .collect()
}

fn without_token(draft: &str) -> &str {
    let start = draft
        .char_indices()
        .rev()
        .find(|(_, letter)| letter.is_whitespace())
        .map_or(0, |(at, letter)| at + letter.len_utf8());

    &draft[..start]
}

pub fn pick_emoji(draft: &str, label: &str) -> String {
    let name = label.trim_matches(':');
    let surrogates = EMOJI
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, names)| names.split(' ').any(|known| known == name))
        .map_or(label, |(surrogates, _)| surrogates);

    format!("{}{surrogates} ", without_token(draft))
}

pub fn pick_person(draft: &str, snapshot: &Snapshot, id: &str) -> String {
    format!("{}@{} ", without_token(draft), snapshot.person(id).username)
}

pub fn pick_command(index: &Value, id: &str) -> Option<String> {
    let name = listed(index)
        .find(|command| command["id"] == id)
        .map(|command| text(command, "name"))
        .or_else(|| {
            BUILT_INS
                .iter()
                .map(|(name, _)| *name)
                .find(|name| *name == id)
        })?;

    Some(format!("/{name} "))
}

pub fn with_mentions(content: &str, snapshot: &Snapshot, me: &str) -> String {
    content
        .split_inclusive(char::is_whitespace)
        .map(|word| {
            let name = word.trim_end();
            let mentioned = name.strip_prefix('@').and_then(|name| {
                snapshot
                    .people
                    .iter()
                    .find(|(_, person)| !name.is_empty() && person.username == name)
            });

            mentioned.map_or_else(
                || word.to_owned(),
                |(id, _)| {
                    let id = if id == ME { me } else { id };
                    format!("<@{id}>{}", &word[name.len()..])
                },
            )
        })
        .collect()
}

pub fn without_mentions(content: &str, snapshot: &Snapshot, me: &str) -> String {
    snapshot
        .people
        .iter()
        .fold(content.to_owned(), |shown, (id, person)| {
            let id = if id == ME { me } else { id };

            shown.replace(&format!("<@{id}>"), &format!("@{}", person.username))
        })
}

pub fn built_in(content: &str) -> Option<String> {
    let (name, rest) = content
        .strip_prefix('/')?
        .split_once(char::is_whitespace)
        .unwrap_or((content.strip_prefix('/')?, ""));
    let rest = rest.trim();
    let after = |face: &str| format!("{rest} {face}").trim_start().to_owned();

    match name {
        "me" if !rest.is_empty() => Some(format!("_{rest}_")),
        "spoiler" if !rest.is_empty() => Some(format!("||{rest}||")),
        "shrug" => Some(after("¯\\\\\\_(ツ)\\_/¯")),
        "tableflip" => Some(after("(╯°□°)╯︵ ┻━┻")),
        "unflip" => Some(after("┬─┬ノ( º _ ºノ)")),
        _ => None,
    }
}

fn typed_value(kind: u64, value: &str) -> Value {
    let number = || {
        value
            .parse::<f64>()
            .map_or_else(|_| json!(value), |number| json!(number))
    };

    match kind {
        INTEGER => value
            .parse::<i64>()
            .map_or_else(|_| json!(value), |number| json!(number)),
        NUMBER => number(),
        BOOLEAN => json!(value.eq_ignore_ascii_case("true")),
        _ => json!(value),
    }
}

fn named_values<'a>(options: &'a [Value], rest: &'a str) -> Vec<(&'a Value, &'a str)> {
    let starts: Vec<(usize, &Value)> = {
        let mut starts: Vec<(usize, &Value)> = options
            .iter()
            .filter_map(|option| {
                let label = format!("{}:", text(option, "name"));
                rest.match_indices(&label)
                    .map(|(at, _)| at)
                    .find(|at| *at == 0 || rest[..*at].ends_with(char::is_whitespace))
                    .map(|at| (at, option))
            })
            .collect();
        starts.sort_by_key(|(at, _)| *at);
        starts
    };

    if starts.is_empty() {
        return options
            .first()
            .filter(|_| !rest.is_empty())
            .map(|option| (option, rest))
            .into_iter()
            .collect();
    }

    starts
        .iter()
        .enumerate()
        .map(|(place, (at, option))| {
            let from = at + text(option, "name").len() + 1;
            let to = starts.get(place + 1).map_or(rest.len(), |(next, _)| *next);
            (*option, rest[from..to].trim())
        })
        .collect()
}

pub enum Asked {
    Run(Value),
    Missing(String),
}

pub fn interaction(
    content: &str,
    index: &Value,
    channel: &str,
    guild: Option<&str>,
) -> Option<Asked> {
    let typed = content.strip_prefix('/')?;
    let (name, rest) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    let command = listed(index).find(|command| text(command, "name") == name)?;
    let options = command["options"].as_array().cloned().unwrap_or_default();
    let given = named_values(&options, rest.trim());
    let missing = options.iter().find(|option| {
        option["required"] == true
            && !given
                .iter()
                .any(|(known, _)| known["name"] == option["name"])
    });

    if let Some(option) = missing {
        return Some(Asked::Missing(text(option, "name").to_owned()));
    }

    let values: Vec<Value> = given
        .iter()
        .map(|(option, value)| {
            let kind = option["type"].as_u64().unwrap_or(STRING);
            json!({ "name": option["name"], "type": kind, "value": typed_value(kind, value) })
        })
        .collect();

    Some(Asked::Run(json!({
        "type": 2,
        "application_id": command["application_id"],
        "guild_id": guild,
        "channel_id": channel,
        "data": {
            "id": command["id"],
            "version": command["version"],
            "name": name,
            "type": CHAT_INPUT,
            "options": values,
            "application_command": command,
            "attachments": [],
        },
    })))
}
