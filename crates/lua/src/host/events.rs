use astral_pluto_vm::marks::{self, Marks};

use crate::discord::identity;
use crate::enums::Event;
use crate::plugins::capability::Capability;
use core::ffi::c_int;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;
use crate::host::sent_frames::{self, Senders};
use crate::host::{self as host, Plugin, large_ready, started};
use crate::runtime::runtime;

const UTF8_CONTINUATION_MASK: u8 = 0xc0;
const UTF8_CONTINUATION: u8 = 0x80;

const fn is_utf8_continuation(byte: u8) -> bool {
    byte & UTF8_CONTINUATION_MASK == UTF8_CONTINUATION
}

pub use crate::wire::ids::{last_press, remember_press};

fn is_snowflake(value: &str) -> bool {
    (15..=20).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn subscriptions(
    plugin: *mut Plugin,
    wants: impl Fn(&crate::host::EventCallback) -> bool,
) -> Vec<u64> {
    unsafe { &*plugin }
        .event_callbacks
        .iter()
        .filter(|(_, callback)| wants(callback))
        .map(|(id, _)| *id)
        .collect()
}

fn reference_of(plugin: *mut Plugin, subscription: u64) -> Option<c_int> {
    let plugin = unsafe { &*plugin };

    if !plugin.running() {
        return None;
    }

    plugin
        .event_callbacks
        .get(&subscription)
        .map(|callback| callback.reference)
}

pub fn pick_expression(identifier: &str) -> bool {
    if identifier.starts_with(crate::wire::identifiers::STICKER_BUTTON_PREFIX) {
        remember_press(identifier);
        return false;
    }

    if let Some(sticker) = identifier
        .strip_prefix("expression.sticker:")
        .filter(|sticker| is_snowflake(sticker))
    {
        return pick_expression_value(Event::StickerPick, "sticker_id", sticker);
    }

    if let Some(emoji) = identifier.strip_prefix("expression.emoji:") {
        return pick_emoji(emoji);
    }

    crate::wire::insert::gif_pick_url(identifier)
        .is_some_and(|url| pick_expression_value(Event::GifPick, "url", &url))
}

fn unicode_emoji(codepoints: &str) -> Option<String> {
    codepoints
        .split(['-', '_'])
        .map(|codepoint| {
            u32::from_str_radix(codepoint, 16)
                .ok()
                .and_then(char::from_u32)
        })
        .collect()
}

fn pick_emoji(emoji: &str) -> bool {
    if let Some(id) = emoji.strip_prefix("custom:").filter(|id| is_snowflake(id)) {
        return pick_expression_value(Event::EmojiPick, "emoji_id", id);
    }

    emoji
        .strip_prefix("unicode:")
        .and_then(unicode_emoji)
        .is_some_and(|text| pick_expression_value(Event::EmojiPick, "emoji", &text))
}

pub fn receive_share(share: &Value) -> bool {
    ask(Event::ShareReceive, share, |_| true)
}

pub fn open_link(url: &str) -> bool {
    ask(Event::LinkOpen, &json!({ "url": url }), |_| true)
}

pub fn press_message(event: Event, channel: u64, message: u64) -> bool {
    let channel = channel.to_string();
    let payload = json!({
        "channel_id": channel,
        "message_id": message.to_string(),
        "guild_id": super::hooks::guild_of(&channel),
    });

    ask(event, &payload, |plugin| {
        super::scopes::allows_payload(plugin.identifier(), &payload)
    })
}

/// Asks each listening plugin in turn; the first one that returns true has handled the event.
fn ask(event: Event, payload: &Value, wants: impl Fn(&Plugin) -> bool) -> bool {
    if !host::listening(event) {
        return false;
    }

    let _marks = event_marks(event);

    for plugin in listeners(event) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        if !wants(unsafe { &*plugin }) {
            continue;
        }

        for subscription in subscriptions(plugin, |callback| callback.event == event) {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.push_json(payload, 0);

            if !host::call_or_stop(plugin, 1, 1, event.value()) {
                continue;
            }

            let handled = lua.is_true(-1);
            lua.pop(1);

            if handled {
                return true;
            }
        }
    }

    false
}

pub struct ViewTarget<'a> {
    pub node: i32,
    pub identifier: &'a str,
    pub kind: &'a str,
}

pub fn view_event(target: &ViewTarget, event: &str, payload: &Value, shortened: bool) -> bool {
    let listens = |entry: &host::NodePatch| {
        entry
            .event
            .as_ref()
            .is_some_and(|wanted| wanted.name == event)
            && entry.covers(target.identifier, target.kind)
    };

    let channel = crate::wire::ids::current_channel();
    let message = crate::wire::patch::message_of_identifier(target.identifier.as_bytes());

    for plugin in having(|plugin| plugin.node_patches.iter().any(listens)) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        if !super::scopes::allows_channel(unsafe { (*plugin).identifier() }, channel) {
            continue;
        }

        let listeners: Vec<(usize, c_int)> = unsafe { &*plugin }
            .node_patches
            .iter()
            .filter(|entry| listens(entry))
            .map(|entry| (entry.prefix.len(), entry.reference))
            .collect();

        for (prefix, reference) in listeners {
            let is_registered = unsafe { &*plugin }
                .node_patches
                .iter()
                .any(|entry| entry.event.is_some() && entry.reference == reference);

            if !is_registered || unsafe { !(*plugin).running() } {
                continue;
            }

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            let facts = json!({
                "id": target.identifier,
                "key": target.identifier.get(prefix..).unwrap_or_default(),
                "type": target.kind,
                "node": target.node,
                "message_id": (message != 0).then(|| message.to_string()),
                "channel_id": (channel != 0).then(|| channel.to_string()),
                "shortened": shortened.then_some(true),
            });
            lua.push_reference(reference);
            lua.push_json(&facts, 0);
            lua.push_json(payload, 0);

            if !host::call_or_stop(plugin, 2, 1, "view event") {
                break;
            }

            let is_claimed = lua.is_true(-1);
            lua.pop(1);

            if is_claimed {
                return true;
            }
        }
    }

    false
}

fn pick_expression_value(event: Event, field: &str, value: &str) -> bool {
    let channel = crate::wire::ids::current_channel();

    if channel == 0 {
        return false;
    }

    let channel = channel.to_string();

    if !host::listening(event) {
        return false;
    }

    let _marks = event_marks(event);

    for plugin in listeners(event) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == event) {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 2);
            lua.set_text("channel_id", &channel);
            lua.set_text(field, value);

            if !host::call_or_stop(plugin, 1, 1, event.value()) {
                return true;
            }

            let handled = lua.is_true(-1);
            lua.pop(1);

            if handled {
                return true;
            }
        }
    }

    false
}

fn listeners(event: Event) -> Vec<*mut Plugin> {
    if !host::listening(event) {
        return Vec::new();
    }

    let _held = host::lock();

    host::listening_plugins(event)
}

