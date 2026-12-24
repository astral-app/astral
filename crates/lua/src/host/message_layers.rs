use core::ffi::c_int;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value, json};

use super::api::Outcome;
use super::platform_call::Call;
use super::{Plugin, events};
use crate::api as lua;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

const MOST_LAYERS: usize = 8;
const MOST_ORIGINALS: usize = 500;
const LARGEST_UPDATE: usize = 1 << 20;
const MOST_UPDATES_AT_ONCE: usize = 50;
const STAGE: &str = "messages.layer";
const REDRAWN: &str = "astral_layers";
const UPDATE: &str = "MESSAGE_UPDATE";

type Fields = Map<String, Value>;

/// A message as Discord has it, and the fields that layers drew over it.
#[derive(Default)]
struct Original {
    fields: Fields,
    drawn: Fields,
    layered_by: BTreeSet<String>,
}

#[derive(Default)]
struct Originals {
    messages: HashMap<String, Original>,
    order: VecDeque<String>,
}

pub struct Layer {
    id: u64,
    draw: c_int,
}

struct Composed {
    drawn: Fields,
    layered_by: BTreeSet<String>,
}

static IN_USE: AtomicBool = AtomicBool::new(false);
static ORIGINALS: Mutex<Option<Originals>> = Mutex::new(None);

fn originals() -> MutexGuard<'static, Option<Originals>> {
    ORIGINALS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn in_use() -> bool {
    IN_USE.load(Ordering::Acquire)
}

impl Originals {
    fn keep(&mut self, id: &str, original: Original) {
        if self.messages.insert(id.to_owned(), original).is_none() {
            self.order.push_back(id.to_owned());
        }

        if self.order.len() > MOST_ORIGINALS
            && let Some(oldest) = self.order.pop_front()
        {
            self.messages.remove(&oldest);
        }
    }
}

fn recount() {
    let used = super::plugins()
        .into_iter()
        .any(|plugin| !unsafe { &*plugin }.message_layers.is_empty());
    IN_USE.store(used, Ordering::Release);

    if !used {
        *originals() = None;
    }
}

fn blank_like(value: Option<&Value>) -> Value {
    match value {
        Some(Value::Array(_)) => json!([]),
        Some(Value::String(_)) => json!(""),
        _ => Value::Null,
    }
}

/// The value Discord shows for a field once the layers are drawn, or its original without them.
fn shown(field: &str, original: &Fields, drawn: &Fields, before: &Fields) -> Value {
    drawn
        .get(field)
        .or_else(|| original.get(field))
        .cloned()
        .unwrap_or_else(|| blank_like(before.get(field)))
}

fn draw(plugin: *mut Plugin, layer: u64, message: &Fields, channel: &Value) -> Option<Fields> {
    let _turn = events::plugin_turn(plugin)?;
    let reference = unsafe { &(*plugin).message_layers }
        .iter()
        .find(|registered| registered.id == layer)?
        .draw;
    let mut lua = Lua::of_plugin(unsafe { &*plugin })?;
    let top = lua.top();
    let current = Value::Object(message.clone());
    lua.push_reference(reference);

    if !lua.push_json_protected(&current, 0) {
        lua.set_top(top);
        events::skip_oversized_event(plugin, STAGE);
        return None;
    }

    lua.push_json_protected(&json!({ "channel_id": channel }), 0);

    if !super::call_or_stop(plugin, 2, 1, STAGE) {
        return None;
    }

    let mut answer = lua
        .is_table(-1)
        .then(|| lua.to_json(-1, 0))
        .flatten()
        .filter(Value::is_object);
    lua.set_top(top);
    crate::json::restore_nulls(&current, answer.as_mut()?);

    let Some(Value::Object(mut fields)) = answer else {
        return None;
    };

    for fixed in ["id", "channel_id"] {
        match message.get(fixed) {
            Some(value) => fields.insert(fixed.to_owned(), value.clone()),
            None => fields.remove(fixed),
        };
    }

    Some(fields)
}

