use serde_json::json;
use toml::{Table, Value};

use super::{PAUSE, Track};
use crate::scenario::{FIRST_SCREENS, typed};
use crate::silence::Again;
use crate::web_answers::WebReply;

const DEFAULT_SECONDS: f64 = 10.0;
const COMPOSER: &str = "composer";
const TEXT: &str = "text:";
const ID: &str = "id:";
const LINK: &str = "astral://";
const SETTINGS: &str = "settings ";

/// What a step does on the simulated phone.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Do(Again),
    Link(String),
    Answer(String),
    Look {
        locator: String,
        present: bool,
    },
    Eval {
        plugin: Option<String>,
        code: String,
        expect: Option<String>,
    },
    Nothing,
}

const KINDS: [(&str, Track); 17] = [
    ("press", Track::Taps),
    ("touch", Track::Taps),
    ("hold", Track::Taps),
    ("type", Track::Taps),
    ("submit", Track::Taps),
    ("slide", Track::Taps),
    ("back", Track::Taps),
    ("open", Track::Taps),
    ("person", Track::People),
    ("receive", Track::Network),
    ("answer", Track::Network),
    ("wait", Track::Time),
    ("gone", Track::Time),
    ("eval", Track::Time),
    ("screenshot", Track::Time),
    ("push", Track::Time),
    (PAUSE, Track::Time),
];

fn kind_of(fields: &Table) -> Option<(&'static str, Track)> {
    KINDS
        .into_iter()
        .find(|(kind, _)| fields.contains_key(*kind))
}

fn word(fields: &Table, name: &str) -> String {
    match fields.get(name) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

fn field(fields: &Table, name: &str) -> Option<String> {
    fields.get(name).and_then(Value::as_str).map(str::to_owned)
}

pub(super) fn described(fields: &Table) -> (Track, String, String) {
    let Some((kind, track)) = kind_of(fields) else {
        return (Track::Time, String::new(), String::new());
    };

    match kind {
        "eval" => match typed(&word(fields, kind)) {
            Some(text) => (Track::Taps, "type".to_owned(), text),
            None => (track, kind.to_owned(), word(fields, kind)),
        },
        "person" => {
            let command = fields.get(kind).and_then(Value::as_table);
            let label = command.map(|command| {
                [word(command, "kind"), word(command, "text")]
                    .join(" ")
                    .trim()
                    .to_owned()
            });

            (track, kind.to_owned(), label.unwrap_or_default())
        }
        "back" => (track, kind.to_owned(), String::new()),
        _ => (track, kind.to_owned(), word(fields, kind)),
    }
}

pub(super) fn patience(fields: &Table) -> f64 {
    super::number(fields.get("seconds")).unwrap_or(DEFAULT_SECONDS)
}

fn pressed(name: &str, hold: bool, after: usize) -> Again {
    name.strip_prefix(TEXT).map_or_else(
        || Again::Press {
            identifier: name.strip_prefix(ID).unwrap_or(name).to_owned(),
            after,
            hold,
        },
        |label| Again::PressNamed {
            label: label.to_owned(),
            hold,
        },
    )
}

pub(super) fn act_of(fields: &Table) -> Result<Act, String> {
    let Some((kind, _)) = kind_of(fields) else {
        return Err("a step that does nothing known".to_owned());
    };

    let name = word(fields, kind);
    let after = fields
        .get("after")
        .and_then(Value::as_integer)
        .and_then(|after| usize::try_from(after).ok())
        .unwrap_or_default();

    Ok(match kind {
        "press" => Act::Do(pressed(&name, false, after)),
        "hold" => Act::Do(pressed(&name, true, after)),
        "touch" => Act::Do(Again::PressNamed {
            label: name,
            hold: false,
        }),
        "type" => Act::Do(Again::Type {
            label: field(fields, "into").unwrap_or_else(|| COMPOSER.to_owned()),
            text: name,
        }),
        "submit" => Act::Do(Again::Submit { label: name }),
        "slide" => Act::Do(Again::Slide {
            identifier: name,
            value: super::number(fields.get("to")).unwrap_or_default(),
        }),
        "back" => Act::Do(Again::Back),
        "open" => match name.strip_prefix(SETTINGS) {
            Some(page) => Act::Link(format!("{LINK}settings/{page}")),
            None if name.starts_with(LINK) => Act::Link(name),
            None => {
                let (route, _) = FIRST_SCREENS
                    .iter()
                    .find(|(_, target)| *target == name)
                    .ok_or_else(|| format!("the studio can't open {name}"))?;

                Act::Do(Again::Open {
                    route: (*route).to_owned(),
                })
            }
        },
        "person" => Act::Do(Again::Person {
            command: serde_json::to_value(&fields[kind]).map_err(|error| error.to_string())?,
        }),
        "receive" => {
            let data = field(fields, "data").unwrap_or_else(|| "{}".to_owned());
            let data: serde_json::Value =
                serde_json::from_str(&data).map_err(|error| format!("data of {name}: {error}"))?;

            Act::Do(Again::Gateway {
                event: json!({ "op": 0, "t": name, "d": data }),
            })
        }
        "answer" => Act::Answer(name),
        "wait" | "gone" => Act::Look {
            locator: name,
            present: kind == "wait",
        },
        "eval" => match typed(&name) {
            Some(text) => Act::Do(Again::Type {
                label: COMPOSER.to_owned(),
                text,
            }),
            None => Act::Eval {
                plugin: field(fields, "plugin"),
                code: name,
                expect: field(fields, "expect"),
            },
        },
        _ => Act::Nothing,
    })
}

fn reply(fields: &Table) -> Option<WebReply> {
    Some(WebReply {
        url: field(fields, "answer")?,
        status: fields
            .get("status")
            .and_then(Value::as_integer)
            .and_then(|status| u16::try_from(status).ok())
            .unwrap_or(200),
        body: field(fields, "body").unwrap_or_default(),
    })
}

/// The web answers a scenario plans, in the order they come.
pub fn replies(text: &str) -> Result<Vec<WebReply>, String> {
    let steps = super::tables(&super::split(text))?;
    let blocks = super::blocks(&steps);

    Ok(super::order(&blocks)
        .into_iter()
        .filter_map(|index| reply(&steps[index]))
        .collect())
}
