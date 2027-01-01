//! Tells the engine which text reaches an addon from outside, and the screen which followed text it
//! shows. Only the studio's phone follows text.

use core::ffi::c_int;
use std::cell::RefCell;
use std::collections::HashMap;

use astral_pluto_vm::Origin;
use astral_pluto_vm::origins::{self, Arrival};

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;
use crate::host::Plugin;
use crate::wire::provenance::{self, Answer};

/// What the engine calls every function of astral.
const HOST_CALL: &str = "?";

const OWN_CHUNKS: [&str; 2] = ["astral", "astral.type_checks"];
const DEEPEST: usize = 8;
const DEEPEST_SHOWN: usize = 6;
const MOST_LABELLED: usize = 4000;
const CHILDREN: &str = "children";
const SCREEN: &str = "ui.";

pub const EVENT: &str = "event";
pub const WEB: &str = "web";
pub const SETTING: &str = "setting";
pub const STORAGE: &str = "storage";
pub const FILE: &str = "file";
pub const HANDED: &str = "handed";
pub const ANSWER: &str = "answer";

type Saved = (String, &'static str, String);

#[derive(Default)]
struct Followed {
    next: Option<(&'static str, String)>,
    addresses: HashMap<u64, String>,
    saved: HashMap<Saved, Origin>,
}

thread_local! {
    static FOLLOWED: RefCell<Followed> = RefCell::default();
}

/// Follows text on this thread from here on. Addons that already run are only followed after a restart.
pub fn start() {
    FOLLOWED.take();
    origins::start(|chunk| OWN_CHUNKS.contains(&chunk));
}

/// Says where the text of the next call into an addon comes from.
#[inline(always)]
pub(crate) fn comes_from(kind: &'static str, label: impl FnOnce() -> String) {
    if origins::is_on() {
        FOLLOWED.with_borrow_mut(|followed| followed.next = Some((kind, label())));
    }
}

/// Remembers the address a request goes to, for the text its answer brings.
#[inline(always)]
pub(crate) fn asks(request: u64, address: impl FnOnce() -> String) {
    if origins::is_on() {
        FOLLOWED.with_borrow_mut(|followed| followed.addresses.insert(request, address()));
    }
}

#[inline(always)]
pub(crate) fn is_answered(request: u64) {
    if origins::is_on()
        && let Some(address) =
            FOLLOWED.with_borrow_mut(|followed| followed.addresses.remove(&request))
    {
        comes_from(WEB, || address);
    }
}

struct Labels<'a> {
    kind: &'static str,
    label: &'a str,
    saved: Origin,
    left: usize,
}

impl Labels<'_> {
    fn text(&mut self, lua: &mut Lua, index: c_int, field: &str) {
        self.left = self.left.saturating_sub(1);
        lua.replace_text(index, |text| {
            origins::arrived(
                text,
                &Arrival {
                    kind: self.kind,
                    label: self.label,
                    field: Some(field).filter(|field| !field.is_empty()),
                    happened: matches!(self.kind, EVENT | WEB | HANDED),
                    saved: self.saved,
                },
            )
        });
    }

    fn table(&mut self, lua: &mut Lua, field: &str, depth: usize) {
        if depth == 0 {
            return;
        }

        lua.push_nil();

        while lua.next(-2) {
            if self.left == 0 {
                lua.pop(2);
                return;
            }

            let is_text = lua.kind(-1) == lua::Type::String && lua.origin_at(-1).is_none();

            if is_text || lua.is_table(-1) {
                let step = path_step(lua, -2);

                let inner = if field.is_empty() {
                    step
                } else {
                    format!("{field}.{step}")
                };

                if is_text {
                    self.text(lua, -1, &inner);
                    lua.push_value(-2);
                    lua.push_value(-2);
                    lua.raw_set(-5);
                } else {
                    self.table(lua, &inner, depth - 1);
                }
            }

            lua.pop(1);
        }
    }

    fn value(&mut self, lua: &mut Lua, index: c_int) {
        if lua.is_table(index) {
            lua.push_value(index);
            self.table(lua, "", DEEPEST);
            lua.pop(1);
        } else if lua.kind(index) == lua::Type::String {
            self.text(lua, index, "");
        }
    }
}

fn path_step(lua: &mut Lua, index: c_int) -> String {
    match lua.kind(index) {
        lua::Type::String => {
            String::from_utf8_lossy(lua.raw_bytes(index).unwrap_or_default()).into_owned()
        }
        lua::Type::Number => lua.to_integer(index).to_string(),
        _ => String::new(),
    }
}

/// Labels the text that is handed to an addon in the topmost `count` values.
#[inline(always)]
pub(crate) fn hand_over(plugin: &Plugin, count: c_int, stage: &str) {
    if origins::is_on() {
        label_arguments(plugin, count, stage);
    }
}

fn label_arguments(plugin: &Plugin, count: c_int, stage: &str) {
    let mut lua = unsafe { Lua::from_raw(plugin.state()) };
    let (kind, label) = FOLLOWED
        .with_borrow_mut(|followed| followed.next.take())
        .unwrap_or_else(|| (HANDED, stage.to_owned()));

    let mut labels = Labels {
        kind,
        label: &label,
        saved: Origin::NONE,
        left: MOST_LABELLED,
    };

    let first = lua.top() - count + 1;

    for index in first..=lua.top() {
        if lua.is_table(index) || lua.origin_at(index).is_none() {
            labels.value(&mut lua, index);
        }
    }
}

