use core::ffi::c_int;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::api::Outcome;
use super::message_originals::{Fields, Original, Originals};
use super::platform_call::Call;
use super::{Plugin, drawn_messages, events};
use crate::api as lua;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

const MOST_LAYERS: usize = 8;
const MOST_AROUND: usize = 50;
const RESTORING: Duration = Duration::from_secs(10);
const LARGEST_UPDATE: usize = 1 << 20;
/// How long a redraw may take from here through Discord and back.
const ON_THE_WAY: Duration = Duration::from_secs(60);
const MOST_UPDATES_AT_ONCE: usize = 50;
const STAGE: &str = "messages.layer";
const REDRAWN: &str = "astral_layers";
const UPDATE: &str = "MESSAGE_UPDATE";

static SENT_AT: RwLock<Option<Instant>> = RwLock::new(None);

struct Redrawn {
    id: String,
    frame: String,
    is_drawn: bool,
}

pub struct Layer {
    id: u64,
    draw: c_int,
}

struct Composed {
    drawn: Fields,
    layered_by: BTreeSet<String>,
}

impl Composed {
    fn over(self, fields: Fields) -> Original {
        Original {
            fields,
            drawn: self.drawn,
            layered_by: self.layered_by,
        }
    }
}

static IN_USE: AtomicBool = AtomicBool::new(false);
static ORIGINALS: Mutex<Option<Originals>> = Mutex::new(None);
static UNUSED_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static GAVE_UP: AtomicBool = AtomicBool::new(false);

fn originals() -> MutexGuard<'static, Option<Originals>> {
    ORIGINALS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn in_use() -> bool {
    IN_USE.load(Ordering::Acquire)
}

pub fn reads_history() -> bool {
    in_use() || drawn_messages::any()
}

fn unused_since() -> MutexGuard<'static, Option<Instant>> {
    UNUSED_SINCE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps the originals for a moment after the last layer went, since Discord takes a while to
/// store the restored messages and a layer that comes right back must not start from drawn ones.
fn recount() {
    let used = super::plugins()
        .into_iter()
        .any(|plugin| !unsafe { &*plugin }.message_layers.is_empty());

    if used {
        *unused_since() = None;
    } else if in_use() {
        unused_since().get_or_insert_with(Instant::now);
    }
}

fn settle() {
    let is_over = unused_since().is_some_and(|since| since.elapsed() >= RESTORING);

    if is_over {
        reset();
    }
}

