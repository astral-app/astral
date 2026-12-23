use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use super::{COMMAND_PROMPT, ROW_ACTION, ROW_INFO, array, capable, flag, host_reply, row, string};
use crate::lua::host::http::{
    CommandContext, CommandReply, post_message, run_command, started_command,
};
use crate::settings::model::Row;
use crate::support::translations::{tr, tr_with};

pub const RUN: &str = "run:";
const ICON: &str = "res://ic_mana_slash_box";
const ANSWER_LIMIT: usize = 2000;
const STRING: i64 = 3;
const INTEGER: i64 = 4;
const BOOLEAN: i64 = 5;
const NUMBER: i64 = 10;
const YES: [&str; 4] = ["true", "yes", "on", "1"];

static UNSENT: Mutex<Option<(String, Value)>> = Mutex::new(None);

fn kind(option: &Value) -> i64 {
    option["type"].as_i64().unwrap_or_default()
}

fn asked(command: &Value) -> Vec<Value> {
    array(command, "options")
        .into_iter()
        .filter(|option| flag(option, "required"))
        .collect()
}

fn runs_here(command: &Value) -> bool {
    asked(command)
        .iter()
        .all(|option| [STRING, INTEGER, BOOLEAN, NUMBER].contains(&kind(option)))
}

pub fn answer(kind: i64, written: &str) -> Option<Value> {
    let written = written.trim();

    match kind {
        INTEGER => written.parse::<i64>().ok().map(|number| json!(number)),
        NUMBER => written
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(|number| json!(number)),
        BOOLEAN => Some(json!(YES.contains(&written.to_lowercase().as_str()))),
        _ => (!written.is_empty()).then(|| json!(written)),
    }
}

#[optimize(size)]
pub(super) fn row_of(command: &Value) -> Row {
    let name = string(command, "name");
    let title = format!("/{name}");
    let here = runs_here(command);
    let kind = if here { ROW_ACTION } else { ROW_INFO };
    let subtitle = if here {
        string(command, "description")
    } else {
        tr("ASTRAL_COMMAND_NEEDS_CHAT").to_owned()
    };

    row(&format!("{RUN}{name}"), &title, ICON, kind).subtitle(subtitle)
}

#[optimize(size)]
pub(super) fn run(name: &str) {
    let name = name.to_owned();
    crate::support::executor::spawn(move || start(&name, crate::wire::ids::current_channel()));
}

#[optimize(size)]
pub fn start(name: &str, channel: u64) {
    let title = format!("/{name}");

    if channel == 0 {
        crate::app::host::toast(&title, tr("ASTRAL_COMMAND_NEEDS_CHANNEL"));
        return;
    }

    let Some(command) = started_command(name) else {
        crate::app::host::toast(&title, tr("ASTRAL_COMMAND_FAILED"));
        return;
    };

    let needed = asked(&command);

    if !runs_here(&command) || (!needed.is_empty() && !capable("editText")) {
        crate::app::host::toast(&title, tr("ASTRAL_COMMAND_NEEDS_CHAT"));
        return;
    }

    ask(name.to_owned(), channel.to_string(), needed, Vec::new());
}

#[optimize(size)]
fn ask(name: String, channel: String, mut needed: Vec<Value>, answers: Vec<Value>) {
    if needed.is_empty() {
        execute(&name, &channel, &Value::Array(answers));
        return;
    }

    let option = needed.remove(0);
    let title = format!("/{name} {}", string(&option, "name"));

    host_reply(
        "editText",
        &json!([title, "", ANSWER_LIMIT]),
        Arc::new(move |written: Option<String>| {
            let Some(written) = written else { return };
            let Some(value) = answer(kind(&option), &written) else {
                crate::app::host::toast(&title, tr("ASTRAL_COMMAND_FAILED"));
                return;
            };

            let mut answers = answers.clone();
            answers.push(json!({ "name": option["name"], "value": value }));
            let (name, channel, needed) = (name.clone(), channel.clone(), needed.clone());
            crate::support::executor::spawn(move || ask(name, channel, needed, answers));
        }),
    );
}

#[optimize(size)]
fn execute(name: &str, channel: &str, options: &Value) {
    let title = format!("/{name}");
    let context = CommandContext {
        channel_id: channel.to_owned(),
        guild_id: crate::discord::cache::channel_guild(channel),
    };

    let reply = {
        let _held = crate::lua::host::lock();
        run_command(name, options, &context)
    };

    match reply {
        None => crate::app::host::toast(&title, tr("ASTRAL_COMMAND_FAILED")),
        Some(CommandReply::Silent) => {}
        Some(CommandReply::Local(reply)) => {
            crate::app::host::toast(&title, &string(&reply, "content"));
        }
        Some(CommandReply::Send { attachments, .. }) if !attachments.is_empty() => {
            crate::app::host::toast(&title, tr("ASTRAL_COMMAND_NEEDS_CHAT"));
        }
        Some(CommandReply::Send { message, .. }) => offer(channel, message),
    }
}

#[optimize(size)]
fn offer(channel: &str, message: Value) {
    let title = match crate::discord::cache::channel_name(channel) {
        Some(name) if !name.is_empty() => {
            tr_with("ASTRAL_COMMAND_SEND_TO", &[("channel", format!("#{name}"))])
        }
        _ => tr("ASTRAL_COMMAND_SEND_HERE").to_owned(),
    };
    let spec = json!({
        "title": title,
        "message": string(&message, "content"),
        "image": "",
        "confirm": tr("ASTRAL_COMMAND_SEND"),
        "cancel": tr("ASTRAL_LINK_CANCEL"),
        "destructive": false,
    });

    *UNSENT.lock().unwrap_or_else(PoisonError::into_inner) = Some((channel.to_owned(), message));
    crate::app::confirm(COMMAND_PROMPT, &spec.to_string());
}

#[optimize(size)]
pub fn answered(accepted: bool) {
    let unsent = UNSENT.lock().unwrap_or_else(PoisonError::into_inner).take();

    if let Some((channel, message)) = unsent.filter(|_| accepted)
        && !post_message(&channel, &message)
    {
        crate::app::host::toast(tr("ASTRAL_COMMAND_FAILED"), "");
    }
}
