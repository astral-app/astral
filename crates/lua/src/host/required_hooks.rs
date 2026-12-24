use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use super::Plugin;
use super::http::{HttpResponse, finish_hold};
use crate::support::translations::{tr, tr_with};

const FIRST_SHEET: u64 = 1 << 61;
const LAST_SHEET: u64 = FIRST_SHEET + u32::MAX as u64;
const MAX_REASON: usize = 200;
const UNSENT_STATUS: i64 = 400;
const DISCORD_HOST: &str = "discord.com";
const SEND: &str = "required.send";
const TURN_OFF: &str = "required.turn_off";
const KEEP: &str = "required.keep";

/// What a plugin asked to never let past it unseen.
pub enum RequiredHook {
    Request { method: String, pattern: String },
    MessageText,
}

struct Question {
    sheet: u64,
    identifier: String,
    exchanges: Vec<u64>,
}

#[derive(Default)]
struct Questions {
    asked: u64,
    open: Vec<Question>,
}

static QUESTIONS: Mutex<Questions> = Mutex::new(Questions {
    asked: 0,
    open: Vec::new(),
});

fn questions() -> MutexGuard<'static, Questions> {
    QUESTIONS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl RequiredHook {
    fn covers(&self, method: &str, path: &str) -> bool {
        match self {
            RequiredHook::Request {
                method: wanted,
                pattern,
            } => {
                (wanted.is_empty() || wanted == method)
                    && astral_pluto_vm::pattern::is_match(path.as_bytes(), pattern.as_bytes())
            }
            RequiredHook::MessageText => {
                crate::network::policy::outgoing_message_target(DISCORD_HOST, path, method)
                    .is_some()
            }
        }
    }
}

fn guards(plugin: &Plugin, method: &str, path: &str) -> bool {
    plugin.enabled
        && plugin
            .required_hooks
            .iter()
            .any(|hook| hook.covers(method, path))
        && super::scopes::allows_request(plugin.identifier(), path)
}

pub(super) fn wants(method: &str, path: &str) -> bool {
    super::plugins()
        .into_iter()
        .any(|plugin| guards(unsafe { &*plugin }, method, path))
}

/// The first plugin that has to see this request and could not, because it failed or because the
/// request is too large to show it.
pub(super) fn broken<'a>(
    method: &str,
    path: &str,
    is_oversized: bool,
    waived: &BTreeSet<String>,
) -> Option<&'a Plugin> {
    super::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .find(|plugin| {
            (plugin.failed || is_oversized)
                && !waived.contains(plugin.identifier())
                && guards(plugin, method, path)
        })
}

pub(super) fn unsent() -> HttpResponse {
    refusal(tr("ASTRAL_REQUIRED_HOOK_UNSENT"))
}

fn refusal(message: &str) -> HttpResponse {
    HttpResponse {
        status: UNSENT_STATUS,
        headers: vec![("content-type".into(), "application/json".into())],
        body: json!({ "message": message, "code": 0 })
            .to_string()
            .into_bytes(),
    }
}

fn spec(plugin: &Plugin) -> Value {
    let name = [("plugin", plugin.package.name.clone())];

    let (title, reason) = if plugin.failed {
        let reason = plugin.last_error.chars().take(MAX_REASON).collect();
        ("ASTRAL_REQUIRED_HOOK_TITLE", reason)
    } else {
        let reason = tr("ASTRAL_REQUIRED_HOOK_TOO_LARGE").to_owned();
        ("ASTRAL_REQUIRED_HOOK_UNCHECKED", reason)
    };

    json!({
        "compact": true,
        "title": tr_with(title, &name),
        "items": [
            { "type": "text", "text": tr("ASTRAL_REQUIRED_HOOK_DETAIL"), "align": "center" },
            { "type": "text", "text": reason, "color": "muted", "align": "center" },
        ],
        "footer": [{
            "type": "buttons",
            "direction": "column",
            "buttons": [
                { "label": tr("ASTRAL_REQUIRED_HOOK_KEEP"), "action": KEEP, "style": "primary" },
                { "label": tr("ASTRAL_REQUIRED_HOOK_SEND"), "action": SEND },
                { "label": tr_with("ASTRAL_REQUIRED_HOOK_TURN_OFF", &name), "action": TURN_OFF },
            ],
        }],
    })
}

/// Asks once per plugin what to do with the held request; later requests join the open question.
pub(super) fn ask(plugin: &Plugin, exchange: u64) {
    let sheet = {
        let mut questions = questions();

        if let Some(question) = questions
            .open
            .iter_mut()
            .find(|question| question.identifier == plugin.identifier())
        {
            question.exchanges.push(exchange);
            return;
        }

        let sheet = FIRST_SHEET + questions.asked % u64::from(u32::MAX);
        questions.asked += 1;
        questions.open.push(Question {
            sheet,
            identifier: plugin.identifier().to_owned(),
            exchanges: vec![exchange],
        });
        sheet
    };

    let spec = spec(plugin);

    if !super::platform_flag(super::platform_call::Call::OpenSheet { sheet, spec: &spec })
        && let Some(question) = take(sheet)
    {
        settle(&question, false);
    }
}

fn take(sheet: u64) -> Option<Question> {
    let mut questions = questions();
    let position = questions
        .open
        .iter()
        .position(|question| question.sheet == sheet)?;

    Some(questions.open.swap_remove(position))
}

fn settle(question: &Question, send: bool) {
    for exchange in &question.exchanges {
        finish_hold(*exchange, (!send).then(unsent), None);
    }
}

pub(super) fn sheet_event(sheet: u64, action: &str, closed: bool) -> bool {
    if !(FIRST_SHEET..=LAST_SHEET).contains(&sheet) {
        return false;
    }

    if !closed && !matches!(action, SEND | TURN_OFF | KEEP) {
        return true;
    }

    let Some(question) = take(sheet) else {
        return true;
    };

    if !closed {
        super::platform(super::platform_call::Call::CloseSheet { sheet });
    }

    if closed || action != TURN_OFF {
        settle(&question, !closed && action == SEND);
        return true;
    }

    crate::support::executor::spawn(move || {
        super::set_enabled(&question.identifier, false);
        settle(&question, true);
    });

    true
}

pub(super) fn reset() {
    let open = core::mem::take(&mut questions().open);

    for question in open {
        settle(&question, false);
    }
}
