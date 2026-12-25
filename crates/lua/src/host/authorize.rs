use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::Plugin;
use super::graphemes::truncated;
use crate::support::address::Address;
use crate::support::bytes::percent_decoded;
use crate::support::translations::{tr, tr_with};

pub(super) const ROUTE: &str = "/oauth2/authorize";

const FIRST_SHEET: u64 = 1 << 62;
const LAST_SHEET: u64 = FIRST_SHEET + u32::MAX as u64;
const LOOKUP_TIME: Duration = Duration::from_secs(5);
const LONGEST_NAME: usize = 80;
const LONGEST_ID: usize = 24;
const MOST_SCOPES: usize = 32;
const ALLOW: &str = "authorize.allow";
const DENY: &str = "authorize.deny";

/// Fields that change neither who gets access nor what the access covers.
const NOT_ACCESS: [&str; 9] = [
    "authorize",
    "client_id",
    "code_challenge",
    "code_challenge_method",
    "nonce",
    "prompt",
    "response_type",
    "scope",
    "state",
];

const SCOPES: [(&str, &str); 7] = [
    ("identify", "ASTRAL_AUTHORIZE_IDENTIFY"),
    ("email", "ASTRAL_AUTHORIZE_EMAIL"),
    ("guilds", "ASTRAL_AUTHORIZE_GUILDS"),
    ("guilds.join", "ASTRAL_AUTHORIZE_GUILDS_JOIN"),
    ("connections", "ASTRAL_AUTHORIZE_CONNECTIONS"),
    ("bot", "ASTRAL_AUTHORIZE_BOT"),
    ("applications.commands", "ASTRAL_AUTHORIZE_COMMANDS"),
];

/// The app a request signs in to and everything it would get.
pub(super) struct Access {
    app: String,
    scopes: Vec<String>,
    redirect: Option<String>,
    rest: BTreeMap<String, String>,
}

struct Question {
    request: u64,
    lookup: u64,
    sheet: Option<u64>,
    identifier: String,
    access: Access,
    options: Value,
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

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

fn query_fields(path: &str) -> impl Iterator<Item = (String, String)> {
    path.split_once('?')
        .map_or("", |(_, query)| query)
        .split('&')
        .filter(|field| !field.is_empty())
        .map(|field| {
            let (name, value) = field.split_once('=').unwrap_or((field, ""));
            (percent_decoded(name), percent_decoded(value))
        })
}

fn body_fields(options: &Value) -> Option<Vec<(String, String)>> {
    let body = match options.get("body") {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::String(body)) if body.is_empty() => return Some(Vec::new()),
        Some(Value::String(body)) => serde_json::from_str(body).ok()?,
        Some(body) => body.clone(),
    };

    let fields = body.as_object()?.iter();

    Some(
        fields
            .map(|(name, value)| (name.clone(), text_of(value)))
            .collect(),
    )
}

impl Access {
    /// Reads the request, or nothing when its address and body leave open what it asks for.
    pub(super) fn read(options: &Value) -> Option<Access> {
        let mut fields = BTreeMap::new();
        let given = query_fields(options["path"].as_str()?).chain(body_fields(options)?);

        for (name, value) in given {
            if fields
                .insert(name, value.clone())
                .is_some_and(|before| before != value)
            {
                return None;
            }
        }

        let app = fields.get("client_id").cloned().filter(|app| {
            !app.is_empty()
                && app.len() <= LONGEST_ID
                && app.bytes().all(|byte| byte.is_ascii_digit())
        })?;

        let mut scopes: Vec<String> = fields
            .get("scope")?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        scopes.sort();
        scopes.dedup();

        if scopes.is_empty() || scopes.len() > MOST_SCOPES {
            return None;
        }

        let redirect = fields.remove("redirect_uri");
        fields.retain(|name, _| !NOT_ACCESS.contains(&name.as_str()));

        Some(Access {
            app,
            scopes,
            redirect,
            rest: fields,
        })
    }

    fn key(&self) -> String {
        json!([self.app, self.scopes, self.rest]).to_string()
    }

    fn receiver(&self) -> Option<String> {
        let redirect = self.redirect.as_deref()?;

        let receiver =
            Address::read(redirect).map_or_else(|| shown(redirect), |address| address.host.clone());

        (!receiver.is_empty()).then_some(receiver)
    }
}

fn shown(text: &str) -> String {
    let visible: String = text
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();

    truncated(visible.trim(), LONGEST_NAME, "...")
}

fn scope_text(scope: &str) -> String {
    SCOPES
        .iter()
        .find(|(known, _)| *known == scope)
        .map_or_else(
            || tr_with("ASTRAL_AUTHORIZE_OTHER", &[("scope", shown(scope))]),
            |(_, key)| tr(key).to_owned(),
        )
}

fn remembered_key(identifier: &str) -> String {
    format!("{identifier}.authorized-apps")
}

fn remembered(identifier: &str) -> Vec<String> {
    super::stored(&remembered_key(identifier))
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect()
}

fn remember(identifier: &str, access: &Access) {
    let mut keys = remembered(identifier);
    let key = access.key();

    if !keys.contains(&key) {
        keys.push(key);
        super::store_now([(remembered_key(identifier), json!(keys))]);
    }
}

pub(super) fn forget_approvals(identifier: &str) {
    if !remembered(identifier).is_empty() {
        super::store_now([(remembered_key(identifier), json!([]))]);
    }
}

/// Whether the user has to approve this request before it may go out.
pub(super) fn must_ask(plugin: &Plugin, access: &Access) -> bool {
    !plugin.internal && !remembered(plugin.identifier()).contains(&access.key())
}

