use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Map, Value};

use crate::enums::DispatchProblem;
use crate::handle::Lua;

const LONGEST_ID: usize = 20;
const MOST_REPORTED: usize = 256;

static KNOWS: OnceLock<fn(&str) -> Option<bool>> = OnceLock::new();
static REPORTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Tells whether this Discord build has an event name, or `None` while that cannot be read.
pub fn set_known(knows: fn(&str) -> Option<bool>) {
    let _ = KNOWS.set(knows);
}

#[derive(Clone, Copy)]
enum Field {
    Id(&'static str),
    Ids(&'static str),
    Object(&'static str),
}

use Field::{Id, Ids, Object};

/// The fields Discord cannot do without, for the events whose shape is the same in every build.
fn needed(kind: &str) -> &'static [Field] {
    match kind {
        "MESSAGE_CREATE" => &[Id("id"), Id("channel_id"), Object("author")],
        "MESSAGE_UPDATE" | "MESSAGE_DELETE" => &[Id("id"), Id("channel_id")],
        "MESSAGE_DELETE_BULK" => &[Ids("ids"), Id("channel_id")],
        "MESSAGE_ACK" | "MESSAGE_REACTION_REMOVE_ALL" => &[Id("channel_id"), Id("message_id")],
        "MESSAGE_REACTION_ADD" | "MESSAGE_REACTION_REMOVE" => &[
            Id("user_id"),
            Id("channel_id"),
            Id("message_id"),
            Object("emoji"),
        ],
        "TYPING_START" => &[Id("channel_id"), Id("user_id")],
        "PRESENCE_UPDATE" => &[Object("user")],
        "INITIAL_GUILD" | "USER_UPDATE" | "GUILD_CREATE" | "GUILD_UPDATE" | "GUILD_DELETE"
        | "CHANNEL_CREATE" | "CHANNEL_UPDATE" | "CHANNEL_DELETE" => &[Id("id")],
        _ => &[],
    }
}

fn is_id(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        (1..=LONGEST_ID).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    })
}

impl Field {
    fn name(self) -> &'static str {
        match self {
            Id(name) | Ids(name) | Object(name) => name,
        }
    }

    fn accepts(self, value: &Value) -> bool {
        match self {
            Id(_) => is_id(value),
            Ids(_) => value.as_array().is_some_and(|ids| ids.iter().all(is_id)),
            Object(_) => value.is_object(),
        }
    }

    fn problem(self, data: &Map<String, Value>) -> Option<Problem> {
        let reason = match data.get(self.name()) {
            None | Some(Value::Null) => DispatchProblem::MissingField,
            Some(value) if self.accepts(value) => return None,
            Some(_) => DispatchProblem::InvalidField,
        };

        Some(Problem {
            reason,
            field: Some(self.name()),
            index: None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problem {
    pub reason: DispatchProblem,
    pub field: Option<&'static str>,
    pub index: Option<usize>,
}

impl Problem {
    pub fn undelivered() -> Self {
        Self {
            reason: DispatchProblem::Undelivered,
            field: None,
            index: None,
        }
    }

    pub fn answer_loop() -> Self {
        Self {
            reason: DispatchProblem::AnswerLoop,
            field: None,
            index: None,
        }
    }

    pub fn at(self, index: usize) -> Self {
        Self {
            index: Some(index),
            ..self
        }
    }

    pub fn push(self, lua: &mut Lua) {
        lua.create_table(0, 3);
        lua.push_str(self.reason.value());
        lua.set_field(-2, "reason");

        if let Some(field) = self.field {
            lua.push_str(field);
            lua.set_field(-2, "field");
        }

        if let Some(index) = self.index {
            lua.push_integer(index as i64);
            lua.set_field(-2, "index");
        }
    }

    fn describe(self, kind: &str) -> String {
        let field = self.field.unwrap_or_default();

        match self.reason {
            DispatchProblem::UnknownEvent => {
                format!("this Discord build has no gateway event '{kind}'")
            }
            DispatchProblem::MissingField => format!("{kind} needs '{field}'"),
            DispatchProblem::InvalidField => {
                format!(
                    "'{field}' of {kind} has the wrong kind of value; IDs are strings of digits"
                )
            }
            DispatchProblem::AnswerLoop => {
                format!("{kind} would go on answering another addon's event without an end")
            }
            DispatchProblem::Undelivered => format!("{kind} did not reach Discord"),
        }
    }
}

pub fn check(kind: &str, data: &Value) -> Option<Problem> {
    if KNOWS.get().and_then(|knows| knows(kind)) == Some(false) {
        return Some(Problem {
            reason: DispatchProblem::UnknownEvent,
            field: None,
            index: None,
        });
    }

    let empty = Map::new();
    let data = data.as_object().unwrap_or(&empty);

    needed(kind).iter().find_map(|field| field.problem(data))
}

/// The user an event is about has an ID too, which Discord never leaves out.
const PEOPLE: [&str; 2] = ["author", "user"];

/// What an event lacks of what astral promises to a subscription made with `checked`.
pub fn broken_promise(kind: &str, data: &Value) -> Option<Problem> {
    let Some(fields) = data.as_object() else {
        let lacks_fields = needed(kind).first().map(|field| field.name());

        return (!data.is_array() || lacks_fields.is_some()).then_some(Problem {
            reason: DispatchProblem::InvalidField,
            field: Some(lacks_fields.unwrap_or("d")),
            index: None,
        });
    };

    let nameless = || {
        PEOPLE
            .into_iter()
            .filter(|name| needed(kind).iter().any(|field| field.name() == *name))
            .find(|name| !fields.get(*name).is_some_and(|user| is_id(&user["id"])))
            .map(|name| Problem {
                reason: DispatchProblem::InvalidField,
                field: Some(name),
                index: None,
            })
    };

    needed(kind)
        .iter()
        .find_map(|field| field.problem(fields))
        .or_else(nameless)
}

pub fn report(plugin: &str, kind: &str, problem: Problem) {
    let line = format!("{plugin}: {}", problem.describe(kind));
    let mut reported = REPORTED.lock().unwrap_or_else(PoisonError::into_inner);

    if reported.len() < MOST_REPORTED && reported.insert(line.clone()) {
        drop(reported);
        super::developer_log(&line);
    }
}