/// The running plugins that `wants` picks, read in one short hold of the host lock.
pub(super) fn having(wants: impl Fn(&Plugin) -> bool) -> Vec<*mut Plugin> {
    let _held = host::lock();

    host::plugins()
        .into_iter()
        .filter(|plugin| {
            let plugin = unsafe { &**plugin };
            plugin.running() && wants(plugin)
        })
        .collect()
}

/// Marks what plugins are told about an event, so it is known where that text goes.
fn event_marks(event: Event) -> marks::Scope {
    marks::Scope::with(super::ui::event_permission(event).marks())
}

/// Takes the host lock for one plugin's turn, so a slow plugin no longer holds it for every plugin after it.
#[track_caller]
pub(super) fn plugin_turn(plugin: *mut Plugin) -> Option<host::Held> {
    let held = host::lock();
    let present = host::plugins().contains(&plugin) && unsafe { (*plugin).running() };

    present.then_some(held)
}

fn plugin_lua(plugin: *mut Plugin) -> Option<Lua> {
    Lua::of_plugin(unsafe { &*plugin })
}

pub struct MessageFacts {
    pub message_id: String,
    pub channel_id: String,
    pub author_id: String,
    pub referenced_author_id: String,
    pub guild_id: String,
    pub content: String,
    pub from_me: bool,
    pub direct: bool,
    pub open: bool,
    pub sender: Option<Senders>,
}

fn set_sender(lua: &mut Lua, sender: Option<&Senders>) {
    if let Some(sender) = sender {
        lua.set_text("sender", sender.newest());
    }
}

fn filter_message(facts: &MessageFacts, edited: bool) -> bool {
    if !host::listening(Event::MessageFilter) {
        return false;
    }

    let content = crate::shared_text::SharedText::new(&facts.content);

    let _marks = event_marks(Event::MessageFilter);

    for plugin in listeners(Event::MessageFilter) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        if !super::scopes::allows(
            unsafe { (*plugin).identifier() },
            Some(facts.guild_id.as_str()).filter(|guild| !guild.is_empty()),
            Some(facts.channel_id.as_str()),
        ) {
            continue;
        }

        for subscription in subscriptions(plugin, |callback| callback.event == Event::MessageFilter)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 9);
            lua.set_text("message_id", &facts.message_id);
            lua.set_text("channel_id", &facts.channel_id);
            lua.set_text("author_id", &facts.author_id);
            lua.set_flag("edited", edited);
            lua.set_text("referenced_author_id", &facts.referenced_author_id);
            content.push(&mut lua);
            lua.set_field(-2, "content");
            lua.set_flag("from_me", facts.from_me);
            lua.set_flag("direct", facts.direct);
            lua.set_flag("open", facts.open);
            set_sender(&mut lua, facts.sender.as_ref());

            if !started::call_or_stop(
                plugin,
                started::answering(facts.sender.as_ref()).as_ref(),
                1,
                1,
                Event::MessageFilter.value(),
            ) {
                break;
            }

            let filtered = lua.is_true(-1);
            lua.pop(1);

            if filtered {
                return true;
            }
        }
    }

    false
}

#[derive(Default)]
struct Mentions {
    user: bool,
    everyone: bool,
    role: bool,
}

fn mentions_my_role(data: &Value, guild: &str, current_user: &str) -> bool {
    let Some(roles) = data
        .get("mention_roles")
        .and_then(Value::as_array)
        .filter(|roles| !roles.is_empty())
    else {
        return false;
    };

    if guild.is_empty() {
        return false;
    }

    let Some(member) = crate::discord::cache::member(guild, current_user) else {
        return false;
    };

    let Some(mine) = member.get("roles").and_then(Value::as_array) else {
        return false;
    };

    roles
        .iter()
        .any(|role| role.is_string() && mine.contains(role))
}

pub fn subscribed(event: Event) -> bool {
    if !host::listening(event) {
        return false;
    }

    let _held = host::lock();

    host::any_listening(event, Plugin::running)
}

pub fn emit_messages_ahead(channel_id: &str, older: bool, messages: &[Value]) {
    let payload = serde_json::json!({
        "channel_id": channel_id,
        "older": older,
        "messages": messages,
    });

    let _marks = event_marks(Event::MessagesAhead);

    for plugin in listeners(Event::MessagesAhead) {
        let Some(_turn) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == Event::MessagesAhead)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.push_json(&payload, 0);

            if !host::call_or_stop(plugin, 1, 0, Event::MessagesAhead.value()) {
                break;
            }
        }
    }
}

pub fn emit_payload(event: Event, payload: &Value) {
    let _marks = event_marks(event);

    for plugin in listeners(event) {
        if !super::scopes::allows_payload(unsafe { (*plugin).identifier() }, payload) {
            continue;
        }

        let Some(_turn) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == event) {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.push_json(payload, 0);

            if !host::call_or_stop(plugin, 1, 0, event.value()) {
                break;
            }
        }
    }
}

pub fn emit_composer_change(channel_id: &str, text: &str) {
    let mut payload = serde_json::json!({ "channel_id": channel_id, "text": text });

    if let Some(guild) = crate::host::hooks::guild_of(channel_id) {
        payload["guild_id"] = guild.into();
    }

    let _marks = event_marks(Event::ComposerChange);

    for plugin in listeners(Event::ComposerChange) {
        if !super::scopes::allows_payload(unsafe { (*plugin).identifier() }, &payload) {
            continue;
        }

        let Some(_turn) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in
            subscriptions(plugin, |callback| callback.event == Event::ComposerChange)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.push_json(&payload, 0);

            if !host::call_or_stop(plugin, 1, 0, Event::ComposerChange.value()) {
                break;
            }
        }
    }
}

fn emit_message_create(facts: &MessageFacts, mentions: &Mentions) {
    let _marks = event_marks(Event::MessageCreate);

    for plugin in listeners(Event::MessageCreate) {
        if !super::scopes::allows(
            unsafe { (*plugin).identifier() },
            Some(facts.guild_id.as_str()).filter(|guild| !guild.is_empty()),
            Some(facts.channel_id.as_str()),
        ) {
            continue;
        }

        let Some(_turn) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == Event::MessageCreate)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 10);
            lua.set_text("message_id", &facts.message_id);
            lua.set_optional("guild_id", &facts.guild_id);
            lua.set_flag("everyone", mentions.everyone);
            lua.set_flag("role_mentioned", mentions.role);
            lua.set_text("channel_id", &facts.channel_id);
            lua.set_text("author_id", &facts.author_id);
            lua.set_flag("from_me", facts.from_me);
            lua.set_flag("mentioned", mentions.user);
            lua.set_flag("direct", facts.direct);
            lua.set_flag("open", facts.open);
            set_sender(&mut lua, facts.sender.as_ref());

            if !started::call_or_stop(
                plugin,
                started::answering(facts.sender.as_ref()).as_ref(),
                1,
                0,
                Event::MessageCreate.value(),
            ) {
                break;
            }
        }
    }
}

#[derive(PartialEq)]
enum Verdict {
    Keep,
    Changed,
    Drop,
}

const LAZY_PAYLOAD_BYTES: usize = 64 * 1024;

