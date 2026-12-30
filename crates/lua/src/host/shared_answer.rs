use core::ffi::c_int;
use std::cell::RefCell;

use serde_json::Value;

use super::Plugin;
use super::api::Outcome;
use crate::handle::Lua;
use crate::plugins::package::ANSWER_JSON_API;

/// The registry's name for the metatable that reads an answer's parts when a hook asks for them.
pub const METATABLE: &str = "astral.answer";

/// An answer of Discord on its way through the addons, read once and written once for all of them.
#[derive(Default)]
pub struct SharedAnswer {
    body: Vec<u8>,
    json: Option<Value>,
    is_parsed: bool,
    is_body_old: bool,
    was_read: bool,
}

thread_local! {
    static ASKED: RefCell<Option<SharedAnswer>> = const { RefCell::new(None) };
}

impl SharedAnswer {
    pub fn new(body: Vec<u8>) -> Self {
        Self {
            body,
            ..Self::default()
        }
    }

    /// The answer as text, written again only after an addon changed its JSON.
    pub fn body(&mut self) -> &[u8] {
        if core::mem::take(&mut self.is_body_old)
            && let Some(body) = self
                .json
                .as_ref()
                .and_then(|json| serde_json::to_vec(json).ok())
        {
            self.body = body;
        }

        &self.body
    }

    pub fn into_body(mut self) -> Vec<u8> {
        self.body();
        self.body
    }

    /// Whether `body` is the text a hook was shown, which a hook that returns its answer gives back.
    pub fn has_text(&self, body: &[u8]) -> bool {
        self.body == body
    }

    pub fn set_body(&mut self, body: Vec<u8>) {
        *self = Self::new(body);
    }

    fn json(&mut self) -> Option<&Value> {
        if !self.is_parsed {
            self.is_parsed = true;
            self.json = serde_json::from_slice(&self.body).ok();
        }

        self.json.as_ref()
    }

    /// Takes over what a hook made of `response.json`, which is on top of the stack.
    fn take_json(&mut self, lua: &mut Lua) -> bool {
        let Some(before) = self.json.as_ref() else {
            return false;
        };

        if lua.is_none_or_nil(-1) || crate::json::is_same(lua, -1, before, 0) {
            return false;
        }

        let Some(mut after) = lua.to_json(-1, 0) else {
            super::developer_log(
                "astral.net.intercept: response.json ignored, it holds a value JSON cannot hold",
            );
            return false;
        };

        crate::json::restore_shape(before, &mut after);
        self.json = Some(after);
        self.is_body_old = true;

        true
    }
}

/// Puts the body where the hook finds it: read on demand from the version on that has `json`.
pub fn push_parts(lua: &mut Lua, plugin: &Plugin, answer: &mut SharedAnswer) {
    if plugin.package.min_api_version >= ANSWER_JSON_API {
        lua.get_field(crate::api::REGISTRYINDEX, METATABLE);
        lua.set_metatable(-2);
    } else {
        lua.push_bytes(answer.body());
        lua.set_field(-2, "body");
    }
}

/// Runs a hook that may read `answer`, and gives back whether it succeeded.
pub fn while_asked(answer: &mut SharedAnswer, ask: impl FnOnce() -> bool) -> bool {
    answer.was_read = false;
    let before = ASKED.replace(Some(core::mem::take(answer)));
    let succeeded = ask();
    *answer = ASKED.replace(before).unwrap_or_default();

    succeeded
}

/// Takes over the changes a hook made to the JSON of the response table at `response`.
pub fn take_changes(lua: &mut Lua, response: c_int, answer: &mut SharedAnswer) -> bool {
    if !answer.was_read {
        return false;
    }

    let response = lua.absolute(response);
    lua.push_str("json");
    lua.raw_get(response);
    let changed = answer.take_json(lua);
    lua.pop(1);
    lua.push_nil();
    lua.set_field(response, "json");

    changed
}

pub fn json(lua: &mut Lua) -> Outcome {
    let mut asked = ASKED.take();
    let is_pushed = asked.as_mut().is_some_and(|asked| {
        asked.was_read = true;
        asked
            .json()
            .is_some_and(|json| lua.push_json_protected(json, 0))
    });
    ASKED.set(asked);

    if !is_pushed {
        lua.push_nil();
    }

    Ok(1)
}

pub fn body(lua: &mut Lua) -> Outcome {
    let body = ASKED.with_borrow_mut(|asked| asked.as_mut().map(|asked| asked.body().to_vec()));

    match body {
        Some(body) => lua.push_bytes(&body),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn register(lua: &mut Lua) -> Outcome {
    lua.check_type(1, crate::api::Type::Table)?;
    lua.push_value(1);
    lua.set_field(crate::api::REGISTRYINDEX, METATABLE);

    Ok(0)
}
