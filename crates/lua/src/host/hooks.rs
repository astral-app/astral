use crate::enums::TextKind;
use crate::host::rules::TextRule;
use crate::host::text_style::{self, Field};
use core::ffi::{CStr, c_char, c_int};

use crate::enums::{NodeKind, Target};
use crate::plugins::capability::Capability;
use serde_json::Value;

use crate::api::LuaState;
use crate::handle::Lua;
use crate::host::{self as host, Plugin};

const EDGE_COUNT: i64 = 4;

use crate::wire::abi::{
    AstralLabelContext, AstralMentionContext, AstralMentionDecoration, AstralNodePatch,
    AstralPatchTarget, LABEL_AUTHOR, LABEL_CHANNEL, LABEL_COMPOSER, LABEL_MEMBER, LABEL_PROFILE,
    LABEL_REPLY, LABEL_TIMESTAMP, PATCH_BACKGROUND, PATCH_BORDER, PATCH_GRADIENT,
    PATCH_GRADIENT_STOPS, PATCH_HIDDEN, PATCH_LABEL_COLOR, PATCH_LABEL_TEXT, PATCH_LABEL_TINT,
    PATCH_MARGIN, PATCH_NO_HOLES, PATCH_OPACITY, PATCH_PADDING, PATCH_RADIUS, PATCH_REVERSE,
    PATCH_SEE_THROUGH, PATCH_SELECTABLE, PATCH_SIZE_SCALE, PATCH_TEXT_COLOR, PATCH_TEXT_SCALE,
    RELABEL_BUSY, RELABEL_UNCHANGED,
};

const GRADIENT_ANGLE: f64 = 180.0;

pub fn snowflake(value: u64) -> String {
    if value == 0 {
        String::new()
    } else {
        value.to_string()
    }
}

pub unsafe fn c_text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned()
    }
}

pub fn write_text(out: &mut [c_char], text: &str) {
    if out.is_empty() {
        return;
    }

    let bytes = text.as_bytes();
    let length = bytes.len().min(out.len() - 1);

    for (slot, byte) in out.iter_mut().zip(&bytes[..length]) {
        *slot = *byte as c_char;
    }

    out[length] = 0;
}

pub unsafe fn write_raw(out: *mut c_char, capacity: usize, text: &str) -> c_int {
    if out.is_null() || capacity == 0 {
        return text.len() as c_int;
    }

    let slice = unsafe { core::slice::from_raw_parts_mut(out, capacity) };
    write_text(slice, text);

    text.len() as c_int
}

static LAST_CHANNEL: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn resolve_channel(channel_id: u64, message: &str) -> String {
    let channel = snowflake(channel_id);

    if message.is_empty()
        || (!channel.is_empty() && crate::discord::cache::message(&channel, message).is_some())
    {
        return channel;
    }

    let mut last = LAST_CHANNEL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if let Some(found) = crate::discord::cache::message_channel(message) {
        *last = found.clone();
        return found;
    }

    if !channel.is_empty() {
        return channel;
    }

    let open = snowflake(crate::wire::ids::astral_wire_current_channel());

    if open.is_empty() { last.clone() } else { open }
}