const NEW_LOGIN: &str = "auth_token";

fn handed_over(kind: &str, data: &str) -> Option<String> {
    if data.len() <= LAZY_PAYLOAD_BYTES || !data.starts_with('{') {
        return None;
    }

    Some(if large_ready::is_too_long(kind, data) {
        large_ready::shorten(data)
    } else {
        data.to_owned()
    })
}

fn raw_data(kind: &str, message: &[u8]) -> Option<String> {
    let data = sonic_rs::get(message, ["d"]).ok()?;

    handed_over(kind, data.as_raw_str())
}

fn push_lazy(lua: &mut Lua, raw: &str) -> bool {
    if lua.get_field(lua::REGISTRYINDEX, crate::json::LAZY_NEW) != lua::Type::Function {
        lua.pop(1);
        return false;
    }

    lua.push_bytes(raw.as_bytes());
    host::text_origins::label_text(lua);

    if !lua.pcall(1, 1) {
        lua.pop(1);
        return false;
    }

    true
}

fn push_event_data(lua: &mut Lua, raw: Option<&str>, data: &Value) -> bool {
    if let Some(raw) = raw
        && push_lazy(lua, raw)
    {
        return true;
    }

    lua.push_json_protected(data, 0)
}

/// Runs the addons without the new login that Discord's first message can bring.
fn run_gateway_subscribers(
    envelope: &mut Value,
    message: &[u8],
    sender: Option<&Senders>,
) -> Verdict {
    let login = envelope["d"]
        .as_object_mut()
        .filter(|data| data.get(NEW_LOGIN).is_some_and(Value::is_string))
        .and_then(|data| data.shift_remove(NEW_LOGIN));

    let Some(login) = login else {
        return ask_gateway_subscribers(envelope, sender, |kind| raw_data(kind, message));
    };

    let shown = envelope["d"].to_string();
    let verdict = ask_gateway_subscribers(envelope, sender, |kind| handed_over(kind, &shown));

    if let Some(data) = envelope["d"].as_object_mut() {
        data.insert(NEW_LOGIN.to_owned(), login);
    }

    verdict
}

fn ask_gateway_subscribers(
    envelope: &mut Value,
    sender: Option<&Senders>,
    raw_of: impl FnOnce(&str) -> Option<String>,
) -> Verdict {
    let Some(kind) = envelope.get("t").and_then(Value::as_str).map(str::to_owned) else {
        return Verdict::Keep;
    };

    let mut verdict = Verdict::Keep;
    let mut raw = raw_of(&kind);

    let data = json!({
        "channel_id": envelope["d"]["channel_id"],
        "guild_id": envelope["d"]["guild_id"],
    });

    let _marks = event_marks(Event::Gateway);
    let started = started::answering(sender);

    for plugin in listeners(Event::Gateway) {
        if !super::scopes::allows_payload(unsafe { (*plugin).identifier() }, &data) {
            continue;
        }

        let Some(_turn) = plugin_turn(plugin) else {
            continue;
        };

        let wanted = subscriptions(plugin, |callback| {
            callback.event == Event::Gateway
                && (callback.types.is_empty() || callback.types.contains(&kind))
                && !(callback.checked && breaks_promise(plugin, &kind, &envelope["d"]))
        });

        for subscription in wanted {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            let top = lua.top();
            host::text_origins::comes_from(host::text_origins::EVENT, || kind.clone());
            lua.push_reference(reference);
            lua.create_table(0, 4);
            lua.set_text("type", &kind);
            set_sender(&mut lua, sender);

            if let Some(sequence) = envelope.get("s").and_then(Value::as_i64) {
                lua.push_integer(sequence);
                lua.set_field(-2, "seq");
            }

            if !push_event_data(
                &mut lua,
                raw.as_deref(),
                envelope.get("d").unwrap_or(&Value::Null),
            ) {
                lua.set_top(top);
                skip_oversized_event(plugin, &kind);
                continue;
            }

            lua.set_field(-2, "data");

            if !started::call_or_stop(plugin, started.as_ref(), 1, 1, Event::Gateway.value()) {
                break;
            }

            note_dispatch(plugin, &lua, &kind);

            if lua.kind(-1) == lua::Type::Boolean && !lua.to_bool(-1) {
                lua.pop(1);
                envelope["t"] = json!(FILTERED_EVENT);
                return Verdict::Drop;
            }

            if lua.is_table(-1)
                && let Some(mut replaced) = lua.to_json(-1, 0)
            {
                large_ready::keep_left_out(&envelope["d"], &mut replaced);
                crate::json::restore_shape(&envelope["d"], &mut replaced);
                raw = handed_over(&kind, &replaced.to_string());
                envelope["d"] = replaced;
                verdict = Verdict::Changed;
            }

            lua.pop(1);
        }
    }

    verdict
}

fn breaks_promise(plugin: *mut Plugin, kind: &str, data: &Value) -> bool {
    let Some(problem) = super::gateway_events::broken_promise(kind, data) else {
        return false;
    };

    super::gateway_events::report(unsafe { (*plugin).identifier() }, kind, problem);

    true
}

fn note_dispatch(plugin: *mut Plugin, lua: &Lua, kind: &str) {
    let plugin = unsafe { &*plugin };

    if plugin.signed || !host::activity::recording() {
        return;
    }

    let outcome = if lua.kind(-1) == lua::Type::Boolean && !lua.to_bool(-1) {
        "dropped"
    } else if lua.is_table(-1) {
        "replaced"
    } else {
        "kept"
    };

    host::activity::answered(plugin.identifier(), kind, outcome);
}

pub(super) fn skip_oversized_event(plugin: *mut Plugin, kind: &str) {
    let identifier = unsafe { (*plugin).identifier() };
    crate::support::log::log(
        crate::support::log::WARNING,
        "plugin",
        &format!(
            "Failed to pass gateway event {kind} to plugin {identifier}: it does not fit in the plugin's memory"
        ),
    );
}

const GATEWAY_FED_EVENTS: u64 = host::event_bit(Event::Gateway)
    | host::event_bit(Event::MessageCreate)
    | host::event_bit(Event::MessageFilter);

pub fn needs_gateway_events() -> bool {
    let _held = host::lock();

    reads_gateway()
}

/// Like `needs_gateway_events`, but answers yes instead of waiting while other addon code runs.
pub fn may_need_gateway_events() -> bool {
    host::try_lock().is_none_or(|_held| reads_gateway())
}

/// Whether an addon reads what a voice call's gateway sends, or may, while other addon code runs.
pub fn may_need_voice_events() -> bool {
    host::try_lock().is_none_or(|_held| {
        host::plugins().into_iter().any(|plugin| {
            let plugin = unsafe { &*plugin };
            plugin.running()
                && (plugin.event_mask & host::event_bit(Event::VoiceGatewayReceive) != 0
                    || plugin.permissions.contains(&Capability::DiscordVoice))
        })
    })
}

