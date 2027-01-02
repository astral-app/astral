use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use super::{ROW_LINK, flag, row, setting, string};
use crate::settings::model::Row;
use crate::support::translations::tr;

pub const ROUTE: &str = "lua-console";
const SHEET: u64 = crate::app::star_prompt::SHEET - 4;
const RUN: &str = "run";
const TARGET_PREFIX: &str = "target.";
const CLEAR: &str = "clear";
const MAX_ENTRIES: usize = 20;
const MAX_TARGETS: usize = 8;
const MAX_OUTPUT: usize = 2000;

#[derive(Default)]
struct Console {
    target: String,
    entries: Vec<(String, String)>,
}

static CONSOLE: Mutex<Console> = Mutex::new(Console {
    target: String::new(),
    entries: Vec::new(),
});

fn console() -> std::sync::MutexGuard<'static, Console> {
    CONSOLE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn link_row() -> Vec<Row> {
    if !setting("developer-mode") {
        return Vec::new();
    }

    vec![
        row(
            ROUTE,
            tr("ASTRAL_LUA_CONSOLE"),
            "res://ic_mana_slash_box",
            ROW_LINK,
        )
        .subtitle(tr("ASTRAL_LUA_CONSOLE_SUBTITLE")),
    ]
}

fn running_plugins() -> Vec<(String, String)> {
    crate::lua::host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| flag(plugin, "running"))
        .map(|plugin| (string(plugin, "id"), string(plugin, "name")))
        .take(MAX_TARGETS)
        .collect()
}

fn chosen_target(running: &[(String, String)]) -> Option<String> {
    let mut console = console();

    if !running.iter().any(|(id, _)| *id == console.target) {
        console.target = running
            .first()
            .map(|(id, _)| id.clone())
            .unwrap_or_default();
    }

    (!console.target.is_empty()).then(|| console.target.clone())
}

fn clipped(text: &str) -> String {
    match text.char_indices().nth(MAX_OUTPUT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

pub fn transcript_text(entries: &[(String, String)]) -> String {
    entries
        .iter()
        .map(|(code, result)| format!("> {code}\n{result}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn spec() -> Value {
    let running = running_plugins();
    let target = chosen_target(&running);
    let buttons: Vec<Value> = running
        .iter()
        .enumerate()
        .map(|(index, (id, name))| {
            let label = if Some(id) == target.as_ref() {
                format!("● {name}")
            } else {
                name.clone()
            };
            json!({ "label": label, "action": format!("{TARGET_PREFIX}{index}") })
        })
        .collect();
    let transcript = transcript_text(&console().entries);
    let mut items = vec![json!({ "type": "buttons", "buttons": buttons })];

    if !transcript.is_empty() {
        items.push(json!({ "type": "code", "text": transcript, "fill": true }));
    }

    items.push(json!({
        "type": "input",
        "key": "code",
        "action": RUN,
        "placeholder": tr("ASTRAL_LUA_CONSOLE_PLACEHOLDER"),
        "send_label": tr("ASTRAL_LUA_CONSOLE_RUN"),
    }));

    json!({
        "title": tr("ASTRAL_LUA_CONSOLE"),
        "subtitle": if target.is_some() { tr("ASTRAL_LUA_CONSOLE_SUBTITLE") } else { tr("ASTRAL_LUA_CONSOLE_NO_PLUGINS") },
        "expanded": true,
        "items": items,
        "footer": [{ "type": "buttons", "buttons": [{ "label": tr("ASTRAL_LUA_CONSOLE_CLEAR"), "action": CLEAR }] }],
    })
}

pub fn run(code: &str) -> Option<String> {
    let code = code.trim();

    if code.is_empty() || !setting("developer-mode") {
        return None;
    }

    let target = chosen_target(&running_plugins())?;
    let result = clipped(&crate::lua::host::eval(&target, code));
    let mut console = console();
    console.entries.push((code.to_owned(), result.clone()));

    if console.entries.len() > MAX_ENTRIES {
        console.entries.remove(0);
    }

    Some(result)
}

fn act(action: &str, value: &str) {
    if action == RUN {
        run(value);
    } else if action == CLEAR {
        console().entries.clear();
    } else if let Some(index) = action
        .strip_prefix(TARGET_PREFIX)
        .and_then(|index| index.parse::<usize>().ok())
        && let Some((id, _)) = running_plugins().get(index)
    {
        console().target = id.clone();
    }

    crate::app::phoenix_sheets::update(SHEET, &spec());
}

pub fn open() {
    if !setting("developer-mode") {
        return;
    }

    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(|action: &str, value: &str, ended: bool| {
            if !ended {
                act(action, value);
            }
        });
    crate::app::phoenix_sheets::open(SHEET, &spec(), events);
}
