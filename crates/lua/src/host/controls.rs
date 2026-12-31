use core::ffi::c_int;

use serde_json::{Map, Value, json};

use super::Plugin;
use super::api::Outcome;
use super::http::COMMAND_APPLICATION;
use super::registrations::{self, Registration};
use crate::api::Type;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

use crate::support::interactions::{
    BUILT, CONTROL, EPHEMERAL, FORM, complete, each_part, form_fields, is_built,
};

const MOST_HANDLERS: usize = 64;
const BUTTON: u64 = 2;
const OWNER_END: char = '/';
const NAME_END: char = ':';
const STAGE: &str = "control";

/// The function that hears about the controls and forms with one name.
pub struct Handler {
    pub name: String,
    pub reference: c_int,
}

/// What an addon wants to happen after someone used one of its controls.
pub enum Answer {
    Nothing,
    Message(Value),
    Edit(Value),
    Form(Value),
}

/// A control or form of an addon that someone used.
pub struct Use {
    owner: String,
    event: Value,
}

fn owned(owner: &str, identifier: &str) -> String {
    let start = format!("{owner}{OWNER_END}");

    if identifier.starts_with(&start) {
        identifier.to_owned()
    } else {
        start + identifier
    }
}

fn claim(owner: &str, holder: &mut Value) {
    if let Some(identifier) = holder["custom_id"].as_str() {
        holder["custom_id"] = json!(owned(owner, identifier));
    }
}

fn parts_of(holder: &mut Value) -> Option<&mut Vec<Value>> {
    holder
        .get_mut("components")
        .and_then(Value::as_array_mut)
        .filter(|parts| !parts.is_empty())
}

/// Marks the controls of a message as astral's and as this addon's, so that a press comes back.
/// `flags` are those the message has already.
pub fn claim_message(owner: &str, message: &mut Value, flags: u64) {
    if message["components"] == json!({}) {
        message["components"] = json!([]);
    }

    let Some(parts) = parts_of(message) else {
        return;
    };

    each_part(parts, &mut |part| claim(owner, part));
    complete(parts);
    let is_built = is_built(parts);
    message["application_id"] = json!(COMMAND_APPLICATION);

    if is_built {
        let flags = message["flags"].as_u64().unwrap_or(flags);
        message["flags"] = json!(flags | BUILT);
    }
}

/// Makes `fields` a change of a message, keeping the flags Discord knows it by.
pub fn claim_edit(owner: &str, channel: &str, message: &str, fields: &mut Value) {
    let flags = crate::discord::cache::message(channel, message)
        .and_then(|known| known["flags"].as_u64())
        .unwrap_or(EPHEMERAL);
    fields["id"] = json!(message);
    claim_message(owner, fields, flags);
}

fn claimed_form(owner: &str, form: &Value) -> Option<Value> {
    let mut form = form.clone();
    form["custom_id"] = json!(owned(owner, form["id"].as_str()?));
    complete(parts_of(&mut form)?);

    Some(form)
}

fn described(payload: &Value) -> Option<(String, Value)> {
    let data = &payload["data"];
    let (owner, identifier) = data["custom_id"].as_str()?.split_once(OWNER_END)?;
    let (name, argument) = identifier
        .split_once(NAME_END)
        .map_or((identifier, None), |(name, argument)| {
            (name, Some(argument))
        });

    let mut event = json!({ "id": identifier, "name": name });

    let mut keep = |field: &str, value: &Value| {
        if !value.is_null() {
            event[field] = value.clone();
        }
    };

    keep("argument", &json!(argument));
    keep("channel_id", &payload["channel_id"]);
    keep("guild_id", &payload["guild_id"]);
    keep("message_id", &payload["message_id"]);

    let kind = match (payload["type"].as_u64()?, data["component_type"].as_u64()) {
        (FORM, _) => {
            let fields: Map<String, Value> = form_fields(&data["components"]).into_iter().collect();
            keep("fields", &Value::Object(fields));
            "form"
        }
        (CONTROL, Some(BUTTON)) => "button",
        (CONTROL, _) => {
            keep("values", &data["values"]);
            "menu"
        }
        _ => return None,
    };

    keep("kind", &json!(kind));

    Some((owner.to_owned(), event))
}

