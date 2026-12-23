use std::sync::{PoisonError, RwLock};

use serde_json::Value;

use super::cursor::Cursor;
use super::host_log::{self, Labels};
use super::tag::Tag;

const MOST: usize = 32;

static WANTED: RwLock<Vec<String>> = RwLock::new(Vec::new());

fn wanted() -> std::sync::RwLockReadGuard<'static, Vec<String>> {
    WANTED.read().unwrap_or_else(PoisonError::into_inner)
}

pub fn want(event: &str) -> Option<u32> {
    let mut names = WANTED.write().unwrap_or_else(PoisonError::into_inner);

    let index = names.iter().position(|name| name == event).or_else(|| {
        (names.len() < MOST).then(|| {
            names.push(event.to_owned());
            names.len() - 1
        })
    })?;

    Some(1 << index)
}

pub fn is_wanted(event: &str) -> bool {
    wanted().iter().any(|name| name == event)
}

pub fn nothing_wanted() -> bool {
    wanted().is_empty()
}

pub(super) fn names_in(mask: u32) -> Vec<String> {
    wanted()
        .iter()
        .enumerate()
        .filter(|(index, _)| mask & (1 << index) != 0)
        .map(|(_, name)| name.clone())
        .collect()
}

pub(super) fn listed(value: &[u8]) -> Vec<String> {
    let mut cursor = Cursor::new(value, 0);
    let count = cursor.read32();
    let mut names = Vec::new();

    for _ in 0..count {
        if cursor.failed() || cursor.read8() != Tag::String as u8 {
            break;
        }

        let length = cursor.read32() as usize;

        let Some(name) = cursor.take(length) else {
            break;
        };

        names.push(String::from_utf8_lossy(name).into_owned());
    }

    names
}

pub fn payload(bytes: &[u8], names: &[(String, u16)]) -> Value {
    if bytes.is_empty() {
        return Value::Null;
    }

    host_log::decode(
        &mut Cursor::new(bytes, 0),
        names,
        0,
        Labels::Plain,
        host_log::MAX_TEXT,
    )
}
