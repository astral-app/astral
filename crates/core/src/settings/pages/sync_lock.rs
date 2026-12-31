use std::sync::Arc;

use serde_json::{Value, json};

use super::setup_share::{QR_SIZE, qr_image};
use super::{ROW_ACTION, ROW_INFO, ROW_SWITCH, row};
use crate::app::cloud::lock;
use crate::app::cloud::sealing::Key;
use crate::app::cloud::{Pending, ask};
use crate::app::host::{self, Request};
use crate::app::phoenix_sheets::{self, EventHandler};
use crate::settings::model::Row;
use crate::support::question::Question;
use crate::support::translations::tr;

pub const LINK_PREFIX: &str = "astral://sync-key?code=";
const SHEET: u64 = crate::app::star_prompt::SHEET - 8;
const TOGGLE: &str = "switch.cloud-lock";
const SHOW: &str = "cloud-lock-code";
const ENTER: &str = "cloud-lock-enter";
const COPY: &str = "copy";
const TURN_ON: &str = "turn-on";
const OPEN: &str = "open";
const CODE_SIZE: f64 = 17.0;

const PROMISES: [&str; 3] = [
    "ASTRAL_SYNC_LOCK_EXPLAINED",
    "ASTRAL_SYNC_LOCK_LOSS",
    "ASTRAL_SYNC_LOCK_OTHER_DEVICES",
];

fn button(label: &str, action: &str, style: &str) -> Value {
    json!({"type": "buttons", "buttons": [{"label": label, "action": action, "style": style}]})
}

fn text(key: &'static str) -> Value {
    json!({"type": "text", "text": tr(key)})
}

fn code_items(code: &str) -> [Value; 2] {
    [
        json!({"type": "code", "text": code, "size": CODE_SIZE}),
        button(tr("ASTRAL_SYNC_LOCK_COPY"), COPY, "secondary"),
    ]
}

/// What locking means, loss included, with the code. Only the last button turns the lock on.
pub fn turn_on_spec(code: &str) -> Value {
    let items: Vec<Value> = PROMISES
        .iter()
        .map(|key| match *key {
            "ASTRAL_SYNC_LOCK_LOSS" => {
                json!({"type": "text", "text": tr(key), "color": "danger"})
            }
            _ => text(key),
        })
        .chain(code_items(code))
        .chain([button(tr("ASTRAL_SYNC_LOCK_SAVED"), TURN_ON, "primary")])
        .collect();

    json!({"title": tr("ASTRAL_SYNC_LOCK_TITLE"), "items": items})
}

pub fn code_spec(code: &str) -> Value {
    let picture = qr_image(&format!("{LINK_PREFIX}{code}")).map(|image| {
        json!({"type": "row", "justify": "center", "items": [
            {"type": "image", "url": image, "width": QR_SIZE, "height": QR_SIZE},
        ]})
    });
    let items: Vec<Value> = picture
        .into_iter()
        .chain([text("ASTRAL_SYNC_LOCK_SCAN")])
        .chain(code_items(code))
        .collect();

    json!({"title": tr("ASTRAL_SYNC_LOCK_CODE"), "items": items})
}

fn enter_spec() -> Value {
    json!({
        "title": tr("ASTRAL_SYNC_LOCK_ENTER"),
        "subtitle": tr("ASTRAL_SYNC_LOCK_ENTER_HELP"),
        "items": [{
            "type": "input",
            "key": "code",
            "action": OPEN,
            "placeholder": "XXXX-XXXX-XXXX",
            "send_label": tr("ASTRAL_SYNC_LOCK_OPEN"),
        }],
    })
}

fn copy(code: &str) {
    host::request(Request::WriteClipboard { value: code });
    host::toast(tr("ASTRAL_SYNC_LOCK_COPIED"), "");
}

fn events(key: Key) -> EventHandler {
    Arc::new(move |action: &str, _: &str, ended: bool| match action {
        COPY if !ended => copy(&key.code()),
        TURN_ON if !ended => {
            phoenix_sheets::close(SHEET);
            lock::turn_on(key.clone());
        }
        _ => {}
    })
}

fn offer() {
    let Some(key) = Key::random() else {
        return host::toast(tr("ASTRAL_SYNC_LOCK_FAILED"), "");
    };

    phoenix_sheets::open(SHEET, &turn_on_spec(&key.code()), events(key));
}

fn show_code() {
    if let Some(key) = lock::key() {
        phoenix_sheets::open(SHEET, &code_spec(&key.code()), events(key));
    }
}

fn enter_code() {
    let events: EventHandler = Arc::new(|action: &str, value: &str, ended: bool| {
        if !ended && action == OPEN && !value.trim().is_empty() {
            phoenix_sheets::close(SHEET);
            lock::use_code(value);
        }
    });
    phoenix_sheets::open(SHEET, &enter_spec(), events);
}

fn confirm_turning_off() {
    let question = Question {
        title: tr("ASTRAL_SYNC_LOCK_TURN_OFF").into(),
        message: tr("ASTRAL_SYNC_LOCK_TURN_OFF_CONFIRM").into(),
        confirm: tr("ASTRAL_SYNC_LOCK_TURN_OFF").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };

    ask(Pending::Unlock, &question);
}

/// The rows of a device that cannot read the cloud's data until it gets the key.
pub fn locked_rows() -> Vec<Row> {
    vec![
        row(
            "cloud-locked",
            tr("ASTRAL_SYNC_LOCK_NEEDS_KEY"),
            "res://ic_mana_lock",
            ROW_INFO,
        )
        .subtitle(tr("ASTRAL_SYNC_LOCK_NEEDS_KEY_DESC")),
        row(
            ENTER,
            tr("ASTRAL_SYNC_LOCK_ENTER"),
            "res://ic_mana_key",
            ROW_ACTION,
        ),
    ]
}

pub fn rows() -> Vec<Row> {
    let on = lock::key().is_some();

    let explanation = if lock::was_unlocked_elsewhere() {
        "ASTRAL_SYNC_LOCK_UNLOCKED_ELSEWHERE"
    } else {
        "ASTRAL_SYNC_LOCK_DESC"
    };

    let mut rows = vec![
        row(
            "cloud-lock",
            tr("ASTRAL_SYNC_LOCK"),
            "res://ic_mana_lock",
            ROW_SWITCH,
        )
        .subtitle(tr(explanation))
        .on(on),
    ];

    if on {
        rows.push(row(
            SHOW,
            tr("ASTRAL_SYNC_LOCK_CODE"),
            "res://ic_mana_key",
            ROW_ACTION,
        ));
    }

    rows
}

pub fn action(key: &str) -> bool {
    match key {
        TOGGLE if lock::key().is_some() => confirm_turning_off(),
        TOGGLE => offer(),
        SHOW => show_code(),
        ENTER => enter_code(),
        _ => return false,
    }

    true
}