/// Reads the control or form an interaction is about.
pub fn used(payload: &Value) -> Option<Use> {
    described(payload).map(|(owner, event)| Use { owner, event })
}

fn text_or_message(value: &Value) -> Option<Value> {
    match value {
        Value::String(text) => Some(json!({ "content": text })),
        Value::Object(_) => Some(value.clone()),
        _ => None,
    }
}

fn read_answer(owner: &str, returned: &Value) -> Result<Answer, String> {
    if returned.is_null() {
        return Ok(Answer::Nothing);
    }

    if !returned["form"].is_null() {
        return claimed_form(owner, &returned["form"])
            .map(Answer::Form)
            .ok_or_else(|| "form needs an id and components".to_owned());
    }

    if !returned["edit"].is_null() {
        return text_or_message(&returned["edit"])
            .map(Answer::Edit)
            .ok_or_else(|| "edit takes text or a message table".to_owned());
    }

    let mut message = text_or_message(returned)
        .ok_or_else(|| "return text, a message table or nothing".to_owned())?;
    claim_message(owner, &mut message, EPHEMERAL);

    Ok(Answer::Message(message))
}

impl Use {
    pub fn owner(&self) -> &str {
        &self.owner
    }

    fn handler(&self) -> Option<(*mut Plugin, c_int)> {
        let plugin = super::find(&self.owner)?;
        let known = unsafe { &*plugin };
        let handler = known
            .control_handlers
            .iter()
            .rev()
            .find(|handler| self.event["name"] == handler.name.as_str())
            .filter(|_| known.running())?;

        Some((plugin, handler.reference))
    }

    /// Lets the addon react, and gives nothing when it could not.
    pub fn answer(&self) -> Option<Answer> {
        let (plugin, reference) = self.handler()?;
        let mut lua = Lua::of_plugin(unsafe { &*plugin })?;
        let top = lua.top();
        lua.push_reference(reference);
        lua.push_json(&self.event, 0);

        if !super::boundary::call(plugin, reference, 1, 1, STAGE) {
            lua.set_top(top);
            super::callback_failed(plugin);
            return None;
        }

        let returned = if lua.is_none_or_nil(-1) {
            Some(Value::Null)
        } else {
            lua.to_json(-1, 0)
        };

        lua.set_top(top);
        let answer = returned
            .ok_or_else(|| "return only JSON-compatible values".to_owned())
            .and_then(|returned| read_answer(&self.owner, &returned));

        answer
            .map_err(|problem| {
                super::developer_log(&format!(
                    "{}: astral.messages.on_control('{}'): {problem}",
                    self.owner,
                    self.event["name"].as_str().unwrap_or_default()
                ));
            })
            .ok()
    }
}

pub fn register(lua: &mut Lua) -> Outcome {
    const FUNCTION: &str = "astral.messages.on_control";
    lua.require_declared(Capability::MessagesLocal)?;
    let name = lua.check_text(1)?;
    lua.check_type(2, Type::Function)?;

    if name.is_empty() || name.contains(NAME_END) {
        return Err(format!(
            "{FUNCTION}: a name is the part of a custom_id before its first colon"
        ));
    }

    let plugin = unsafe { &mut *super::plugin_of(lua) };

    if plugin.control_handlers.len() >= MOST_HANDLERS {
        return Err(format!("{FUNCTION}: at most {MOST_HANDLERS} per plugin"));
    }

    let reference = lua.reference_at(2);
    plugin.control_handlers.push(Handler { name, reference });

    registrations::keep(lua, plugin, Registration::Control(reference))
}
