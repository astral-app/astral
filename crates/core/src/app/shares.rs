use std::sync::Mutex;

use serde_json::{Value, json};

use crate::lua::enums::Event;
use crate::support::base64::encode_base64;

pub const MAX_FILE_BYTES: usize = 8 << 20;
pub const MAX_FILES: usize = 10;

static EARLY: Mutex<Vec<Share>> = Mutex::new(Vec::new());

#[derive(Clone)]
pub struct SharedFile {
    pub name: String,
    pub kind: String,
    pub bytes: Option<Vec<u8>>,
    pub size: u64,
}

pub struct Share {
    pub text: Option<String>,
    pub subject: Option<String>,
    pub files: Vec<SharedFile>,
}

fn file_json(file: &SharedFile) -> Value {
    let mut entry = json!({ "name": file.name, "type": file.kind, "size": file.size });

    if let Some(bytes) = file
        .bytes
        .as_deref()
        .filter(|bytes| bytes.len() <= MAX_FILE_BYTES)
    {
        entry["data_base64"] = json!(encode_base64(bytes));
    }

    entry
}

pub fn share_json(share: &Share) -> Value {
    let mut value = json!({
        "files": share.files.iter().take(MAX_FILES).map(file_json).collect::<Vec<_>>(),
    });

    if let Some(text) = share.text.as_deref().filter(|text| !text.is_empty()) {
        value["text"] = json!(text);
    }

    if let Some(subject) = share
        .subject
        .as_deref()
        .filter(|subject| !subject.is_empty())
    {
        value["subject"] = json!(subject);
    }

    value
}

pub fn wanted() -> bool {
    super::expected_listeners::listens(Event::ShareReceive)
}

pub fn receive(share: &Share) -> bool {
    if share.text.is_none() && share.files.is_empty() {
        return false;
    }

    crate::lua::host::events::receive_share(&share_json(share))
}

pub fn receive_or_hold(share: Share) -> bool {
    if super::started() {
        return receive(&share);
    }

    let mut early = EARLY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if early.len() < MAX_FILES {
        early.push(share);
    }

    true
}

pub fn open_early() {
    let early = core::mem::take(
        &mut *EARLY
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );

    for share in &early {
        receive(share);
    }
}
