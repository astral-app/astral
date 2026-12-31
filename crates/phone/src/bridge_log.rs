use std::collections::{BTreeMap, VecDeque};
use std::fmt::{self, Write};

use astral_core::app::host::Reply;
use astral_core::lua::host::activity;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const KEPT_CALLS: usize = 500;
const DETAIL_CHARS: usize = 240;
const ELLIPSIS: char = '…';

struct Bounded {
    text: String,
    full: bool,
}

impl Write for Bounded {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        for character in part.chars() {
            if self.text.chars().count() >= DETAIL_CHARS {
                self.full = true;
                return Err(fmt::Error);
            }

            self.text.push(character);
        }

        Ok(())
    }
}

pub fn bounded_debug(value: &impl fmt::Debug) -> String {
    let mut written = Bounded {
        text: String::new(),
        full: false,
    };

    let _ = write!(written, "{value:?}");

    if written.full {
        written.text.push(ELLIPSIS);
    }

    written.text
}

pub fn method_of(detail: &str) -> &str {
    detail
        .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
        .next()
        .unwrap_or_default()
}

pub fn reply_text(reply: &Reply) -> String {
    match reply {
        Reply::Done => "done".into(),
        Reply::Flag(flag) => flag.to_string(),
        Reply::Text(Some(text)) => format!("text, {} bytes", text.len()),
        Reply::Text(None) | Reply::Bytes(None) => "nothing".into(),
        Reply::Bytes(Some(bytes)) => format!("{} bytes", bytes.len()),
        Reply::Unsupported => "unsupported".into(),
    }
}

/// What a kind of request was last answered, and whether an addon's code asked it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastAnswer {
    pub method: String,
    pub reply: String,
    pub at: u64,
    pub by_addon: bool,
}

#[derive(Default)]
pub struct BridgeLog {
    calls: VecDeque<Value>,
    answers: BTreeMap<String, LastAnswer>,
    next: u64,
}

impl BridgeLog {
    pub fn record(&mut self, detail: &str, reply: &Reply) {
        self.note(method_of(detail), detail, &reply_text(reply));
    }

    pub fn note(&mut self, method: &str, detail: &str, reply: &str) {
        self.next += 1;
        self.answers.insert(
            method.to_owned(),
            LastAnswer {
                method: method.to_owned(),
                reply: reply.to_owned(),
                at: self.next,
                by_addon: activity::current().is_some(),
            },
        );
        self.calls.push_back(json!({
            "id": self.next,
            "method": method,
            "detail": detail,
            "reply": reply,
        }));

        if self.calls.len() > KEPT_CALLS {
            self.calls.pop_front();
        }
    }

    pub fn answers(&self) -> Vec<LastAnswer> {
        self.answers.values().cloned().collect()
    }

    pub fn after(&self, after: u64) -> Vec<Value> {
        self.calls
            .iter()
            .filter(|call| call["id"].as_u64().is_some_and(|id| id > after))
            .cloned()
            .collect()
    }
}