/// Runs every layer over the original, in the order the plugins are listed. A partial message
/// only takes changes to the fields it has, since the others are unknown rather than empty.
fn compose(original: &Fields) -> Composed {
    let channel = original.get("channel_id").cloned().unwrap_or_default();
    let place = json!({ "channel_id": channel, "guild_id": original.get("guild_id") });
    let complete = original.contains_key("author");
    let mut message = original.clone();
    let mut layered_by = BTreeSet::new();

    for plugin in super::plugins() {
        let identifier = unsafe { (*plugin).identifier() }.to_owned();
        let layers: Vec<u64> = unsafe { &(*plugin).message_layers }
            .iter()
            .map(|layer| layer.id)
            .collect();

        if layers.is_empty() || !super::scopes::allows_payload(&identifier, &place) {
            continue;
        }

        for layer in layers {
            let Some(mut changed) = draw(plugin, layer, &message, &channel) else {
                continue;
            };

            changed.retain(|field, _| complete || original.contains_key(field));

            if changed != message {
                layered_by.insert(identifier.clone());
                message = changed;
            }
        }
    }

    let removed = original
        .iter()
        .filter(|(field, _)| !message.contains_key(*field))
        .map(|(field, value)| (field.clone(), blank_like(Some(value))))
        .collect::<Vec<_>>();
    message.extend(removed);
    message.retain(|field, value| original.get(field) != Some(value));

    Composed {
        drawn: message,
        layered_by,
    }
}

fn identifier_of(message: &Fields) -> Option<String> {
    message.get("id")?.as_str().map(str::to_owned)
}

/// Keeps a message that Discord just got whole and draws the layers over it.
fn lay_over(message: &mut Value) -> bool {
    let Some(fields) = message.as_object_mut() else {
        return false;
    };

    let Some(id) = identifier_of(fields) else {
        return false;
    };

    let composed = compose(fields);
    let changed = !composed.drawn.is_empty();
    let original = fields.clone();
    fields.extend(composed.drawn.clone());
    remember(&id, original, composed);

    changed
}

fn remember(id: &str, fields: Fields, composed: Composed) {
    if in_use() {
        originals().get_or_insert_default().keep(
            id,
            Original {
                fields,
                drawn: composed.drawn,
                layered_by: composed.layered_by,
            },
        );
    }
}

/// Puts an edit into the original beneath and draws the layers again.
fn lay_over_edit(edit: &mut Value) -> bool {
    let Some(incoming) = edit.as_object_mut() else {
        return false;
    };

    let Some(id) = identifier_of(incoming) else {
        return false;
    };

    let (mut fields, before) = originals()
        .as_ref()
        .and_then(|originals| originals.messages.get(&id))
        .map(|original| (original.fields.clone(), original.drawn.clone()))
        .unwrap_or_default();
    fields.extend(incoming.clone());
    let composed = compose(&fields);
    let received = incoming.clone();

    for field in before.keys().chain(composed.drawn.keys()) {
        incoming.insert(
            field.clone(),
            shown(field, &fields, &composed.drawn, &before),
        );
    }

    let changed = *incoming != received;
    remember(&id, fields, composed);

    changed
}

/// Draws the layers over a gateway event. Tells whether it changed.
pub fn on_event(envelope: &mut Value) -> bool {
    if !in_use() {
        return false;
    }

    let _held = super::lock();

    match envelope["t"].as_str() {
        Some("MESSAGE_CREATE") => lay_over(&mut envelope["d"]),
        Some(UPDATE) => lay_over_edit(&mut envelope["d"]),
        _ => false,
    }
}

/// Draws the layers over the messages of a loaded channel, or gives nothing when none changed.
pub fn on_history(body: &[u8]) -> Option<Vec<u8>> {
    if !in_use() {
        return None;
    }

    let mut messages: Vec<Value> = serde_json::from_slice(body).ok()?;
    let changed = messages
        .iter_mut()
        .fold(false, |changed, message| lay_over(message) || changed);

    changed.then(|| Value::Array(messages).to_string().into_bytes())
}

/// The event to pass on when it is one of astral's own redraws, without the mark it carries.
pub fn own_redraw(message: &[u8]) -> Option<String> {
    if !crate::support::bytes::contains(message, REDRAWN.as_bytes()) {
        return None;
    }

    let mut envelope: Value = serde_json::from_slice(message).ok()?;
    let mark = envelope.get_mut("d")?.as_object_mut()?.remove(REDRAWN)?;

    mark.as_bool()?.then(|| envelope.to_string())
}

