//! How the addon studio's projects are stored, moved and merged, for the page, for the worker that
//! writes its files, and for the account's service, and what the page's simulated phone is set to.

pub mod adopt;
pub mod conditions;
pub mod merge;
pub mod shelf;
pub mod stored;

#[cfg(target_arch = "wasm32")]
mod exports;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::adopt::{Adopting, adopt};
use crate::conditions::{Choice, Conditions, Question, answered, choose, start};
use crate::merge::State;
use crate::shelf::{Moved, Project, move_addon, move_project};
use crate::stored::{Change, Held, Versions, changed, keep_version, read, write};

/// What the page and its worker ask, answered by [`answer`].
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
enum Asked {
    Read {
        text: String,
    },
    Write {
        held: Held,
    },
    Cloud {
        projects: Vec<Project>,
        deleted: std::collections::BTreeMap<String, f64>,
    },
    Adopt(Adopting),
    MoveProject(Moved),
    MoveAddon {
        project: String,
        #[serde(flatten)]
        moved: Moved,
    },
    KeepVersion {
        versions: Versions,
        addon: String,
        version: Value,
    },
    Change {
        saved: Option<String>,
        change: Change,
        now_ms: f64,
    },
    PhoneChoose {
        conditions: Conditions,
        choice: Choice,
    },
    PhoneStart {
        conditions: Conditions,
    },
    PhoneAnswer {
        question: Question,
        answer: Option<Map<String, Value>>,
    },
}

fn value(reply: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(reply).map_err(|error| error.to_string())
}

fn reply(asked: Asked) -> Result<Value, String> {
    match asked {
        Asked::Read { text } => value(read(&text)),
        Asked::Write { held } => write(held).and_then(value),
        Asked::Cloud { projects, deleted } => value(State {
            collections: projects.into_iter().map(Into::into).collect(),
            deleted,
        }),
        Asked::Adopt(adopting) => value(adopt(adopting)),
        Asked::MoveProject(moved) => value(move_project(moved)),
        Asked::MoveAddon { project, moved } => value(move_addon(moved, &project)),
        Asked::KeepVersion {
            versions,
            addon,
            version,
        } => value(keep_version(versions, addon, version)),
        Asked::Change {
            saved,
            change,
            now_ms,
        } => changed(saved.as_deref(), change, now_ms).and_then(value),
        Asked::PhoneChoose { conditions, choice } => value(choose(conditions, choice)),
        Asked::PhoneStart { conditions } => value(start(&conditions)),
        Asked::PhoneAnswer { question, answer } => value(answered(&question, answer)),
    }
}

/// Answers a question written as JSON with `{"value": …}` or `{"error": …}`.
pub fn answer(question: &str) -> String {
    let replied = serde_json::from_str(question)
        .map_err(|error| error.to_string())
        .and_then(reply);

    match replied {
        Ok(value) => json!({ "value": value }),
        Err(error) => json!({ "error": error }),
    }
    .to_string()
}