/// Labels the text on top of the stack like the next call into an addon.
#[inline(always)]
pub(crate) fn label_text(lua: &mut Lua) {
    if !origins::is_on() {
        return;
    }

    let next = FOLLOWED.with_borrow(|followed| followed.next.clone());

    if let Some((kind, label)) = next {
        Labels {
            kind,
            label: &label,
            saved: Origin::NONE,
            left: 1,
        }
        .text(lua, -1, "");
    }
}

/// Where a call of the API keeps what it reads or writes, and whether it reads it.
fn kept_by(path: &str) -> Option<(&'static str, bool)> {
    Some(match path {
        "settings.get" | "settings.text" | "settings.choice" | "settings.color" => (SETTING, true),
        "settings.set" => (SETTING, false),
        "storage.get" | "storage.account.get" => (STORAGE, true),
        "storage.set" | "storage.account.set" => (STORAGE, false),
        "files.read" => (FILE, true),
        "files.write" => (FILE, false),
        _ => return None,
    })
}

fn origins_in(lua: &mut Lua, depth: usize, found: &mut Vec<Origin>) {
    let origin = lua.origin_at(-1);

    if !origin.is_none() {
        found.push(origin);
    } else if lua.is_table(-1) && depth > 0 {
        lua.push_nil();

        while lua.next(-2) {
            if path_step(lua, -2) != CHILDREN {
                origins_in(lua, depth - 1, found);
            }

            lua.pop(1);
        }
    }
}

/// The origin of all followed text in the value on top, except in what is inside an element.
#[inline(always)]
pub(crate) fn of_top(lua: &mut Lua) -> Origin {
    if !origins::is_on() {
        return Origin::NONE;
    }

    let mut found = Vec::new();
    origins_in(lua, DEEPEST_SHOWN, &mut found);

    origins::of_all(&found)
}

fn saved_as(lua: &Lua, kind: &'static str) -> Option<Saved> {
    let plugin = lua.plugin()?.identifier().to_owned();
    let key = lua.raw_bytes(2)?;

    Some((plugin, kind, String::from_utf8_lossy(key).into_owned()))
}

/// Notes what a call of the API is given: its path, then its arguments.
#[inline(always)]
pub(crate) fn called(lua: &mut Lua) {
    if origins::is_on() {
        note_given(lua);
    }
}

fn note_given(lua: &mut Lua) {
    let path = path_step(lua, 1);

    if let Some((kind, false)) = kept_by(&path) {
        if let Some(saved) = saved_as(lua, kind) {
            lua.push_value(3);
            let origin = of_top(lua);
            lua.pop(1);
            FOLLOWED.with_borrow_mut(|followed| followed.saved.insert(saved, origin));
        }
    } else if path.starts_with(SCREEN)
        && let Some(owner) = lua.plugin().map(|plugin| plugin.identifier().to_owned())
    {
        for index in 2..=lua.top() {
            lua.push_value(index);
            show(lua, &owner, &format!("astral.{path}"), DEEPEST_SHOWN);
            lua.pop(1);
        }
    }
}

fn show(lua: &mut Lua, owner: &str, way: &str, depth: usize) {
    let origin = lua.origin_at(-1);

    if !origin.is_none() {
        let text = String::from_utf8_lossy(lua.raw_bytes(-1).unwrap_or_default()).into_owned();
        provenance::answered(owner, way, Answer::Text(text), origin.id());
    } else if lua.is_table(-1) && depth > 0 {
        lua.push_nil();

        while lua.next(-2) {
            show(lua, owner, way, depth - 1);
            lua.pop(1);
        }
    }
}

/// Gives back what a call of the API answered, with its text labelled: the arguments are the path,
/// the first argument of the call, and the answers.
pub(crate) fn answer(lua: &mut Lua) -> Outcome {
    let path = path_step(lua, 1);
    let answers = lua.top() - 2;
    let kept = kept_by(&path).filter(|(_, reads)| *reads);

    if let Some((kind, _)) = kept
        && let Some(saved) = saved_as(lua, kind)
    {
        let mut labels = Labels {
            kind,
            label: &saved.2,
            saved: FOLLOWED
                .with_borrow(|followed| followed.saved.get(&saved).copied())
                .unwrap_or(Origin::NONE),
            left: MOST_LABELLED,
        };

        for index in 3..=lua.top() {
            labels.value(lua, index);
        }

        return Ok(answers);
    }

    let call = format!("astral.{path}");

    let mut labels = Labels {
        kind: ANSWER,
        label: &call,
        saved: Origin::NONE,
        left: MOST_LABELLED,
    };

    for index in 3..=lua.top() {
        lua.replace_text(index, |text| {
            origins::renamed(text, HOST_CALL, &call).unwrap_or_else(|| text.clone())
        });

        if lua.is_table(index) || lua.origin_at(index).is_none() {
            labels.value(lua, index);
        }
    }

    Ok(answers)
}

pub(crate) fn is_on() -> bool {
    origins::is_on()
}