fn reads_gateway() -> bool {
    super::http::has_commands()
        || crate::discord::settings_override::active()
        || super::live::is_followed()
        || host::plugins().into_iter().any(|plugin| {
            let plugin = unsafe { &*plugin };
            plugin.running()
                && (plugin.event_mask & GATEWAY_FED_EVENTS != 0
                    || plugin.permissions.contains(&Capability::MessagesLocal)
                    || plugin.permissions.contains(&Capability::DiscordVoice))
        })
}

fn known_gateway_events(envelope: &mut Value, sender: Option<&Senders>) -> Option<String> {
    let kind = envelope.get("t").and_then(Value::as_str)?.to_owned();
    let data = envelope.get("d").filter(|data| data.is_object())?;

    if kind == "READY" {
        note_ready_user(data.get("user")?);
        return None;
    }

    let edited = kind == "MESSAGE_UPDATE";

    if kind != "MESSAGE_CREATE" && !edited {
        return None;
    }

    let channel_id = data.get("channel_id").and_then(Value::as_str)?.to_owned();
    let author_id = data
        .get("author")
        .filter(|author| author.is_object())?
        .get("id")
        .and_then(Value::as_str)?
        .to_owned();

    if !is_snowflake(&channel_id) || !is_snowflake(&author_id) {
        return None;
    }

    let message_id = data
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| is_snowflake(id))
        .unwrap_or_default()
        .to_owned();
    let content = data
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let current_user = {
        let _held = host::lock();
        host::host().current_user_id.clone()
    };

    let referenced_author_id = data
        .get("referenced_message")
        .and_then(|message| message.get("author"))
        .and_then(|author| author.get("id"))
        .and_then(Value::as_str)
        .filter(|id| is_snowflake(id))
        .unwrap_or_default()
        .to_owned();
    let mut mentions = Mentions::default();

    if !current_user.is_empty() {
        mentions.user = data
            .get("mentions")
            .and_then(Value::as_array)
            .is_some_and(|list| {
                list.iter().any(|mention| {
                    mention.get("id").and_then(Value::as_str) == Some(current_user.as_str())
                })
            });
    }

    let guild_id = data
        .get("guild_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| crate::discord::cache::channel_guild(&channel_id));
    let direct = guild_id.is_none();
    let guild_id = guild_id.unwrap_or_default();
    mentions.everyone = data
        .get("mention_everyone")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    mentions.role = !current_user.is_empty() && mentions_my_role(data, &guild_id, &current_user);
    let selected = crate::wire::ids::astral_wire_current_channel();
    let open = selected != 0 && selected.to_string() == channel_id;
    let from_me = author_id == current_user;

    let facts = MessageFacts {
        message_id,
        channel_id,
        author_id,
        referenced_author_id,
        guild_id,
        content,
        from_me,
        direct,
        open,
        sender: sender.cloned(),
    };

    if edited {
        if from_me || facts.message_id.is_empty() || !filter_message(&facts, true) {
            return None;
        }

        let mut removed = json!({"id": facts.message_id, "channel_id": facts.channel_id});

        if !facts.guild_id.is_empty() {
            removed["guild_id"] = json!(facts.guild_id);
        }

        envelope["t"] = json!("MESSAGE_DELETE");
        envelope["d"] = removed;
        return Some(envelope.to_string());
    }

    if !from_me && filter_message(&facts, false) {
        envelope["t"] = json!(FILTERED_EVENT);
        return Some(envelope.to_string());
    }

    emit_message_create(&facts, &mentions);

    None
}

const MAX_GATEWAY_MESSAGE: usize = 8 << 20;
const EVENT_NAME_WINDOW: usize = 64;

fn note_ready_user(user: &Value) {
    let Some(current) = user
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| is_snowflake(id))
    else {
        return;
    };

    identity::remember_current_user(user);

    let previous = {
        let _held = host::lock();
        core::mem::replace(&mut host::host().current_user_id, current.to_owned())
    };

    crate::discord::cache::set_current_user(current);
    crate::discord::cache::warm_guild_index();
    super::api::forget_searches_of_gone_accounts();
    crate::wire::insert::set_own_user(current.parse().unwrap_or(0));

    if !previous.is_empty() && previous != current {
        emit_payload(
            Event::AccountSwitch,
            &serde_json::json!({ "user_id": current, "previous_user_id": previous }),
        );
    }
}

fn show_oversized_ready(message: &[u8]) {
    let kind = EventKind::Named(large_ready::READY.to_owned());
    super::voice::observe_gateway(message, &kind);
    super::threads::observe_gateway(message, &kind);
    super::live::observe(large_ready::READY, message);
    activate_dormant_plugins(&kind);

    if !has_gateway_subscriber(large_ready::READY) {
        return;
    }

    let Ok(data) = sonic_rs::get(message, ["d"]) else {
        return;
    };

    let sequence = sonic_rs::get(message, ["s"])
        .ok()
        .and_then(|sequence| sequence.as_raw_str().parse::<i64>().ok());
    let shown = format!(
        r#"{{"op":0,"s":{},"t":"READY","d":{}}}"#,
        json!(sequence),
        large_ready::shorten(data.as_raw_str())
    );

    if let Ok(mut envelope) = serde_json::from_str(&shown) {
        run_gateway_subscribers(&mut envelope, shown.as_bytes(), None);
    }
}

fn note_oversized_ready(message: &[u8]) -> Option<String> {
    let head = &message[..message.len().min(EVENT_NAME_WINDOW)];

    if !crate::support::bytes::contains(head, b"\"READY\"") {
        return None;
    }

    let rewritten = note_ready(ReadyFields::read(message)?);
    show_oversized_ready(message);

    rewritten
}

const READY_SETTINGS: &str = "user_settings_proto";
const READY_FIELDS: [&str; 3] = ["user", "connected_accounts", READY_SETTINGS];

static READY_FIELD_TREE: std::sync::LazyLock<sonic_rs::PointerTree> =
    std::sync::LazyLock::new(|| {
        let mut tree = sonic_rs::PointerTree::new();

        for field in READY_FIELDS {
            tree.add_path(["d", field]);
        }

        tree
    });

/// The few fields astral itself needs of Discord's first message, and where its settings text stands.
struct ReadyFields<'a> {
    message: &'a [u8],
    envelope: Value,
    settings: Option<Range<usize>>,
}

fn place_of(part: &str, whole: &[u8]) -> Option<Range<usize>> {
    let start = part.as_ptr().addr().checked_sub(whole.as_ptr().addr())?;
    let place = start..start.checked_add(part.len())?;

    (whole.get(place.clone())? == part.as_bytes()).then_some(place)
}

impl<'a> ReadyFields<'a> {
    fn read(message: &'a [u8]) -> Option<Self> {
        let found = sonic_rs::get_many(message, &READY_FIELD_TREE).ok()?;
        let mut data = json!({});
        let mut settings = None;

        for (field, value) in READY_FIELDS.into_iter().zip(found) {
            let Some(value) = value else {
                continue;
            };

            let text = value.as_raw_str();
            data[field] = serde_json::from_str(text).ok()?;

            if field == READY_SETTINGS {
                settings = Some(place_of(text, message)?);
            }
        }

        Some(Self {
            message,
            envelope: json!({ "t": large_ready::READY, "d": data }),
            settings,
        })
    }

