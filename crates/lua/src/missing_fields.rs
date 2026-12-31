//! Tells the bug finder which fields a plugin looked for in JSON it was given and did not find.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;
use crate::json::MAXIMUM_TABLE_DEPTH;

const PLACE: &str = "place";
const MOST_MISSING: usize = 256;
const TABLE: i32 = 1;
const KEY: i32 = 2;

/// Where a field would be: the numbered text it was looked for in, the place of the table around it as a
/// JSON pointer, and its name or its position, counted from one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Missing {
    pub text: usize,
    pub around: String,
    pub field: Field,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(untagged)]
pub enum Field {
    Position(i64),
    Name(String),
}

#[derive(Default)]
struct Watch {
    texts: Vec<String>,
    missing: Vec<Missing>,
}

static WATCHING: AtomicBool = AtomicBool::new(false);

static WATCH: Mutex<Watch> = Mutex::new(Watch {
    texts: Vec::new(),
    missing: Vec::new(),
});

fn watch() -> MutexGuard<'static, Watch> {
    WATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Watches what plugins decode from `text` from now on, and returns its number.
pub fn watch_text(text: &str) -> usize {
    let mut watch = watch();
    WATCHING.store(true, Ordering::Relaxed);

    watch
        .texts
        .iter()
        .position(|known| known == text)
        .unwrap_or_else(|| {
            watch.texts.push(text.to_owned());
            watch.texts.len() - 1
        })
}

/// Stops watching, and returns what was looked for in vain.
pub fn stop() -> Vec<Missing> {
    WATCHING.store(false, Ordering::Relaxed);

    core::mem::take(&mut *watch()).missing
}

/// The number of a watched text.
pub(crate) fn number_of(text: &[u8]) -> Option<usize> {
    if !WATCHING.load(Ordering::Relaxed) {
        return None;
    }

    watch()
        .texts
        .iter()
        .position(|known| known.as_bytes() == text)
}

fn not_found(lua: &mut Lua) -> Outcome {
    let field = match lua.kind(KEY) {
        lua::Type::Number if lua.is_integer(KEY) => Some(Field::Position(lua.to_integer(KEY))),
        lua::Type::String => lua.text(KEY).map(Field::Name),
        _ => None,
    };

    if let Some(field) = field
        && lua.get_metatable(TABLE)
    {
        lua.get_field(-1, PLACE);
        let place = lua.text(-1).unwrap_or_default();
        lua.pop(2);
        let (text, around) = place.split_once(' ').unwrap_or_default();

        let missing = Missing {
            text: text.parse().unwrap_or_default(),
            around: around.to_owned(),
            field,
        };

        let mut watch = watch();

        if watch.missing.len() < MOST_MISSING && !watch.missing.contains(&missing) {
            watch.missing.push(missing);
        }
    }

    lua.push_nil();

    Ok(1)
}

/// The place of a field in a JSON pointer.
pub fn step(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

fn mark_at(lua: &mut Lua, value: &Value, place: &str, depth: i32) {
    if depth > MAXIMUM_TABLE_DEPTH || !lua.is_table(-1) {
        return;
    }

    match value {
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                lua.raw_get_index(-1, position as lua::Integer + 1);
                mark_at(lua, item, &format!("{place}/{position}"), depth + 1);
                lua.pop(1);
            }
        }
        Value::Object(fields) => {
            for (name, item) in fields {
                lua.get_field(-1, name);
                mark_at(lua, item, &format!("{place}/{}", step(name)), depth + 1);
                lua.pop(1);
            }
        }
        _ => return,
    }

    lua.create_table(0, 2);
    lua.push_str(place);
    lua.set_field(-2, PLACE);
    lua.push_function(not_found);
    lua.set_field(-2, "__index");
    lua.set_metatable(-2);
}

/// Watches the table on top of the stack, which was decoded from the text `number`.
pub(crate) fn mark(lua: &mut Lua, value: &Value, number: usize) {
    mark_at(lua, value, &format!("{number} "), 0);
}