pub fn reset() {
    IN_USE.store(false, Ordering::Release);
    *unused_since() = None;
    *originals() = None;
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
    crate::json::restore_shape(&current, answer.as_mut()?);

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

fn open_channel() -> String {
    super::hooks::snowflake(crate::wire::ids::current_channel())
}

fn remember(id: &str, original: Original) {
    if !in_use() {
        return;
    }

    let gave_up = originals()
        .get_or_insert_default()
        .keep(id, original, &open_channel());

    if gave_up && !GAVE_UP.swap(true, Ordering::AcqRel) {
        crate::support::log::log(
            crate::support::log::WARNING,
            "messages",
            "Failed to keep every changed message: the oldest stay as addons drew them",
        );
    }
}

/// Keeps a message that Discord just got whole and draws the layers over it.
fn lay_over(message: &mut Value) -> Option<(String, bool)> {
    let fields = message.as_object_mut()?;
    let id = identifier_of(fields)?;
    let composed = compose(fields);
    let changed = !composed.drawn.is_empty();
    let original = fields.clone();
    fields.extend(composed.drawn.clone());
    remember(&id, composed.over(original));

    Some((id, changed))
}

/// The message as Discord has it and what is drawn over it now.
fn beneath(id: &str, channel: Option<&str>) -> Option<(Fields, Fields)> {
    if let Some(original) = originals().as_ref().and_then(|originals| originals.get(id)) {
        return Some((original.fields.clone(), original.drawn.clone()));
    }

    if drawn_messages::has(id) {
        return None;
    }

    let channel = channel
        .map(str::to_owned)
        .or_else(|| crate::discord::cache::message_channel(id))?;
    let stored = crate::discord::cache::raw_message(&channel, id)?;

    whole(stored, id, &channel).map(|fields| (fields, Fields::new()))
}

fn whole(stored: Value, id: &str, channel: &str) -> Option<Fields> {
    let Value::Object(mut fields) = stored else {
        return None;
    };

    fields.insert("id".to_owned(), json!(id));
    fields.insert("channel_id".to_owned(), json!(channel));

    fields.contains_key("author").then_some(fields)
}

/// Puts an edit into the original beneath and draws the layers again.
fn lay_over_edit(edit: &mut Value) -> bool {
    let Some(incoming) = edit.as_object_mut() else {
        return false;
    };

    let Some(id) = identifier_of(incoming) else {
        return false;
    };

    let channel = incoming.get("channel_id").and_then(Value::as_str);
    let known = beneath(&id, channel);
    let is_known = known.is_some();
    let (mut fields, before) = known.unwrap_or_default();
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

    let is_drawn = !composed.drawn.is_empty();

    if is_known || is_drawn {
        drawn_messages::note([(id.as_str(), is_drawn)]);
    }

    remember(&id, composed.over(fields));

    changed
}

/// Draws the layers over a gateway event. Tells whether it changed.
pub fn on_event(envelope: &mut Value) -> bool {
    if !in_use() {
        return false;
    }

    let _held = super::lock();
    settle();

    match envelope["t"].as_str() {
        Some("MESSAGE_CREATE") => {
            let laid = lay_over(&mut envelope["d"]);
            let changed = laid.as_ref().is_some_and(|(_, changed)| *changed);
            drawn_messages::note(laid.as_ref().map(|(id, changed)| (id.as_str(), *changed)));
            changed
        }
        Some(UPDATE) => lay_over_edit(&mut envelope["d"]),
        _ => false,
    }
}

/// Draws the layers over the messages of a loaded channel, a search or a list of pins, or gives nothing when none changed.
pub fn on_history(body: &[u8]) -> Option<Vec<u8>> {
    if !reads_history() {
        return None;
    }

    settle();
    let mut answer: Value = serde_json::from_slice(body).ok()?;
    let mut laid: Vec<(String, bool)> = Vec::new();
    super::message_lists::visit(&mut answer, &mut |message| laid.extend(lay_over(message)));
    drawn_messages::note(laid.iter().map(|(id, changed)| (id.as_str(), *changed)));
    let changed = laid.iter().any(|(_, changed)| *changed);

    changed.then(|| answer.to_string().into_bytes())
}

fn redraws_on_the_way() -> bool {
    SENT_AT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some_and(|sent| sent.elapsed() < ON_THE_WAY)
}

/// The event to pass on when it is one of astral's own redraws, without the mark it carries.
pub fn own_redraw(message: &[u8]) -> Option<String> {
    if message.len() > LARGEST_UPDATE
        || !redraws_on_the_way()
        || !crate::support::bytes::contains(message, REDRAWN.as_bytes())
    {
        return None;
    }

    let mut envelope: Value = serde_json::from_slice(message).ok()?;
    let mark = envelope.get_mut("d")?.as_object_mut()?.remove(REDRAWN)?;

    mark.as_bool()?.then(|| envelope.to_string())
}

fn redraw(id: &str) -> Option<Redrawn> {
    let (fields, before) = beneath(id, None)?;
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

    let is_drawn = !composed.drawn.is_empty();
    remember(id, composed.over(fields));

    if same {
        return None;
    }

    update.insert(REDRAWN.to_owned(), json!(true));
    let frame = json!({ "op": 0, "t": UPDATE, "s": null, "d": update }).to_string();

    (frame.len() <= LARGEST_UPDATE).then(|| Redrawn {
        id: id.to_owned(),
        frame,
        is_drawn,
    })
}

fn redraw_all(messages: &[String]) {
    let redrawn: Vec<Redrawn> = messages.iter().filter_map(|id| redraw(id)).collect();

    for some in redrawn.chunks(MOST_UPDATES_AT_ONCE) {
        let frames: Vec<&str> = some.iter().map(|message| message.frame.as_str()).collect();

        *SENT_AT.write().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());

        let is_sent = super::platform_flag(Call::DispatchGatewayMany {
            messages: &frames.join("\n"),
        });

        if is_sent {
            drawn_messages::note(
                some.iter()
                    .map(|message| (message.id.as_str(), message.is_drawn)),
            );
        }
    }
}

fn known(layered_by: Option<&str>) -> Vec<String> {
    let originals = originals();

    let Some(originals) = originals.as_ref() else {
        return Vec::new();
    };

    originals
        .ids()
        .filter(|id| {
            layered_by.is_none_or(|plugin| {
                originals
                    .get(id)
                    .is_some_and(|original| original.layered_by.contains(plugin))
            })
        })
        .cloned()
        .collect()
}

/// Starts from Discord's own copy of the messages in the open chat, near the ones it drew.
fn read_open_chat() {
    let open = crate::wire::ids::current_channel();
    let channel = open_channel();

    if channel.is_empty() {
        return;
    }

    let beside = |id: u64, older: bool| {
        crate::discord::cache::raw_messages_beside(&channel, &id.to_string(), older, MOST_AROUND)
    };

    let messages = match crate::wire::message_flow::seen(open) {
        Some((oldest, newest)) => {
            let mut messages = beside(newest.saturating_add(1), true);
            messages.extend(beside(oldest.saturating_sub(1), false));
            messages
        }
        None => beside(u64::MAX, true),
    };

    for message in messages {
        let Some(id) = message.as_object().and_then(identifier_of) else {
            continue;
        };

        let is_known = originals()
            .as_ref()
            .is_some_and(|originals| originals.get(&id).is_some());

        if is_known || drawn_messages::has(&id) {
            continue;
        }

        if let Some(fields) = whole(message, &id, &channel) {
            remember(
                &id,
                Original {
                    fields,
                    ..Original::default()
                },
            );
        }
    }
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

    settle();
    plugin.message_layers.push(Layer { id, draw });
    IN_USE.store(true, Ordering::Release);
    recount();
    read_open_chat();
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