    fn with_changed_settings(self) -> Option<String> {
        let place = self.settings?;
        let settings = self.envelope["d"][READY_SETTINGS].to_string();
        let mut text = Vec::with_capacity(self.message.len() - place.len() + settings.len());
        text.extend_from_slice(&self.message[..place.start]);
        text.extend_from_slice(settings.as_bytes());
        text.extend_from_slice(&self.message[place.end..]);

        String::from_utf8(text).ok()
    }
}

/// Takes in Discord's first message without building the rest of it. Gives the message to pass on when a setting is overridden.
fn note_ready(mut ready: ReadyFields) -> Option<String> {
    let (overridden, _) = note_event(&mut ready.envelope, None);

    if !overridden {
        return None;
    }

    ready.with_changed_settings()
}

/// What astral takes from an event after the addons saw it: whether it changed the event, and the event to pass on instead.
fn note_event(envelope: &mut Value, sender: Option<&Senders>) -> (bool, Option<String>) {
    note_connected_accounts(envelope);
    let refreshed = refresh_own_identity(envelope);
    note_discord_locale(envelope);
    let overridden = override_settings(envelope);

    if let Some(known) = known_gateway_events(envelope, sender) {
        return (true, Some(known));
    }

    let layered = super::message_layers::on_event(envelope);

    (refreshed || overridden || layered, None)
}

fn reads_ready_in_place(kind: &EventKind) -> bool {
    matches!(kind, EventKind::Named(kind) if kind == large_ready::READY)
        && !has_gateway_subscriber(large_ready::READY)
}

pub fn process_gateway_message(message: &[u8]) -> Option<String> {
    if message.is_empty() {
        return None;
    }

    if message.len() > MAX_GATEWAY_MESSAGE {
        return note_oversized_ready(message);
    }

    if let Some(redraw) = super::message_layers::own_redraw(message) {
        return Some(redraw);
    }

    let sender = sent_frames::take(message);
    super::gateway_recording::note(message);
    let kind = event_kind(message);
    super::voice::observe_gateway(message, &kind);
    super::threads::observe_gateway(message, &kind);
    note_chat_pulse(message, &kind);

    if sender.is_none()
        && let EventKind::Named(kind) = &kind
    {
        super::live::observe(kind, message);
    }

    activate_dormant_plugins(&kind);

    if !wants_gateway_frame(message, &kind) {
        return None;
    }

    if let Some(handled) = process_message_frame(message, &kind, sender.as_ref()) {
        return handled;
    }

    if reads_ready_in_place(&kind)
        && let Some(ready) = ReadyFields::read(message)
    {
        return note_ready(ready);
    }

    let mut envelope: Value = serde_json::from_slice(message)
        .ok()
        .filter(Value::is_object)?;
    let verdict = run_gateway_subscribers(&mut envelope, message, sender.as_ref());

    if verdict == Verdict::Drop {
        return Some(envelope.to_string());
    }

    let (changed, known) = note_event(&mut envelope, sender.as_ref());

    known.or_else(|| (verdict == Verdict::Changed || changed).then(|| envelope.to_string()))
}

const MESSAGE_FIELDS: [&[&str]; 11] = [
    &["op"],
    &["s"],
    &["t"],
    &["d", "id"],
    &["d", "channel_id"],
    &["d", "author", "id"],
    &["d", "content"],
    &["d", "guild_id"],
    &["d", "mention_everyone"],
    &["d", "mention_roles"],
    &["d", "referenced_message", "author", "id"],
];

const FILTERED_EVENT: &str = "ASTRAL_FILTERED";

static MESSAGE_FIELD_TREE: std::sync::LazyLock<sonic_rs::PointerTree> =
    std::sync::LazyLock::new(|| {
        let mut tree = sonic_rs::PointerTree::new();

        for path in MESSAGE_FIELDS {
            tree.add_path(path.iter().copied());
        }

        tree
    });

fn set_path(root: &mut Value, path: &[&str], value: Value) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };

    let mut node = root;

    for key in parents {
        let Some(object) = node.as_object_mut() else {
            return;
        };

        node = object.entry(*key).or_insert_with(|| json!({}));
    }

    if let Some(object) = node.as_object_mut() {
        object.insert((*last).to_owned(), value);
    }
}

fn message_fields(message: &[u8]) -> Option<Value> {
    let found = sonic_rs::get_many(message, &MESSAGE_FIELD_TREE).ok()?;
    let mut envelope = json!({});

    for (path, value) in MESSAGE_FIELDS.iter().zip(found) {
        let Some(value) = value else {
            continue;
        };

        let value: Value = serde_json::from_str(value.as_raw_str()).ok()?;
        set_path(&mut envelope, path, value);
    }

    Some(envelope)
}

/// Tells a shader that listens to the chat that a message arrived or somebody types, and nothing else.
fn note_chat_pulse(message: &[u8], kind: &EventKind) {
    use crate::wire::chat_pulse::{Happening, listens, note};

    let EventKind::Named(kind) = kind else {
        return;
    };

    if !matches!(kind.as_str(), "MESSAGE_CREATE" | "TYPING_START") || !listens() {
        return;
    }

    let id = |path: &[&str]| -> u64 {
        sonic_rs::get(message, path).ok().map_or(0, |value| {
            crate::wire::ids::parse_id(value.as_raw_str().trim_matches('"').as_bytes())
        })
    };

    let happening = if kind == "TYPING_START" {
        Happening::Typing {
            user: id(&["d", "user_id"]),
        }
    } else {
        Happening::Message {
            author: id(&["d", "author", "id"]),
        }
    };

    if note(id(&["d", "channel_id"]), happening)
        && let Some(runtime) = runtime()
    {
        runtime.background_wakes();
    }
}

fn message_listeners(kind: &str) -> bool {
    host::listening(Event::MessageFilter)
        || (kind == "MESSAGE_CREATE" && host::listening(Event::MessageCreate))
}

fn process_message_frame(
    message: &[u8],
    kind: &EventKind,
    sender: Option<&Senders>,
) -> Option<Option<String>> {
    let EventKind::Named(kind) = kind else {
        return None;
    };

    if !matches!(kind.as_str(), "MESSAGE_CREATE" | "MESSAGE_UPDATE")
        || identity::appears_in(message)
        || has_gateway_subscriber(kind)
        || super::message_layers::in_use()
    {
        return None;
    }

    if !message_listeners(kind) {
        return Some(None);
    }

    let mut envelope = message_fields(message)?;
    let rewritten = known_gateway_events(&mut envelope, sender);

    if envelope.get("t").and_then(Value::as_str) != Some(FILTERED_EVENT) {
        return Some(rewritten);
    }

    let mut full: Value = serde_json::from_slice(message).ok()?;
    full["t"] = json!(FILTERED_EVENT);
    Some(Some(full.to_string()))
}