fn redraw(id: &str) -> Option<String> {
    let (fields, before) = {
        let originals = originals();
        let original = originals.as_ref()?.messages.get(id)?;
        (original.fields.clone(), original.drawn.clone())
    };

    let composed = compose(&fields);
    let nothing = Fields::new();
    let touched: BTreeSet<&String> = before.keys().chain(composed.drawn.keys()).collect();
    let mut update: Fields = touched
        .into_iter()
        .map(|field| {
            (
                field.clone(),
                shown(field, &fields, &composed.drawn, &before),
            )
        })
        .filter(|(field, value)| shown(field, &fields, &before, &nothing) != *value)
        .collect();
    let same = update.is_empty();

    for field in ["id", "channel_id", "guild_id"] {
        if let Some(value) = fields.get(field) {
            update.insert(field.to_owned(), value.clone());
        }
    }

    remember(id, fields, composed);

    if same {
        return None;
    }

    update.insert(REDRAWN.to_owned(), json!(true));
    let frame = json!({ "op": 0, "t": UPDATE, "s": null, "d": update }).to_string();

    (frame.len() <= LARGEST_UPDATE).then_some(frame)
}

fn redraw_all(messages: &[String]) {
    let frames: Vec<String> = messages.iter().filter_map(|id| redraw(id)).collect();

    for frames in frames.chunks(MOST_UPDATES_AT_ONCE) {
        super::platform_flag(Call::DispatchGatewayMany {
            messages: &frames.join("\n"),
        });
    }
}

fn known(layered_by: Option<&str>) -> Vec<String> {
    let originals = originals();

    let Some(originals) = originals.as_ref() else {
        return Vec::new();
    };

    originals
        .order
        .iter()
        .filter(|id| {
            layered_by.is_none_or(|plugin| {
                originals
                    .messages
                    .get(*id)
                    .is_some_and(|original| original.layered_by.contains(plugin))
            })
        })
        .cloned()
        .collect()
}

/// Takes a stopping plugin's layers off every message they are on.
pub(crate) fn release(plugin: *mut Plugin) {
    let layers = core::mem::take(&mut unsafe { &mut *plugin }.message_layers);

    if layers.is_empty() {
        return;
    }

    if let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) {
        for layer in layers {
            lua.release(layer.draw);
        }
    }

    redraw_all(&known(Some(unsafe { (*plugin).identifier() })));
    recount();
}

pub fn add(lua: &mut Lua) -> Outcome {
    for permission in [
        Capability::EventsGateway,
        Capability::NetDiscord,
        Capability::MessagesLocal,
    ] {
        lua.require_permission(permission)?;
    }

    lua.check_type(1, lua::Type::Function)?;
    let id = super::next_request();
    let draw = lua.reference_at(1);
    let plugin = unsafe { &mut *super::plugin_of(lua) };

    if plugin.message_layers.len() >= MOST_LAYERS {
        lua.release(draw);
        return Err(format!(
            "astral.messages.layer: at most {MOST_LAYERS} layers per plugin"
        ));
    }

    plugin.message_layers.push(Layer { id, draw });
    IN_USE.store(true, Ordering::Release);
    lua.push_integer(id as i64);

    Ok(1)
}

pub fn remove(lua: &mut Lua) -> Outcome {
    let id = lua.check_integer(1)? as u64;
    let plugin = unsafe { &mut *super::plugin_of(lua) };

    let Some(position) = plugin
        .message_layers
        .iter()
        .position(|layer| layer.id == id)
    else {
        return Ok(0);
    };

    let layer = plugin.message_layers.remove(position);
    let messages = known(Some(plugin.identifier()));
    lua.release(layer.draw);
    redraw_all(&messages);
    recount();

    Ok(0)
}

pub fn redraw_messages(lua: &mut Lua) -> Outcome {
    let messages = match lua.to_json(1, 0) {
        Some(Value::String(id)) => vec![id],
        Some(Value::Array(ids)) => ids
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(Value::Object(fields)) if fields.is_empty() => Vec::new(),
        None | Some(Value::Null) => known(None),
        _ => return Err("astral.messages.layer: redraw takes message IDs".into()),
    };

    redraw_all(&messages);

    Ok(0)
}
