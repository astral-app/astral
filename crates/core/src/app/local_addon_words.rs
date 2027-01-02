use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use serde_json::{Value, json};

use super::host::{self, Request};
use super::local_addons::{self, Action, Kind, LocalAddon, MAX_WISH, Place};
use super::state::app;
use super::tweak_words;
use crate::support::host_callback::Changed;
use crate::support::question::Question;
use crate::support::translations::{tr, tr_with};

const PROMPTS: &str = include_str!("local_addon_prompts.json");
const SORT: &str = "sort";
const LOOKS: &str = "looks";
const FIRST_REQUEST: u64 = (1 << 62) + (1 << 61);
const MAX_TOKENS: i64 = 200;

static SPECS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(PROMPTS).unwrap_or(Value::Null));
static NEXT: AtomicU64 = AtomicU64::new(FIRST_REQUEST);
static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

struct Asked {
    request: u64,
    part: String,
    wish: String,
    replaces: String,
    changed: Changed,
}

pub fn spec(part: &str) -> (&'static str, Value) {
    (
        SPECS[part]["rules"].as_str().unwrap_or_default(),
        json!({ "schema": SPECS[part]["schema"], "tools": [] }),
    )
}

fn texts<'a>(answer: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    answer[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn from_wish(wish: &str, said: &str) -> Option<String> {
    let said = said.trim().trim_start_matches(['#', '@']);
    let is_there = !said.is_empty() && wish.to_lowercase().contains(&said.to_lowercase());

    is_there.then(|| said.to_owned())
}

fn actions(answer: &Value, key: &str) -> Option<Vec<Action>> {
    let given = &answer[key];
    let listed = if given.is_array() {
        given.clone()
    } else {
        json!([given])
    };
    let mut actions: Vec<Action> = serde_json::from_value(listed).ok()?;
    let mut kept = Vec::new();

    for action in actions.drain(..) {
        if !kept.contains(&action) {
            kept.push(action);
        }
    }

    Some(kept)
}

pub fn understood(part: &str, wish: &str, answer: &str) -> Option<LocalAddon> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let kind: Kind = serde_json::from_value(json!(part)).ok()?;
    let text = |key: &str| answer[key].as_str().unwrap_or_default().trim().to_owned();
    let said = |key: &str| from_wish(wish, &text(key)).unwrap_or_default();
    let key = match kind {
        Kind::Outgoing => "change",
        Kind::Button => "action",
        _ => "actions",
    };
    let mut addon = LocalAddon {
        wish: wish.to_owned(),
        on: true,
        kind,
        actions: actions(&answer, key)?,
        ..LocalAddon::default()
    };

    match kind {
        Kind::Incoming => {
            addon.place =
                serde_json::from_value::<Place>(answer["place"].clone()).unwrap_or_default();
            addon.person = said("person");
            addon.channel = said("channel");
            addon.words = texts(&answer, "words")
                .filter_map(|word| from_wish(wish, word))
                .collect();

            if addon.actions != [Action::Hide] {
                addon.actions.retain(|action| *action != Action::Hide);
            }
        }
        Kind::Outgoing => {
            let changes_words = addon.actions.contains(&Action::Replace);
            let is_case = addon
                .actions
                .iter()
                .any(|action| matches!(action, Action::Uppercase | Action::Lowercase));
            addon.find = if changes_words {
                said("find")
            } else {
                String::new()
            };
            addon.text = if is_case { String::new() } else { text("text") };
        }
        Kind::Button => {
            addon.text = text("text");
            addon.label = text("label");
        }
        Kind::AppOpens => addon.text = text("text"),
        Kind::EveryDay => {
            addon.text = text("text");
            addon.time = text("time");
        }
    }

    addon.is_sound().then_some(addon)
}

pub fn sorted(answer: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let part = answer["kind"].as_str()?;

    (part == LOOKS || SPECS[part].is_object()).then(|| part.to_owned())
}

fn ask(part: &str, wish: &str, replaces: &str, changed: Changed) -> bool {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Asked {
        request,
        part: part.to_owned(),
        wish: wish.to_owned(),
        replaces: replaces.to_owned(),
        changed,
    });
    let (rules, spec) = spec(part);

    host::request(Request::AiGenerate {
        request,
        prompt: wish,
        instructions: rules,
        maximum_tokens: MAX_TOKENS,
        spec: &spec.to_string(),
    })
    .flag()
}

pub fn make(wish: &str, replaces: &str, changed: Changed) -> bool {
    let wish: String = wish
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_WISH)
        .collect();

    tweak_words::allowed() && !wish.is_empty() && ask(SORT, &wish, replaces, changed)
}

fn offer(mut addon: LocalAddon, asked: Asked) {
    addon.id = asked.replaces;
    let question = Question {
        title: tr("ASTRAL_LOCAL_ADDON_OFFER").into(),
        message: tr_with("ASTRAL_LOCAL_ADDON_OFFER_MESSAGE", &[("wish", asked.wish)]),
        icon: "res://ic_mana_magic_wand".into(),
        details: addon.explained(),
        confirm: tr("ASTRAL_LOCAL_ADDON_ADD").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };
    let changed = asked.changed;

    super::questions::ask_to(&question, move || {
        let saved = app().is_some_and(|current| local_addons::save(current, addon));
        host::toast(
            tr(if saved {
                "ASTRAL_LOCAL_ADDON_ADDED"
            } else {
                "ASTRAL_LOCAL_ADDON_TOO_MANY"
            }),
            "",
        );
        changed();
    });
}

fn take(asked: Asked, text: &str) {
    if asked.part != SORT {
        match understood(&asked.part, &asked.wish, text) {
            Some(addon) => offer(addon, asked),
            None => host::toast(tr("ASTRAL_LOCAL_ADDON_NOT_POSSIBLE"), ""),
        }

        return;
    }

    let goes_on = match sorted(text).as_deref() {
        Some(LOOKS) => tweak_words::ask_model(&asked.wish, asked.changed),
        Some(part) => ask(part, &asked.wish, &asked.replaces, asked.changed),
        None => false,
    };

    if !goes_on {
        host::toast(tr("ASTRAL_LOCAL_ADDON_NOT_POSSIBLE"), "");
    }
}

pub fn answered(request: u64, result: &Value) -> bool {
    if request < FIRST_REQUEST {
        return false;
    }

    let asked = ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_if(|asked| asked.request == request);

    if let Some(asked) = asked {
        take(asked, result["text"].as_str().unwrap_or_default());
    }

    true
}