const BUILT_IN_EVENTS: [&str; 5] = [
    "READY",
    "USER_UPDATE",
    "USER_SETTINGS_PROTO_UPDATE",
    "MESSAGE_CREATE",
    "MESSAGE_UPDATE",
];

#[derive(Debug, PartialEq, Eq)]
pub enum EventKind {
    Named(String),
    Unnamed,
    Unreadable,
}

pub fn event_kind(message: &[u8]) -> EventKind {
    match sonic_rs::get(message, ["t"]) {
        Ok(value) => match sonic_rs::from_str::<Option<String>>(value.as_raw_str()) {
            Ok(Some(kind)) => EventKind::Named(kind),
            Ok(None) => EventKind::Unnamed,
            Err(_) => EventKind::Unreadable,
        },
        Err(error) if error.is_not_found() => EventKind::Unnamed,
        Err(_) => EventKind::Unreadable,
    }
}

fn wants_gateway_frame(message: &[u8], kind: &EventKind) -> bool {
    let kind = match kind {
        EventKind::Named(kind) => kind,
        EventKind::Unnamed => return false,
        EventKind::Unreadable => return true,
    };

    BUILT_IN_EVENTS.contains(&kind.as_str())
        || identity::appears_in(message)
        || has_gateway_subscriber(kind)
}

fn activate_dormant_plugins(kind: &EventKind) {
    let EventKind::Named(kind) = kind else {
        return;
    };

    if !host::sleepers::may_want(kind) {
        return;
    }

    let started = {
        let _held = host::lock();
        host::sleepers::note();

        if !host::wants_activation(kind) {
            return;
        }

        host::activate_for_event(kind)
    };

    if started > 0 {
        host::refresh_decorations();
    }
}

fn has_gateway_subscriber(kind: &str) -> bool {
    if !host::listening(Event::Gateway) {
        return false;
    }

    let _held = host::lock();

    host::any_listening(Event::Gateway, |plugin| {
        plugin.running()
            && plugin.event_callbacks.values().any(|callback| {
                callback.event == Event::Gateway
                    && (callback.types.is_empty() || callback.types.contains(kind))
            })
    })
}

fn note_connected_accounts(envelope: &Value) {
    if envelope.get("t").and_then(Value::as_str) != Some("READY") {
        return;
    }

    if let Some(accounts) = envelope
        .pointer("/d/connected_accounts")
        .and_then(Value::as_array)
        && let Some(runtime) = runtime()
    {
        runtime.accounts_connected(accounts);
    }
}

fn note_discord_locale(envelope: &mut Value) {
    let kind = envelope
        .get("t")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let Some(data) = envelope.get_mut("d") else {
        return;
    };

    if kind == "READY" && crate::discord::settings_override::account_locale(&kind, data).is_none() {
        crate::support::discord_locale::remember("");
        return;
    }

    let Some(locale) = crate::discord::settings_override::account_locale(&kind, data) else {
        return;
    };

    if crate::support::discord_locale::remember(&locale) {
        let preferred =
            crate::support::discord_locale::ahead_of(&host::host().config.preferred_languages);
        crate::support::translations::choose(&crate::support::pseudo_locale::with_locale_override(
            &preferred,
        ));
    }
}

fn override_settings(envelope: &mut Value) -> bool {
    let kind = envelope
        .get("t")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let before = super::theme::current_setting();
    let rewritten = envelope
        .get_mut("d")
        .is_some_and(|data| crate::discord::settings_override::rewrite_event(&kind, data));

    if super::theme::current_setting() != before {
        crate::support::executor::spawn(|| {
            super::emit_event(crate::enums::Event::AppearanceChange.value());
        });
    }

    rewritten
}

fn refresh_own_identity(envelope: &mut Value) -> bool {
    let kind = envelope
        .get("t")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let Some(data) = envelope.get_mut("d").filter(|data| data.is_object()) else {
        return false;
    };

    match kind.as_str() {
        "USER_UPDATE" => {
            identity::update_current_user(data);
            false
        }
        "READY" => false,
        _ => identity::refresh_own_snapshots(data),
    }
}

pub struct MediaSave {
    pub url: String,
    pub kind: crate::enums::MediaKind,
    pub channel_id: String,
    pub message_id: String,
}

#[derive(Default)]
pub struct MediaSaveChoice {
    pub url: Option<String>,
    pub album: Option<String>,
}

pub type MediaSaveDone = Box<dyn FnOnce(MediaSaveChoice) + Send>;

struct PendingMediaSave {
    save: MediaSave,
    handlers: Vec<(String, c_int)>,
    next: usize,
    url: Option<String>,
    album: Option<String>,
    done: MediaSaveDone,
}

const MAX_ALBUM_CHARACTERS: usize = 64;

