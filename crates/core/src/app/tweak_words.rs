use crate::support::question::Question;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::host::{self, Request};
use super::state::app;
use super::tweaks::{self, COLORS, ELEMENTS, Tweak};
use crate::support::host_callback::Changed;
use crate::support::translations::{tr, tr_with};

pub const ALLOWED: &str = "tweak-model";
pub const MAX_WORDS: usize = 200;
const STORE: &str = "astral";
const FIRST_REQUEST: u64 = 1 << 62;
const MAX_TOKENS: i64 = 120;
const NONE: &str = "none";

const CHANGES: [&str; 7] = [
    "hide",
    "fade",
    "bigger",
    "much_bigger",
    "smaller",
    "color",
    "background",
];

struct Asked {
    request: u64,
    words: String,
    changed: Changed,
}

static NEXT: AtomicU64 = AtomicU64::new(FIRST_REQUEST);
static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

/// Whether this phone has a model of its own that can read what the user types.
pub fn available() -> bool {
    host::request(Request::AiAvailability)
        .into_text()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|found| found["available"] == true)
}

pub fn allowed() -> bool {
    app().is_some_and(|current| current.flag(STORE, ALLOWED, false))
}

pub fn allow(yes: bool) {
    if let Some(current) = app() {
        current.set(STORE, ALLOWED, Value::Bool(yes));
    }
}

pub fn ask_permission(then: impl FnOnce() + Send + 'static) {
    let question = Question {
        title: tr("ASTRAL_TWEAK_MODEL_TITLE").into(),
        message: tr("ASTRAL_TWEAK_MODEL_MESSAGE").into(),
        icon: "res://ic_mana_shield".into(),
        confirm: tr("ASTRAL_TWEAK_MODEL_ALLOW").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };
    super::questions::ask_to(&question, move || {
        allow(true);
        then();
    });
}

pub fn instructions() -> String {
    let elements: Vec<String> = ELEMENTS
        .iter()
        .map(|element| format!("- {}: {}", element.name, element.meaning))
        .collect();

    format!(
        "Pick the one part of a chat app the user wants to change, and how. \
         Answer none when no part fits or the change is not listed. Parts:\n{}",
        elements.join("\n")
    )
}

pub fn schema() -> Value {
    let one_of = |names: Vec<&str>| {
        let names: Vec<&str> = names.into_iter().chain([NONE]).collect();
        json!({ "type": "string", "enum": names })
    };

    json!({
        "type": "object",
        "properties": {
            "part": one_of(ELEMENTS.iter().map(|element| element.name).collect()),
            "change": one_of(CHANGES.to_vec()),
            "color": one_of(COLORS.iter().map(|(name, ..)| *name).collect()),
        },
        "required": ["part", "change", "color"],
    })
}

/// The tweak the model picked. Anything outside the fixed lists counts as no answer.
pub fn picked(answer: &str) -> Option<Tweak> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let change = answer["change"].as_str()?;

    let change = match change {
        "color" | "background" => format!("{change}.{}", answer["color"].as_str()?),
        change => change.to_owned(),
    };

    Tweak::new(answer["part"].as_str()?, &change)
}

pub fn ask_model(words: &str, changed: Changed) -> bool {
    if !allowed() {
        return false;
    }

    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Asked {
        request,
        words: words.to_owned(),
        changed,
    });

    host::request(Request::AiGenerate {
        request,
        prompt: words,
        instructions: &instructions(),
        maximum_tokens: MAX_TOKENS,
        spec: &json!({ "schema": schema(), "tools": [] }).to_string(),
    })
    .flag()
}

/// Shows a change in words, and makes it only on a yes.
pub fn offer(tweak: Tweak, words: &str, changed: Changed) {
    let message = if words.is_empty() {
        tr("ASTRAL_TWEAK_OFFER_SHARED").to_owned()
    } else {
        tr_with("ASTRAL_TWEAK_OFFER", &[("words", words.to_owned())])
    };

    let question = Question {
        title: tweak.title(),
        message,
        icon: "res://ic_mana_magic_wand".into(),
        confirm: tr("ASTRAL_TWEAK_ADD").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };
    super::questions::ask_to(&question, move || {
        tweaks::add(tweak);
        changed();
    });
}

/// Takes the model's answer to a request of ours, and says whether it was one.
pub fn answered(request: u64, result: &Value) -> bool {
    if request < FIRST_REQUEST {
        return false;
    }

    let asked = ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_if(|asked| asked.request == request);

    if let Some(asked) = asked {
        match result["text"].as_str().and_then(picked) {
            Some(tweak) => offer(tweak, &asked.words, asked.changed),
            None => host::toast(tr("ASTRAL_TWEAK_NOT_UNDERSTOOD"), ""),
        }
    }

    true
}