pub(super) fn already_asks(plugin: &Plugin) -> bool {
    questions()
        .open
        .iter()
        .any(|question| question.identifier == plugin.identifier())
}

fn lookup_path(options: &Value) -> String {
    let path = options["path"].as_str().unwrap_or_default();
    let query = path.split_once('?').map_or("", |(_, query)| query);

    format!("{ROUTE}?{query}")
}

/// Asks Discord for the app's name first, because the plugin's word for it proves nothing.
pub(super) fn ask(identifier: String, request: u64, access: Access, options: Value) {
    let lookup = super::next_request();
    let about = json!({ "method": "GET", "path": lookup_path(&options) });

    questions().open.push(Question {
        request,
        lookup,
        sheet: None,
        identifier,
        access,
        options,
    });

    if super::ui::send_discord(lookup, &about) {
        crate::support::executor::after(LOOKUP_TIME, move || open(lookup, None));
    } else {
        crate::support::executor::spawn(move || open(lookup, None));
    }
}

/// Takes the answer to the name lookup, which belongs to no plugin.
pub(super) fn complete_lookup(lookup: u64, result: &Value) -> bool {
    let ours = questions()
        .open
        .iter()
        .any(|question| question.lookup == lookup);

    if !ours {
        return false;
    }

    let name = result["body"]
        .as_str()
        .and_then(|body| serde_json::from_str::<Value>(body).ok())
        .and_then(|answer| answer["application"]["name"].as_str().map(shown))
        .filter(|name| !name.is_empty());

    crate::support::executor::spawn(move || open(lookup, name));
    true
}

fn spec(plugin: &Plugin, access: &Access, name: Option<String>) -> Value {
    let app = name.unwrap_or_else(|| {
        tr_with(
            "ASTRAL_AUTHORIZE_UNKNOWN_APP",
            &[("id", access.app.clone())],
        )
    });
    let names = [("plugin", plugin.package.name.clone()), ("app", app)];

    let mut items = vec![json!({
        "type": "text",
        "text": tr_with("ASTRAL_AUTHORIZE_ACCESS", &names),
        "align": "center",
    })];

    items.extend(access.scopes.iter().map(
        |scope| json!({ "type": "text", "text": scope_text(scope), "bold": true, "align": "center" }),
    ));

    if let Some(receiver) = access.receiver() {
        items.push(json!({
            "type": "text",
            "text": tr_with("ASTRAL_AUTHORIZE_RECEIVER", &[("host", receiver)]),
            "align": "center",
        }));
    }

    items.push(json!({
        "type": "text",
        "text": tr("ASTRAL_AUTHORIZE_NOTE"),
        "color": "muted",
        "align": "center",
    }));

    json!({
        "compact": true,
        "title": tr_with("ASTRAL_AUTHORIZE_TITLE", &names),
        "items": items,
        "footer": [{
            "type": "buttons",
            "direction": "column",
            "buttons": [
                { "label": tr("ASTRAL_AUTHORIZE_ALLOW"), "action": ALLOW, "style": "primary" },
                { "label": tr("ASTRAL_PERMISSION_DENY"), "action": DENY },
            ],
        }],
    })
}

fn open(lookup: u64, name: Option<String>) {
    let _held = super::lock();

    let opened = {
        let mut questions = questions();
        let sheet = FIRST_SHEET + questions.asked % u64::from(u32::MAX);

        let question = questions
            .open
            .iter_mut()
            .find(|question| question.lookup == lookup && question.sheet.is_none());

        let Some(question) = question else { return };

        let Some(plugin) = super::find(&question.identifier) else {
            return;
        };

        question.sheet = Some(sheet);
        let spec = spec(unsafe { &*plugin }, &question.access, name);
        questions.asked += 1;
        (sheet, spec)
    };

    let (sheet, spec) = opened;

    if !super::platform_flag(super::platform_call::Call::OpenSheet { sheet, spec: &spec })
        && let Some(question) = take(|question| question.sheet == Some(sheet))
    {
        refuse(&question, "could not ask for approval");
    }
}

fn take(wanted: impl Fn(&Question) -> bool) -> Option<Question> {
    let mut questions = questions();
    let position = questions.open.iter().position(wanted)?;

    Some(questions.open.swap_remove(position))
}

fn refuse(question: &Question, error: &str) {
    super::complete_network_request(
        question.request,
        &json!({ "ok": false, "status": 0, "error": error }),
    );
}

fn allow(question: &Question) {
    let _held = super::lock();
    remember(&question.identifier, &question.access);

    if !super::ui::send_discord(question.request, &question.options) {
        refuse(question, "could not start the request");
    }
}

pub(super) fn sheet_event(sheet: u64, action: &str, closed: bool) -> bool {
    if !(FIRST_SHEET..=LAST_SHEET).contains(&sheet) {
        return false;
    }

    if !closed && !matches!(action, ALLOW | DENY) {
        return true;
    }

    let Some(question) = take(|question| question.sheet == Some(sheet)) else {
        return true;
    };

    if !closed {
        super::platform(super::platform_call::Call::CloseSheet { sheet });
    }

    let allowed = !closed && action == ALLOW;

    crate::support::executor::spawn(move || {
        if allowed {
            allow(&question);
        } else {
            refuse(&question, "declined");
        }
    });

    true
}

/// Drops the question of a request its plugin no longer waits for.
pub(super) fn forget(request: u64) -> bool {
    let Some(question) = take(|question| question.request == request) else {
        return false;
    };

    if let Some(sheet) = question.sheet {
        super::platform(super::platform_call::Call::CloseSheet { sheet });
    }

    true
}

pub(super) fn reset() {
    questions().open.clear();
}