pub fn album_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .map(|character| {
            if matches!(character, '/' | '\\' | ':') || character.is_control() {
                '_'
            } else {
                character
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.');

    (!cleaned.is_empty()).then(|| cleaned.chars().take(MAX_ALBUM_CHARACTERS).collect())
}

static MEDIA_SAVES: Mutex<(BTreeMap<u64, PendingMediaSave>, u64)> =
    Mutex::new((BTreeMap::new(), 1));

fn media_saves() -> std::sync::MutexGuard<'static, (BTreeMap<u64, PendingMediaSave>, u64)> {
    MEDIA_SAVES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn finish_media_save(id: u64) {
    let pending = media_saves().0.remove(&id);

    if let Some(pending) = pending {
        (pending.done)(MediaSaveChoice {
            url: pending.url,
            album: pending.album,
        });
    }
}

fn reply_album(lua: &mut Lua) -> Option<String> {
    if lua.kind(2) != lua::Type::Table {
        return None;
    }

    lua.get_field(2, "album");

    let album = if lua.kind(-1) == lua::Type::String {
        lua.text(-1).and_then(|text| album_name(&text))
    } else {
        None
    };

    lua.set_top(-2);

    album
}

fn reply_media_save(lua: &mut Lua) -> Outcome {
    let id = lua.to_integer(lua::upvalue_index(1)) as u64;
    let step = lua.to_integer(lua::upvalue_index(2)) as usize;

    let url = if lua.kind(1) == lua::Type::String {
        lua.text(1)
    } else {
        None
    };

    let album = reply_album(lua);
    let _held = host::lock();
    let mut saves = media_saves();

    let Some(pending) = saves.0.get_mut(&id).filter(|pending| pending.next == step) else {
        return Ok(0);
    };

    if album.is_some() {
        pending.album = album;
    }

    let allowed = host::find(&pending.handlers[step - 1].0).is_some_and(|plugin| {
        super::private_text::may_draw(unsafe { &*plugin }, lua, 1, "media.save")
    });

    if pending.url.is_none() && allowed {
        pending.url = url.filter(|url| url.len() <= 4096 && url.starts_with("https://"));
    }

    drop(saves);
    advance_media_save(id);

    Ok(0)
}

fn push_media_save(lua: &mut Lua, save: &MediaSave) {
    lua.create_table(0, 4);
    lua.set_text("url", &save.url);
    lua.set_text("kind", save.kind.value());
    lua.set_optional("channel_id", &save.channel_id);
    lua.set_optional("message_id", &save.message_id);
}

fn advance_media_save(id: u64) {
    loop {
        let (plugin_id, reference, step, save) = {
            let mut saves = media_saves();

            let Some(pending) = saves.0.get_mut(&id) else {
                return;
            };

            if pending.next >= pending.handlers.len() {
                drop(saves);
                finish_media_save(id);
                return;
            }

            let (plugin_id, reference) = pending.handlers[pending.next].clone();
            pending.next += 1;

            let save = MediaSave {
                url: pending.save.url.clone(),
                kind: pending.save.kind,
                channel_id: pending.save.channel_id.clone(),
                message_id: pending.save.message_id.clone(),
            };

            (plugin_id, reference, pending.next, save)
        };

        let Some(plugin) = host::find(&plugin_id) else {
            continue;
        };

        let waits = unsafe { &*plugin }.media_save_handlers.contains(&reference)
            && unsafe { (*plugin).running() };

        if !waits {
            continue;
        }

        let Some(mut lua) = plugin_lua(plugin) else {
            continue;
        };

        let top = lua.top();
        lua.push_reference(reference);
        push_media_save(&mut lua, &save);
        lua.push_integer(id as i64);
        lua.push_integer(step as i64);
        lua.push_closure(reply_media_save, 2);

        if !host::call(plugin, 2, 0, "media save") {
            lua.set_top(top);
            host::callback_failed(plugin);

            if media_saves()
                .0
                .get(&id)
                .is_some_and(|pending| pending.next == step)
            {
                continue;
            }

            return;
        }

        lua.set_top(top);
        return;
    }
}

pub fn has_media_save_handlers() -> bool {
    let _held = host::lock();

    host::plugins()
        .into_iter()
        .any(|plugin| unsafe { (*plugin).running() && !(*plugin).media_save_handlers.is_empty() })
}

pub fn resolve_media_save(save: MediaSave, done: MediaSaveDone) -> u64 {
    let _held = host::lock();
    let mut handlers = Vec::new();

    for plugin in host::plugins() {
        let plugin = unsafe { &*plugin };

        if plugin.running() {
            handlers.extend(
                plugin
                    .media_save_handlers
                    .iter()
                    .map(|reference| (plugin.identifier().to_owned(), *reference)),
            );
        }
    }

    let id = {
        let mut saves = media_saves();
        let id = saves.1;
        saves.1 += 1;
        saves.0.insert(
            id,
            PendingMediaSave {
                save,
                handlers,
                next: 0,
                url: None,
                album: None,
                done,
            },
        );
        id
    };

    advance_media_save(id);

    id
}

pub fn cancel_media_save(id: u64) {
    let _held = host::lock();
    media_saves().0.remove(&id);
}

pub fn has_outgoing_message_transforms() -> bool {
    let _held = host::lock();

    host::plugins().into_iter().any(|plugin| unsafe {
        (*plugin).running() && !(*plugin).outgoing_message_transforms.is_empty()
    })
}

const MAX_TRANSFORMED: usize = 20000;
const OUTGOING_TRANSFORM_STAGE: &str = "outgoing message transform";

fn transformed_text(lua: &Lua) -> Result<Option<String>, &'static str> {
    if lua.kind(-1) != lua::Type::String {
        return Ok(None);
    }

    let bytes = lua.bytes(-1).unwrap_or_default();

    if bytes.len() > MAX_TRANSFORMED {
        return Err("the returned text is over 20,000 bytes");
    }

    std::str::from_utf8(bytes)
        .map(|text| Some(text.to_owned()))
        .map_err(|_| "the returned text is not valid UTF-8; a character was cut in half")
}

pub fn transform_outgoing_message(channel: &str, operation: &str, content: &str) -> Option<String> {
    if content.len() > MAX_TRANSFORMED {
        return None;
    }

    let mut transformed = content.to_owned();
    let mut changed_by: Option<String> = None;

    let runs_there = |plugin: &Plugin| {
        !plugin.outgoing_message_transforms.is_empty()
            && super::scopes::allows_id(plugin.identifier(), channel)
    };

    for plugin in having(runs_there) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        let transforms = {
            let plugin = unsafe { &*plugin };

            if !host::permission_prompt::allowed_or_ask(
                plugin,
                crate::plugins::capability::Capability::DiscordMessagesSend,
            ) {
                continue;
            }

            plugin.outgoing_message_transforms.clone()
        };

        for transform in transforms {
            if !unsafe { (*plugin).running() } {
                break;
            }

            let Some(mut lua) = plugin_lua(plugin) else {
                break;
            };

            let top = lua.top();
            let _marks = marks::Scope::with(Marks::MESSAGE);
            lua.push_reference(transform.reference);
            lua.push_str(&transformed);
            lua.create_table(0, 2);
            lua.set_text("channel_id", channel);
            lua.set_text("operation", operation);

            if !host::call(plugin, 2, 1, OUTGOING_TRANSFORM_STAGE) {
                lua.set_top(top);
                host::hook_failed(plugin, transform.required);
                break;
            }

            let returned = transformed_text(&lua);
            lua.set_top(top);

            let text = match returned {
                Ok(Some(text)) if text != transformed => text,
                Ok(_) => continue,
                Err(reason) => {
                    host::report(plugin, OUTGOING_TRANSFORM_STAGE, reason);

                    if transform.required {
                        host::hook_failed(plugin, true);
                        break;
                    }

                    continue;
                }
            };

            let identifier = unsafe { (*plugin).identifier() };

            if text == content
                && let Some(earlier) = &changed_by
            {
                crate::host::conflicts::record(earlier, identifier, "message.transform");
            }

            changed_by = Some(identifier.to_owned());
            transformed = text;
        }
    }

    changed_by.map(|_| transformed)
}

const COMPOSER_STYLES: [&str; 13] = [
    "image",
    "bold",
    "italic",
    "underline",
    "strike",
    "code",
    "spoiler",
    "marker",
    "heading1",
    "heading2",
    "heading3",
    "subtext",
    "quote",
];

fn is_composer_image(url: &str) -> bool {
    url.len() <= 512
        && (url.starts_with("https://cdn.discordapp.com/")
            || url.starts_with("https://media.discordapp.net/"))
}

fn utf16_offset(text: &[u8], byte_offset: usize) -> usize {
    std::str::from_utf8(&text[..byte_offset]).map_or(0, |prefix| prefix.encode_utf16().count())
}