pub fn message_author(channel: &str, message: &str) -> String {
    if channel.is_empty() || message.is_empty() {
        return String::new();
    }

    let user = crate::discord::cache::message(channel, message)
        .and_then(|record| {
            record
                .get("author")
                .and_then(|author| author.get("id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();

    if crate::host::ui::snowflake_text(&user) {
        user
    } else {
        String::new()
    }
}

pub fn guild_of(channel: &str) -> Option<String> {
    if channel.is_empty() {
        None
    } else {
        crate::discord::cache::channel_guild(channel)
    }
}

pub fn opaque(value: i64) -> u32 {
    let color = value as u32;

    if color >> 24 != 0 {
        color
    } else {
        color | 0xFF00_0000
    }
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn set_text(state: *mut LuaState, key: &str, value: &str) {
    unsafe { Lua::from_raw(state) }.set_text(key, value);
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn set_optional(state: *mut LuaState, key: &str, value: &str) {
    unsafe { Lua::from_raw(state) }.set_optional(key, value);
}

pub fn running_plugins() -> Vec<*mut Plugin> {
    host::plugins()
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).running() })
        .collect()
}

pub static BUSY_FALLBACKS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

static BUSY_SITES: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> =
    std::sync::Mutex::new(None);

fn note_busy_site(caller: &std::panic::Location) {
    let mut sites = BUSY_SITES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *sites
        .get_or_insert_with(std::collections::HashMap::new)
        .entry(format!("{}:{}", caller.file(), caller.line()))
        .or_default() += 1;
}

pub fn busy_sites() -> serde_json::Value {
    let sites = BUSY_SITES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rows: Vec<_> = sites.iter().flatten().collect();
    rows.sort_by(|left, right| right.1.cmp(left.1));

    rows.into_iter()
        .take(12)
        .map(|(site, count)| serde_json::json!({ "site": site, "count": count }))
        .collect()
}

#[track_caller]
pub fn busy<T>(fallback: T) -> T {
    BUSY_FALLBACKS.fetch_add(1, core::sync::atomic::Ordering::AcqRel);
    note_busy_site(std::panic::Location::caller());
    host::redraw_after_busy();

    fallback
}

#[track_caller]
pub fn deferred<T>(fallback: T) -> T {
    BUSY_FALLBACKS.fetch_add(1, core::sync::atomic::Ordering::AcqRel);
    note_busy_site(std::panic::Location::caller());

    fallback
}

pub fn busy_fallbacks() -> u64 {
    BUSY_FALLBACKS.load(core::sync::atomic::Ordering::Acquire)
}

fn label_node_kind(kind: c_int) -> NodeKind {
    match kind {
        LABEL_REPLY => NodeKind::Reply,
        LABEL_CHANNEL => NodeKind::Channel,
        LABEL_MEMBER => NodeKind::Member,
        LABEL_COMPOSER => NodeKind::Composer,
        LABEL_PROFILE => NodeKind::Profile,
        LABEL_TIMESTAMP => NodeKind::Timestamp,
        _ => NodeKind::Author,
    }
}

const fn label_target(kind: NodeKind) -> Target {
    match kind {
        NodeKind::Channel => Target::ChannelName,
        NodeKind::Member => Target::MemberName,
        NodeKind::Composer => Target::ComposerPlaceholder,
        NodeKind::Profile => Target::ProfileName,
        NodeKind::Timestamp => Target::MessageTimestamp,
        NodeKind::Author | NodeKind::Reply => Target::MessageAuthor,
    }
}

#[unsafe(export_name = "AstralLuaRelabel")]
pub unsafe extern "C" fn astral_lua_relabel(
    context: *const AstralLabelContext,
    text: *const c_char,
    length: usize,
    out: *mut c_char,
    capacity: usize,
) -> c_int {
    let Some(_held) = host::try_lock() else {
        return busy(RELABEL_BUSY);
    };

    let Some(context) = (unsafe { context.as_ref() }) else {
        return RELABEL_UNCHANGED;
    };

    let message = snowflake(context.message_id);
    let channel = resolve_channel(context.channel_id, &message);
    let target = snowflake(context.target_id);
    let guild = guild_of(&channel);
    let wanted = label_target(label_node_kind(context.kind));
    let mut current =
        String::from_utf8_lossy(crate::support::bridge::bytes(text, length)).into_owned();
    let mut changed = false;

    for plugin in running_plugins() {
        let relabelers: Vec<c_int> = unsafe { &*plugin }
            .relabelers
            .iter()
            .filter(|(target, _)| *target == wanted)
            .map(|(_, reference)| *reference)
            .collect();

        for reference in relabelers {
            let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
                break;
            };

            lua.push_reference(reference);
            lua.create_table(0, 6);
            lua.set_text("kind", label_node_kind(context.kind).value());
            lua.set_text("text", &current);
            lua.set_optional("message_id", &message);
            lua.set_optional("channel_id", &channel);

            if context.kind == LABEL_AUTHOR || context.kind == LABEL_TIMESTAMP {
                let user = crate::wire::commands::astral_wire_message_author(context.message_id);

                if user != 0 {
                    lua.set_text("user_id", &user.to_string());
                }
            }

            if context.kind == LABEL_MEMBER || context.kind == LABEL_PROFILE {
                lua.set_optional("user_id", &target);
            }

            if let Some(guild) = &guild {
                lua.set_text("guild_id", guild);
            }

            if host::call(plugin, 1, 1, "relabel") {
                if lua.kind(-1) == crate::api::TSTRING
                    && let Some(result) = lua
                        .bytes(-1)
                        .filter(|result| !result.is_empty() && result.len() < capacity)
                {
                    current = String::from_utf8_lossy(result).into_owned();
                    changed = true;
                }

                lua.pop(1);
            }

            if unsafe { (*plugin).failed } {
                break;
            }
        }

        if unsafe { (*plugin).failed } {
            host::stop_plugin(plugin);
        }
    }

    if !changed {
        return RELABEL_UNCHANGED;
    }

    unsafe { write_raw(out, capacity, &current) }
}

#[unsafe(export_name = "AstralLuaMention")]
pub unsafe extern "C" fn astral_lua_mention(
    context: *const AstralMentionContext,
    decoration: *mut AstralMentionDecoration,
) -> c_int {
    let Some(_held) = host::try_lock() else {
        return busy(0);
    };

    let (Some(context), Some(decoration)) =
        (unsafe { context.as_ref() }, unsafe { decoration.as_mut() })
    else {
        return 0;
    };

    if !text_style::wanted() {
        return 0;
    }

    let message = snowflake(context.message_id);
    let channel = resolve_channel(context.channel_id, &message);
    let guild = guild_of(&channel).unwrap_or_default();
    let text = unsafe { c_text(context.text) };
    let fields = [
        ("text", Field::Text(&text)),
        ("index", Field::Integer(i64::from(context.index) + 1)),
        ("message_id", Field::Text(&message)),
        ("channel_id", Field::Text(&channel)),
        ("guild_id", Field::Text(&guild)),
    ];

    let Some(style) = text_style::style(TextKind::Mention, &fields) else {
        return 0;
    };

    decoration.after = c_int::from(style.after);
    decoration.hide_at = c_int::from(style.hide_at);
    decoration.color = style.color.unwrap_or(0);

    if let Some((image, round)) = style.image.zip(style.round) {
        write_text(&mut decoration.image, &image);
        decoration.round = c_int::from(round);
    }

    1
}

fn replies_to_current_user(record: &Value, current_user: &str) -> bool {
    let author = record
        .get("author")
        .and_then(|author| author.get("id"))
        .and_then(Value::as_str)
        .unwrap_or_default();

    let Some(reference) = record
        .get("reference")
        .filter(|reference| reference.is_object())
    else {
        return false;
    };

    if author.is_empty() || author == current_user {
        return false;
    }

    let channel = reference
        .get("channel_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let message = reference
        .get("message_id")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if channel.is_empty() || message.is_empty() {
        return false;
    }

    crate::discord::cache::message(channel, message)
        .and_then(|target| {
            target
                .get("author")
                .and_then(|author| author.get("id"))
                .and_then(Value::as_str)
                .map(|id| id == current_user)
        })
        .unwrap_or(false)
}

#[unsafe(export_name = "AstralLuaMessageTextColor")]
pub unsafe extern "C" fn astral_lua_message_text_color(
    message_id: u64,
    channel_id: u64,
    color: *mut u32,
) -> c_int {
    let Some(_held) = host::try_lock() else {
        return busy(-1);
    };

    let styling: Vec<*mut Plugin> = running_plugins()
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).styles_text() })
        .collect();

    if styling.is_empty() {
        return 0;
    }

    let wants_reply_context = styling.iter().any(|plugin| unsafe {
        (**plugin)
            .permissions
            .contains(&Capability::DiscordMessages)
            && (!(**plugin).text_stylers.is_empty()
                || (**plugin)
                    .text_rules
                    .iter()
                    .any(TextRule::asks_about_replies))
    });
    let message = snowflake(message_id);
    let channel = resolve_channel(channel_id, &message);

    if channel.is_empty() {
        return -1;
    }

    let Some(record) = crate::discord::cache::message(&channel, &message) else {
        return -1;
    };

    let current_user = host::host().current_user_id.clone();
    let replies = wants_reply_context
        && !current_user.is_empty()
        && replies_to_current_user(&record, &current_user);
    let guild = crate::discord::cache::channel_guild(&channel).unwrap_or_default();
    let fields = [
        ("message_id", Field::Text(&message)),
        ("channel_id", Field::Text(&channel)),
        ("guild_id", Field::Text(&guild)),
        ("reply_to_me", Field::RepliesToMe(replies)),
    ];

    let Some(found) = text_style::style(TextKind::Message, &fields).and_then(|style| style.color)
    else {
        return 0;
    };

    if let Some(color) = unsafe { color.as_mut() } {
        *color = found;
    }

    1
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn patch_color(state: *mut LuaState, field: &str) -> Option<u32> {
    read_color(&mut unsafe { Lua::from_raw(state) }, field)
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn patch_number(
    state: *mut LuaState,
    field: &str,
    minimum: f64,
    maximum: f64,
) -> Option<f64> {
    read_number(
        &mut unsafe { Lua::from_raw(state) },
        field,
        minimum,
        maximum,
    )
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn patch_quad(state: *mut LuaState, field: &str) -> Option<[f32; 4]> {
    read_quad(&mut unsafe { Lua::from_raw(state) }, field)
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn read_node_patch(state: *mut LuaState, patch: &mut AstralNodePatch) {
    read_patch(&mut unsafe { Lua::from_raw(state) }, patch);
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn push_snowflake_field(state: *mut LuaState, field: &str, value: u64) {
    snowflake_field(&mut unsafe { Lua::from_raw(state) }, field, value);
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn push_target_author(state: *mut LuaState, target: &AstralPatchTarget) {
    target_author(&mut unsafe { Lua::from_raw(state) }, target);
}

/// # Safety
///
/// `state` must be a live Lua state with a table on top of its stack.
pub unsafe fn push_target_channel(state: *mut LuaState, target: &AstralPatchTarget) {
    target_channel(&mut unsafe { Lua::from_raw(state) }, target);
}

/// `field` of the table on top of the stack as a `0xAARRGGBB` color.
pub fn read_color(lua: &mut Lua, field: &str) -> Option<u32> {
    lua.get_field(-1, field);
    let value = lua.to_integer(-1);
    let valid = lua.is_integer(-1) && (0..=i64::from(u32::MAX)).contains(&value);
    lua.pop(1);

    valid.then_some(value as u32)
}

/// `field` of the table on top of the stack as a finite number within `minimum..=maximum`.
pub fn read_number(lua: &mut Lua, field: &str, minimum: f64, maximum: f64) -> Option<f64> {
    lua.get_field(-1, field);
    let value = lua.to_number(-1);
    let valid = lua.is_number(-1) && value.is_finite() && (minimum..=maximum).contains(&value);
    lua.pop(1);

    valid.then_some(value)
}

/// `field` of the table on top of the stack as four edges, from one number or a list of four.
pub fn read_quad(lua: &mut Lua, field: &str) -> Option<[f32; 4]> {
    lua.get_field(-1, field);
    let mut quad = [0f32; 4];
    let mut valid = false;

    if lua.is_number(-1) {
        let value = lua.to_number(-1);
        valid = value.is_finite() && (-64.0..=64.0).contains(&value);
        quad = [value as f32; 4];
    } else if lua.is_table(-1) && lua.len(-1) == EDGE_COUNT {
        valid = true;

        for (index, slot) in quad.iter_mut().enumerate() {
            lua.raw_get_index(-1, index as i64 + 1);

            let value = if lua.is_number(-1) {
                lua.to_number(-1)
            } else {
                f64::NAN
            };

            valid = valid && value.is_finite() && (-64.0..=64.0).contains(&value);
            *slot = value as f32;
            lua.pop(1);
        }
    }

    lua.pop(1);

    valid.then_some(quad)
}

fn flag_field(lua: &mut Lua, field: &str) -> bool {
    lua.get_field(-1, field);
    let flag = lua.to_bool(-1);
    lua.pop(1);

    flag
}

/// Reads the node patch in the table on top of the stack into `patch`.
pub fn read_patch(lua: &mut Lua, patch: &mut AstralNodePatch) {
    if let Some(color) = read_color(lua, "background") {
        patch.background = color;
        patch.fields |= PATCH_BACKGROUND;
    }

    if let Some(radius) = read_number(lua, "radius", 0.0, 64.0) {
        patch.radius = radius;
        patch.fields |= PATCH_RADIUS;
    }

    if let Some(opacity) = read_number(lua, "opacity", 0.0, 1.0) {
        patch.opacity = opacity;
        patch.fields |= PATCH_OPACITY;
    }

    if let Some(padding) = read_quad(lua, "padding") {
        patch.padding = padding;
        patch.fields |= PATCH_PADDING;
    }

    if let Some(margin) = read_quad(lua, "margin") {
        patch.margin = margin;
        patch.fields |= PATCH_MARGIN;
    }

    if let Some(border) = read_color(lua, "border_color") {
        patch.border_color = border;

        if let Some(width) = read_number(lua, "border_width", 0.0, 8.0) {
            patch.border_width = width;
            patch.fields |= PATCH_BORDER;
        }
    }

    if let Some(color) = read_color(lua, "text_color") {
        patch.text_color = color;
        patch.fields |= PATCH_TEXT_COLOR;
    }

    if let Some(scale) = read_number(lua, "text_scale", 0.5, 3.0) {
        patch.text_scale = scale;
        patch.fields |= PATCH_TEXT_SCALE;
    }

    if let Some(scale) = read_number(lua, "size_scale", 0.25, 3.0) {
        patch.size_scale = scale;
        patch.fields |= PATCH_SIZE_SCALE;
    }

    for (field, flag) in [
        ("hidden", PATCH_HIDDEN),
        ("reverse", PATCH_REVERSE),
        ("no_holes", PATCH_NO_HOLES),
        ("selectable", PATCH_SELECTABLE),
        ("see_through", PATCH_SEE_THROUGH),
    ] {
        if flag_field(lua, field) {
            patch.fields |= flag;
        }
    }

    lua.get_field(-1, "gradient");

    if lua.is_table(-1) {
        read_gradient(lua, patch);
    }

    lua.pop(1);
    lua.get_field(-1, "label");

    if lua.is_table(-1) {
        read_label(lua, patch);
    }

    lua.pop(1);
}

fn read_label(lua: &mut Lua, patch: &mut AstralNodePatch) {
    lua.get_field(-1, "text");

    if lua.is_string(-1)
        && let Some(text) = lua
            .bytes(-1)
            .filter(|text| text.len() < patch.label_text.len())
    {
        write_text(&mut patch.label_text, &String::from_utf8_lossy(text));
        patch.fields |= PATCH_LABEL_TEXT;
    }

    lua.pop(1);

    if let Some(color) = read_color(lua, "color") {
        patch.label_color = color;
        patch.fields |= PATCH_LABEL_COLOR;
    }

    if let Some(tint) = read_color(lua, "tint") {
        patch.label_tint = tint;
        patch.fields |= PATCH_LABEL_TINT;
    }
}

fn read_gradient(lua: &mut Lua, patch: &mut AstralNodePatch) {
    let angle = read_number(lua, "angle", -360.0, 360.0).unwrap_or(GRADIENT_ANGLE);
    lua.get_field(-1, "colors");

    if lua.is_table(-1) {
        let length = lua.len(-1).clamp(0, PATCH_GRADIENT_STOPS as i64);

        for index in 1..=length {
            lua.raw_get_index(-1, index);
            let value = lua.to_integer(-1);

            if lua.is_integer(-1) && (0..=i64::from(u32::MAX)).contains(&value) {
                patch.gradient_stops[patch.gradient_count as usize] = value as u32;
                patch.gradient_count += 1;
            }

            lua.pop(1);
        }
    }

    lua.pop(1);

    if patch.gradient_count == 1 {
        patch.gradient_stops[1] = patch.gradient_stops[0];
        patch.gradient_count = 2;
    }

    if patch.gradient_count >= 2 {
        patch.gradient_angle = angle;
        patch.fields |= PATCH_GRADIENT;
    }
}

/// Sets `field` to the snowflake `value` in the table on top of the stack, unless it is zero.
pub fn snowflake_field(lua: &mut Lua, field: &str, value: u64) {
    if value != 0 {
        lua.set_text(field, &value.to_string());
    }
}

/// Sets `author_id` for `target`, looking the author up by message when the target has none.
pub fn target_author(lua: &mut Lua, target: &AstralPatchTarget) {
    if target.author_id != 0 || target.message_id == 0 {
        snowflake_field(lua, "author_id", target.author_id);
        return;
    }

    let message = target.message_id.to_string();

    let channel = if target.channel_id != 0 {
        target.channel_id.to_string()
    } else {
        resolve_channel(0, &message)
    };

    let author = message_author(&channel, &message);
    lua.set_optional("author_id", &author);
}

/// Sets `channel_id` for `target`, looking the channel up by message when the target has none.
pub fn target_channel(lua: &mut Lua, target: &AstralPatchTarget) {
    if target.channel_id != 0 {
        snowflake_field(lua, "channel_id", target.channel_id);
        return;
    }

    if target.message_id == 0 {
        return;
    }

    if let Some(channel) = crate::discord::cache::message_channel(&target.message_id.to_string())
        .filter(|channel| !channel.is_empty())
    {
        lua.set_text("channel_id", &channel);
    }
}