pub fn composer_styles(text: &[u8]) -> Value {
    let mut result: Vec<Value> = Vec::new();

    if text.is_empty() || text.len() > 8192 || std::str::from_utf8(text).is_err() {
        return Value::Array(result);
    }

    let open = crate::wire::ids::current_channel();
    let channel = crate::host::hooks::snowflake(open);
    let guild = crate::host::hooks::guild_of(&channel);

    let runs_there = |plugin: &Plugin| {
        !plugin.composer_decorators.is_empty()
            && super::scopes::allows_channel(plugin.identifier(), open)
    };

    for plugin in having(runs_there) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        let references = {
            let plugin = unsafe { &*plugin };

            plugin.composer_decorators.clone()
        };

        for reference in references {
            let Some(mut lua) = plugin_lua(plugin) else {
                break;
            };

            let top = lua.top();
            let _marks = marks::Scope::with(Marks::MESSAGE);
            lua.push_reference(reference);
            lua.push_bytes(text);
            lua.create_table(0, 2);
            lua.set_optional("channel_id", &channel);

            if let Some(guild) = &guild {
                lua.set_text("guild_id", guild);
            }

            if !host::call(plugin, 2, 1, "composer formatting") {
                lua.set_top(top);
                host::draw_failed(plugin);
                break;
            }

            if let Some(Value::Array(runs)) = lua.to_json(-1, 0) {
                for run in runs.iter().take(128) {
                    if result.len() >= 256 {
                        break;
                    }

                    let (Some(start), Some(length), Some(style)) = (
                        run.get("start").and_then(Value::as_i64),
                        run.get("length").and_then(Value::as_i64),
                        run.get("style").and_then(Value::as_str),
                    ) else {
                        continue;
                    };

                    let size = text.len() as i64;

                    if start < 1
                        || length < 1
                        || start > size
                        || length > size - start + 1
                        || !COMPOSER_STYLES.contains(&style)
                    {
                        continue;
                    }

                    let first = (start - 1) as usize;
                    let end = first + length as usize;

                    if (first > 0 && is_utf8_continuation(text[first]))
                        || (end < text.len() && is_utf8_continuation(text[end]))
                    {
                        continue;
                    }

                    let (from, to) = (utf16_offset(text, first), utf16_offset(text, end));

                    if style == "image" {
                        let Some(image) = run
                            .get("image")
                            .and_then(Value::as_str)
                            .filter(|image| is_composer_image(image))
                        else {
                            continue;
                        };

                        result.push(json!({"start": start, "length": length, "from": from, "to": to, "style": style, "image": image}));
                        continue;
                    }

                    result.push(json!({"start": start, "length": length, "from": from, "to": to, "style": style}));
                }
            }

            lua.set_top(top);

            if result.len() >= 256 {
                return Value::Array(result);
            }
        }
    }

    Value::Array(result)
}

pub fn silence_sound(sound: &str) -> bool {
    if !host::listening(Event::SoundPlay) {
        return false;
    }

    let _marks = event_marks(Event::SoundPlay);

    for plugin in listeners(Event::SoundPlay) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == Event::SoundPlay) {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 1);
            lua.set_text("sound", sound);

            if !host::call_or_stop(plugin, 1, 1, Event::SoundPlay.value()) {
                continue;
            }

            let silenced = lua.kind(-1) == lua::Type::Boolean && !lua.to_bool(-1);
            lua.pop(1);

            if silenced {
                return true;
            }
        }
    }

    false
}

pub fn emit_audio_playback(
    change: crate::wire::playback::Change,
    playback: &crate::wire::playback::Playback,
) {
    if !host::listening(Event::AudioPlayback) {
        return;
    }

    let _marks = event_marks(Event::AudioPlayback);

    for plugin in listeners(Event::AudioPlayback) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        for subscription in subscriptions(plugin, |callback| callback.event == Event::AudioPlayback)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 4);
            lua.set_text("state", change.name());
            lua.set_text("id", &playback.id);
            lua.set_text("url", &playback.url);
            lua.set_text("title", &playback.title);

            if !host::call_or_stop(plugin, 1, 0, Event::AudioPlayback.value()) {
                break;
            }
        }
    }
}

pub struct Push {
    pub title: String,
    pub body: String,
    pub channel_id: String,
}

pub enum PushRewrite {
    Keep,
    Drop,
    Change { title: String, body: String },
}

pub fn rewrite_push(push: &Push) -> PushRewrite {
    if !host::listening(Event::NotificationPush) {
        return PushRewrite::Keep;
    }

    let channel = Some(push.channel_id.as_str()).filter(|channel| !channel.is_empty());
    let mut title = push.title.clone();
    let mut body = push.body.clone();
    let mut changed = false;

    let _marks = event_marks(Event::NotificationPush);

    for plugin in listeners(Event::NotificationPush) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        if !super::scopes::allows(unsafe { (*plugin).identifier() }, None, channel) {
            continue;
        }

        for subscription in
            subscriptions(plugin, |callback| callback.event == Event::NotificationPush)
        {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 3);
            lua.set_text("title", &title);
            lua.set_text("body", &body);
            lua.set_optional("channel_id", &push.channel_id);

            if !host::call_or_stop(plugin, 1, 1, Event::NotificationPush.value()) {
                break;
            }

            if lua.kind(-1) == lua::Type::Boolean && !lua.to_bool(-1) {
                lua.pop(1);
                return PushRewrite::Drop;
            }

            if lua.is_table(-1) {
                if let Some(rewritten) = returned_text(&mut lua, "title") {
                    title = rewritten;
                    changed = true;
                }

                if let Some(rewritten) = returned_text(&mut lua, "body") {
                    body = rewritten;
                    changed = true;
                }
            }

            lua.pop(1);
        }
    }

    if changed {
        PushRewrite::Change { title, body }
    } else {
        PushRewrite::Keep
    }
}

fn returned_text(lua: &mut Lua, key: &str) -> Option<String> {
    lua.get_field(-1, key);
    let text = lua.is_string(-1).then(|| lua.text(-1)).flatten();
    lua.pop(1);
    text
}

pub fn reply_listeners() -> Vec<String> {
    listeners(Event::NotificationReply)
        .into_iter()
        .filter_map(|plugin| {
            let _held = plugin_turn(plugin)?;
            Some(unsafe { (*plugin).identifier() }.to_owned())
        })
        .collect()
}

pub fn awaits_answers(plugin_id: &str) -> bool {
    let _held = host::lock();

    host::find(plugin_id).is_some_and(|plugin| !unsafe { &(*plugin).network_requests }.is_empty())
}

pub fn emit_notification_reply(plugin_id: &str, channel: &str, message: &str, text: &str) {
    if !host::listening(Event::NotificationReply) {
        return;
    }

    let _marks = event_marks(Event::NotificationReply);

    for plugin in listeners(Event::NotificationReply) {
        let Some(_held) = plugin_turn(plugin) else {
            continue;
        };

        if unsafe { (*plugin).identifier() } != plugin_id {
            continue;
        }

        for subscription in subscriptions(plugin, |callback| {
            callback.event == Event::NotificationReply
        }) {
            let Some(reference) = reference_of(plugin, subscription) else {
                continue;
            };

            let Some(mut lua) = plugin_lua(plugin) else {
                continue;
            };

            lua.push_reference(reference);
            lua.create_table(0, 3);
            lua.set_text("channel_id", channel);
            lua.set_optional("message_id", message);
            lua.set_text("text", text);

            if !host::call_or_stop(plugin, 1, 0, Event::NotificationReply.value()) {
                break;
            }
        }
    }
}
