use crate::enums::{Event, SheetItemType, Target};
use crate::handle::Lua;
use crate::host::commands::Command;
use crate::plugins::capability::Capability;
use crate::plugins::storage::Place;
use crate::support::question::{DateMode, DateQuestion, Detail, Question};
use core::ffi::c_int;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use astral_pluto_vm::marks;
use serde_json::{Value, json};

use crate::api::{self as lua, Mode, NOREF};

use crate::host::api::Outcome;
use crate::host::authorize::{self, Access};
use crate::host::controls;
use crate::host::exceptions;
use crate::host::gateway_events;
use crate::host::permission_prompt::Decision;
use crate::host::platform_call::Call;
use crate::host::registrations::{self, Registration};
use crate::host::required_hooks::RequiredHook;
use crate::host::rules::{PatchRule, TextRule};
use crate::host::sent_frames;
use crate::support::address::{Address, host_of, is_https, same_origin};
use crate::support::interactions::EPHEMERAL;
use crate::wire::uploads;

use crate::host::{
    self as host, NoticeTone, OutgoingTransform, Platform, Plugin, SettingsButton, SettingsNotice,
    Switch, TextSetting,
};

pub fn snowflake_text(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit())
}

const DISCORD_BODY_LIMIT: usize = 1 << 20;
const MESSAGE_ACTION_LABEL_LIMIT: usize = 63;
const MOST_TEXT_RULES: usize = 32;

/// The running plugin, detached from the handle's borrow so host bodies can keep using `lua`.
/// Every host function runs on a plugin state, so the pointer is live for the whole call.
fn me(lua: &Lua) -> &'static mut Plugin {
    unsafe { &mut *host::plugin_of(lua) }
}

/// The first `limit` letters, so a text in any script may be as long as an English one.
fn clip(text: &str, limit: usize) -> String {
    text.char_indices()
        .nth(limit)
        .map_or(text, |(end, _)| &text[..end])
        .to_owned()
}

/// How many letters a text has, however many bytes its script needs for each.
pub fn letters(text: &[u8]) -> usize {
    String::from_utf8_lossy(text).chars().count()
}

fn field_string(lua: &mut Lua, index: c_int, name: &str) -> String {
    lua.get_field(index, name);

    let value = if lua.is_string(-1) {
        lua.text(-1).unwrap_or_default()
    } else {
        String::new()
    };

    lua.pop(1);

    value
}

fn field_number(lua: &mut Lua, index: c_int, name: &str, fallback: f64) -> f64 {
    lua.get_field(index, name);

    let value = if lua.is_number(-1) {
        lua.to_number(-1)
    } else {
        fallback
    };

    lua.pop(1);

    value
}

fn push_number(lua: &mut Lua, value: f64) {
    if value == value.floor() && value.abs() < 9.0e15 {
        lua.push_integer(value as i64);
    } else {
        lua.push_number(value);
    }
}

fn push_flag(lua: &mut Lua, flag: bool) -> Outcome {
    lua.push_bool(flag);

    Ok(1)
}

pub fn log(lua: &mut Lua) -> Outcome {
    let top = lua.top();
    let mut parts = Vec::new();

    for index in 1..=top {
        parts.push(lua.display(index));
    }

    let line = format!("{}: {}", me(lua).identifier(), parts.join(" "));
    crate::support::log::log(crate::support::log::INFO, "plugin", &line);
    host::developer_log(&line);

    if !me(lua).signed {
        host::activity::logged(me(lua).identifier(), &parts.join(" "));
    }

    Ok(0)
}

fn translation_key(lua: &mut Lua) -> Result<String, String> {
    if lua.kind(1) != lua::Type::Number {
        return lua.check_text(1);
    }

    let id = lua.check_integer(1)?;

    me(lua)
        .string_key(id)
        .ok_or_else(|| format!("astral.i18n.t: no string has id {id}"))
}

fn placeholder_values(lua: &mut Lua) -> Vec<(String, String)> {
    let mut values = Vec::new();

    if lua.is_table(2) {
        lua.push_nil();

        while lua.next(2) {
            if lua.kind(-2) == lua::Type::String {
                let name = lua.text(-2).unwrap_or_default();
                let text = lua.display(-1);
                values.push((name, text));
            }

            lua.pop(1);
        }
    }

    values
}

pub fn translate(lua: &mut Lua) -> Outcome {
    let key = translation_key(lua)?;
    let values = placeholder_values(lua);
    let text = me(lua).translate(&key, &values);
    lua.push_str(&text);

    Ok(1)
}

fn display_language() -> String {
    super::host()
        .config
        .preferred_languages
        .first()
        .cloned()
        .unwrap_or_else(|| crate::plugins::package::STRING_ID_LOCALE.to_owned())
}

fn optional_field_integer(lua: &mut Lua, index: c_int, field: &str) -> Option<i64> {
    if !lua.is_table(index) {
        return None;
    }

    lua.get_field(index, field);
    let value = lua.integer(-1);
    lua.pop(1);
    value
}

fn optional_field_text(lua: &mut Lua, index: c_int, field: &str) -> Option<String> {
    if !lua.is_table(index) {
        return None;
    }

    lua.get_field(index, field);
    let value = lua.text(-1);
    lua.pop(1);
    value
}

pub fn format_number(lua: &mut Lua) -> Outcome {
    lua.check_type(1, lua::Type::Number)?;
    let value = lua.to_number(1);
    let fraction = optional_field_integer(lua, 2, "fraction")
        .map(|digits| {
            usize::try_from(digits).map_err(|_| "astral.i18n.number: fraction is 0 or more")
        })
        .transpose()?;

    match crate::support::locale_format::format_number(&display_language(), value, fraction) {
        Some(text) => lua.push_str(&text),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn fold_text(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    lua.push_str(&crate::support::text_order::fold(&text));

    Ok(1)
}

pub fn compare_text(lua: &mut Lua) -> Outcome {
    let (left, right) = (lua.check_text(1)?, lua.check_text(2)?);
    let order = crate::support::text_order::compare(&display_language(), &left, &right);
    lua.push_integer(order as i64);

    Ok(1)
}

pub fn format_date(lua: &mut Lua) -> Outcome {
    use crate::support::locale_format::DateLength;

    let milliseconds = lua.check_integer(1)?;

    let length = match optional_field_text(lua, 2, "length").as_deref() {
        None | Some("medium") => DateLength::Medium,
        Some("short") => DateLength::Short,
        Some("long") => DateLength::Long,
        Some(other) => {
            return Err(format!(
                "astral.i18n.date: length is short, medium or long, not {other}"
            ));
        }
    };

    let with_time = lua.is_table(2) && lua.table_flag(2, "time");

    match crate::support::locale_format::format_date(
        &display_language(),
        milliseconds,
        length,
        with_time,
        crate::support::locale_format::phone_clock(),
    ) {
        Some(text) => lua.push_str(&text),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn translate_discord(lua: &mut Lua) -> Outcome {
    let key = lua.check_text(1)?;
    let values = placeholder_values(lua);
    let preferred = &super::host().config.preferred_languages;

    match crate::discord::strings::lookup(preferred, &key) {
        Some(text) => lua.push_str(&crate::support::locale::fill_placeholders(
            &display_language(),
            &text,
            &values,
        )),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn shown_string(lua: &mut Lua) -> Outcome {
    let key = lua.check_text(1)?;

    match crate::discord::strings::shown(&super::host().config.preferred_languages, &key) {
        Some(text) => lua.push_str(&text),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn shown_ending(lua: &mut Lua) -> Outcome {
    let key = lua.check_text(1)?;
    let shown = crate::discord::strings::shown(&super::host().config.preferred_languages, &key);

    match shown.as_deref().and_then(crate::discord::strings::ending) {
        Some(ending) => lua.push_str(ending),
        None => lua.push_nil(),
    }

    Ok(1)
}

const MAX_TIMERS: usize = 64;
const MAX_TIMER_DELAY: i64 = 24 * 60 * 60 * 1000;
const MIN_TIMER_INTERVAL: i64 = 16;

fn add_timer(lua: &mut Lua, repeating: bool) -> Outcome {
    let plugin = me(lua);
    let delay = lua.check_integer(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if !(0..=MAX_TIMER_DELAY).contains(&delay) {
        return Err("astral.time: delay is 0 to 86400000 milliseconds".into());
    }

    if plugin.timers.len() >= MAX_TIMERS {
        return Err("astral.time: at most 64 timers per plugin".into());
    }

    let callback = host::Callback::at(lua, plugin, 2);
    let identifier = host::NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);

    let interval = if repeating {
        delay.max(MIN_TIMER_INTERVAL)
    } else {
        0
    };

    plugin.timers.insert(
        identifier,
        crate::host::Timer {
            callback,
            interval,
            delay,
            idle_deadline: None,
        },
    );
    crate::host::timers::schedule(
        core::ptr::from_mut(plugin),
        identifier,
        if repeating { interval } else { delay },
    );
    lua.push_integer(identifier as i64);

    Ok(1)
}

pub fn time_after(lua: &mut Lua) -> Outcome {
    add_timer(lua, false)
}

pub fn time_every(lua: &mut Lua) -> Outcome {
    add_timer(lua, true)
}

const DEFAULT_IDLE_DEADLINE: i64 = 5_000;

pub fn idle(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.check_type(1, lua::Type::Function)?;

    let deadline = if lua.is_none_or_nil(2) {
        DEFAULT_IDLE_DEADLINE
    } else {
        lua.check_integer(2)?
    };

    if !(0..=MAX_TIMER_DELAY).contains(&deadline) {
        return Err("astral.idle: deadline is 0 to 86400000 milliseconds".into());
    }

    if plugin.timers.len() >= MAX_TIMERS {
        return Err("astral.idle: at most 64 timers per plugin".into());
    }

    let callback = host::Callback::at(lua, plugin, 1);
    let identifier = host::NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    let quiet = crate::host::timers::IDLE_QUIET_MS;

    plugin.timers.insert(
        identifier,
        crate::host::Timer {
            callback,
            interval: 0,
            delay: quiet,
            idle_deadline: Some(
                std::time::Instant::now() + std::time::Duration::from_millis(deadline as u64),
            ),
        },
    );
    crate::host::timers::schedule(core::ptr::from_mut(plugin), identifier, quiet);
    lua.push_integer(identifier as i64);

    Ok(1)
}

pub fn time_cancel(lua: &mut Lua) -> Outcome {
    let identifier = lua.check_integer(1)? as u64;

    if let Some(timer) = me(lua).timers.remove(&identifier) {
        lua.release(timer.callback.reference);
    }

    Ok(0)
}

const MAX_CHOICES: i64 = 64;
const MAX_SEARCHABLE_CHOICES: i64 = 256;

fn field_flag(lua: &mut Lua, index: c_int, field: &str) -> bool {
    if !lua.is_table(index) {
        return false;
    }

    lua.get_field(index, field);
    let flag = lua.to_bool(-1);
    lua.pop(1);

    flag
}

fn option_strings(lua: &mut Lua, index: c_int) -> (String, String, String) {
    if !lua.is_table(index) {
        return Default::default();
    }

    (
        field_string(lua, index, "subtitle"),
        field_string(lua, index, "section"),
        field_string(lua, index, "icon"),
    )
}

pub fn settings_switch(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;
    let fallback = lua.to_bool(3);
    let (subtitle, section, icon) = option_strings(lua, 4);

    if key.is_empty() || key.len() > 48 || plugin.switches.len() >= 32 {
        return Err("astral.settings.switch: invalid key".into());
    }

    if !plugin.switches.iter().any(|entry| entry.key == key) {
        let order = plugin.setting_count;
        plugin.setting_count += 1;
        plugin.switches.push(Switch {
            key: key.clone(),
            title: clip(&title, 64),
            subtitle: clip(&subtitle, 120),
            section: clip(&section, 48),
            fallback,
            maximum: 100.0,
            step: 1.0,
            icon: clip(&icon, 64),
            order,
            ..Switch::default()
        });
    }

    let value = host::setting_value(&host::setting_key(plugin, &key))
        .and_then(|value| value.as_bool())
        .unwrap_or(fallback);

    push_flag(lua, value)
}

pub fn ui_composer_button(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;

    if key.is_empty() || key.len() > 48 {
        return Err("astral.ui.composer_button: invalid key".into());
    }

    let label = clip(&lua.check_text(2)?, 64);
    let icon = clip(&lua.check_text(3)?, 64);
    let registered = plugin.composer_buttons.len();

    match plugin
        .composer_buttons
        .iter_mut()
        .find(|entry| entry.key == key)
    {
        Some(entry) => {
            entry.label = label;
            entry.icon = icon;
        }
        None if registered >= 8 => {
            return Err("astral.ui.composer_button: at most 8 buttons per plugin".into());
        }
        None => plugin
            .composer_buttons
            .push(host::ComposerButton { key, label, icon }),
    }

    Ok(0)
}

pub fn ui_composer_in_pill(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let pill = host::composer_in_pill(plugin.identifier(), &key);

    push_flag(lua, pill)
}

pub fn ui_composer_dock_size(lua: &mut Lua) -> Outcome {
    let size = crate::host::arrange::dock_size();
    push_number(lua, size as f64);

    Ok(1)
}

pub fn ui_arrangement(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.ui.arrangement")?;
    let kind = lua.check_text(1)?;
    let items = Value::Array(crate::host::arrange::items(&kind));
    lua.push_json(&items, 0);

    Ok(1)
}

pub fn ui_arrange(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.ui.arrange")?;
    let kind = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Table)?;
    let items = lua
        .to_json(2, 0)
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    crate::host::arrange::set(&kind, &items)
        .map_err(|error| format!("astral.ui.arrange: {error}"))?;

    Ok(0)
}

pub fn settings_button(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;
    lua.check_type(3, lua::Type::Function)?;

    if key.is_empty() || key.len() > 48 {
        return Err("astral.settings.button: invalid key".into());
    }

    let position = match plugin
        .settings_buttons
        .iter()
        .position(|entry| entry.key == key)
    {
        Some(position) => {
            lua.release(plugin.settings_buttons[position].reference);
            position
        }
        None => {
            if plugin.settings_buttons.len() >= 16 {
                return Err("astral.settings.button: at most 16 buttons per plugin".into());
            }

            let order = plugin.setting_count;
            plugin.setting_count += 1;
            plugin.settings_buttons.push(SettingsButton {
                key,
                title: String::new(),
                subtitle: String::new(),
                section: String::new(),
                icon: String::new(),
                detail: String::new(),
                order,
                reference: NOREF,
            });
            plugin.settings_buttons.len() - 1
        }
    };

    let button = &mut plugin.settings_buttons[position];
    button.title = clip(&title, 64);

    if lua.is_table(4) {
        button.subtitle = clip(&field_string(lua, 4, "subtitle"), 120);
        button.section = clip(&field_string(lua, 4, "section"), 48);
        button.icon = clip(&field_string(lua, 4, "icon"), 64);
        button.detail = clip(&field_string(lua, 4, "detail"), 32);
    }

    button.reference = lua.reference_at(3);

    Ok(0)
}

pub fn settings_notice(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;

    if key.is_empty() || key.len() > 48 {
        return Err("astral.settings.notice: invalid key".into());
    }

    let (subtitle, section, tone) = if lua.is_table(3) {
        (
            field_string(lua, 3, "subtitle"),
            field_string(lua, 3, "section"),
            field_string(lua, 3, "tone"),
        )
    } else {
        Default::default()
    };

    let tone =
        NoticeTone::parse(&tone).ok_or("astral.settings.notice: tone is \"info\" or \"danger\"")?;

    let position = match plugin
        .settings_notices
        .iter()
        .position(|entry| entry.key == key)
    {
        Some(position) => position,
        None => {
            if plugin.settings_notices.len() >= 8 {
                return Err("astral.settings.notice: at most 8 notices per plugin".into());
            }

            let order = plugin.setting_count;
            plugin.setting_count += 1;
            plugin.settings_notices.push(SettingsNotice {
                key,
                order,
                ..SettingsNotice::default()
            });
            plugin.settings_notices.len() - 1
        }
    };

    let notice = &mut plugin.settings_notices[position];
    notice.title = clip(&title, 160);
    notice.subtitle = clip(&subtitle, 240);
    notice.section = clip(&section, 48);
    notice.tone = tone;

    Ok(0)
}

pub fn settings_choice(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;
    lua.check_type(3, lua::Type::Table)?;
    let fallback = lua.check_text(4)?;

    let mut entry = Switch {
        key: key.clone(),
        title: clip(&title, 64),
        fallback_choice: fallback.clone(),
        maximum: 100.0,
        step: 1.0,
        ..Switch::default()
    };

    if lua.is_table(5) {
        let (subtitle, section, icon) = option_strings(lua, 5);
        entry.subtitle = clip(&subtitle, 120);
        entry.section = clip(&section, 48);
        entry.icon = clip(&icon, 64);
        entry.searchable = field_flag(lua, 5, "searchable");
        entry.segmented = field_flag(lua, 5, "segmented");
    }

    let count = lua.len(3);

    let limit = if entry.searchable {
        MAX_SEARCHABLE_CHOICES
    } else {
        MAX_CHOICES
    };

    if count <= 0 || count > limit {
        return Err(format!(
            "astral.settings.choice: provide between 1 and {limit} choices"
        ));
    }

    for index in 1..=count {
        lua.raw_get_index(3, index);

        if lua.is_table(-1) {
            let option = crate::host::Option_ {
                value: field_string(lua, -1, "value"),
                title: clip(&field_string(lua, -1, "title"), 96),
                subtitle: clip(&field_string(lua, -1, "subtitle"), 120),
            };

            if option.value.len() > 128 {
                lua.pop(1);
                return Err("astral.settings.choice: a value is longer than 128 bytes".into());
            }

            if !option.value.is_empty() {
                entry.options.push(option);
            }
        }

        lua.pop(1);
    }

    if key.is_empty() || key.len() > 48 || entry.options.is_empty() || plugin.switches.len() >= 32 {
        return Err("astral.settings.choice: invalid choice".into());
    }

    if let Some(existing) = plugin
        .switches
        .iter_mut()
        .find(|existing| existing.key == key)
    {
        existing.options = entry.options;
        existing.title = entry.title;
        existing.subtitle = entry.subtitle;
    } else {
        entry.order = plugin.setting_count;
        plugin.setting_count += 1;
        plugin.switches.push(entry);
    }

    lua.push_str(&setting_text(plugin, &key, &fallback));

    Ok(1)
}

pub fn settings_number(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;
    lua.check_type(3, lua::Type::Table)?;

    let mut entry = Switch {
        key: key.clone(),
        title: clip(&title, 64),
        number: true,
        ..Switch::default()
    };

    entry.minimum = field_number(lua, 3, "min", 0.0);
    entry.maximum = field_number(lua, 3, "max", 100.0);
    entry.step = field_number(lua, 3, "step", 1.0);
    entry.subtitle = clip(&field_string(lua, 3, "subtitle"), 120);
    entry.section = clip(&field_string(lua, 3, "section"), 48);
    entry.icon = clip(&field_string(lua, 3, "icon"), 64);

    let valid = !key.is_empty()
        && key.len() <= 48
        && plugin.switches.len() < 32
        && entry.minimum.is_finite()
        && entry.maximum.is_finite()
        && entry.maximum > entry.minimum
        && entry.step > 0.0
        && (entry.maximum - entry.minimum) / entry.step <= 1000.0;

    if !valid {
        return Err("astral.settings.number: invalid number".into());
    }

    entry.fallback_number =
        host::stepped_number(&entry, field_number(lua, 3, "default", entry.minimum));
    let stored = host::stepped_number(
        &entry,
        host::setting_value(&host::setting_key(plugin, &key))
            .and_then(|value| value.as_f64())
            .unwrap_or(entry.fallback_number),
    );

    if !plugin.switches.iter().any(|existing| existing.key == key) {
        entry.order = plugin.setting_count;
        plugin.setting_count += 1;
        plugin.switches.push(entry);
    }

    push_number(lua, stored);

    Ok(1)
}

fn is_color_text(value: &str) -> bool {
    value.is_empty() || crate::render::swatch::parse_color(value.as_bytes()).is_some()
}

pub fn settings_text(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let key = lua.check_text(1)?;
    let title = lua.check_text(2)?;
    let fallback = lua.check_text(3)?;
    const MAXIMUM: usize = 16384;

    let mut entry = TextSetting {
        key: key.clone(),
        title: clip(&title, 64),
        fallback: fallback.clone(),
        maximum_length: MAXIMUM,
        ..TextSetting::default()
    };

    if lua.is_table(4) {
        let (subtitle, section, icon) = option_strings(lua, 4);
        entry.subtitle = clip(&subtitle, 120);
        entry.section = clip(&section, 48);
        entry.icon = clip(&icon, 64);
        lua.get_field(4, "color");
        entry.color = lua.to_bool(-1);
        lua.pop(1);
        entry.entities = field_string(lua, 4, "entities");

        if !entry.entities.is_empty() && !crate::discord::entities::valid_kind(&entry.entities) {
            return Err(
                "astral.settings.entities: kind must be users, channels, guilds or roles".into(),
            );
        }

        let requested = field_number(lua, 4, "max_length", MAXIMUM as f64);

        if !requested.is_finite()
            || requested < 1.0
            || requested > MAXIMUM as f64
            || requested.floor() != requested
        {
            return Err("astral.settings.text: max_length must be between 1 and 16384".into());
        }

        entry.maximum_length = requested as usize;
    }

    if entry.color {
        entry.maximum_length = 9;
    }

    if key.is_empty()
        || key.len() > 48
        || fallback.len() > entry.maximum_length
        || plugin.text_settings.len() >= 16
    {
        return Err("astral.settings.text: invalid text setting".into());
    }

    if entry.color && !is_color_text(&fallback) {
        return Err("astral.settings.color: default must be empty, #RRGGBB or #AARRGGBB".into());
    }

    let (maximum, color) = (entry.maximum_length, entry.color);

    if !plugin
        .text_settings
        .iter()
        .any(|existing| existing.key == key)
        && !plugin.switches.iter().any(|existing| existing.key == key)
    {
        entry.order = plugin.setting_count;
        plugin.setting_count += 1;
        plugin.text_settings.push(entry);
    }

    let mut value = setting_text(plugin, &key, &fallback);
    host::stored_marks::give_back(lua, Place::Setting, &key);

    if value.len() > maximum || (color && !is_color_text(&value)) {
        value = fallback;
    }

    lua.push_str(&value);

    Ok(1)
}

fn setting_text(plugin: &Plugin, key: &str, fallback: &str) -> String {
    host::setting_value(&host::setting_key(plugin, key))
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| fallback.to_owned())
}

pub fn settings_get(lua: &mut Lua) -> Outcome {
    let key = lua.check_text(1)?;
    let value = host::setting_value(&host::setting_key(me(lua), &key));

    if matches!(value, Some(Value::String(_))) {
        host::stored_marks::give_back(lua, Place::Setting, &key);
    }

    match value {
        Some(Value::Bool(flag)) => lua.push_bool(flag),
        Some(Value::Number(number)) if number.is_i64() => {
            lua.push_integer(number.as_i64().unwrap_or(0))
        }
        Some(Value::Number(number)) => lua.push_number(number.as_f64().unwrap_or(0.0)),
        Some(Value::String(text)) => lua.push_str(&text),
        _ => {
            host::suggestions::missing_setting(me(lua), &key);
            lua.push_value(2);
        }
    }

    Ok(1)
}

pub fn settings_set(lua: &mut Lua) -> Outcome {
    let name = lua.check_text(1)?;

    if name.starts_with(exceptions::SETTING) {
        return Err("astral.settings.set: this setting is the user's own".into());
    }

    let key = host::setting_key(me(lua), &name);

    let value = match lua.kind(2) {
        lua::Type::Boolean => json!(lua.to_bool(2)),
        lua::Type::Number if lua.is_integer(2) => {
            json!(lua.to_integer(2))
        }
        lua::Type::Number => json!(lua.to_number(2)),
        lua::Type::String => json!(String::from_utf8_lossy(lua.bytes(2).unwrap_or_default())),
        _ => return Err("astral.settings.set: unsupported value".into()),
    };

    let is_text = value.is_string();
    host::store(&key, value);

    if is_text {
        host::stored_marks::keep(lua, Place::Setting, &name, marks::current());
    }

    host::refresh_decorations();

    push_flag(lua, exceptions::value(&key).is_some())
}

/// Tells a plugin about a setting that reads differently though nobody changed it: an exception began or ended.
pub fn setting_reads_differently(identifier: &str, key: &str) {
    let Some(plugin) = host::find(identifier) else {
        return;
    };

    let current = unsafe { &*plugin };
    let stored = host::setting_key(current, key);
    let value = host::setting_value(&stored);

    if let Some(entry) = current.switches.iter().find(|entry| entry.key == key) {
        if entry.number {
            let number = value
                .and_then(|value| value.as_f64())
                .unwrap_or(entry.fallback_number);
            let stepped = host::stepped_number(entry, number);
            notify_setting(plugin, key, |lua| push_number(lua, stepped));
        } else if entry.options.is_empty() {
            let on = value
                .and_then(|value| value.as_bool())
                .unwrap_or(entry.fallback);
            notify_setting(plugin, key, |lua| lua.push_bool(on));
        } else {
            let chosen = setting_text(current, key, &entry.fallback_choice);
            notify_setting(plugin, key, |lua| lua.push_str(&chosen));
        }
    } else if let Some(entry) = current.text_settings.iter().find(|entry| entry.key == key) {
        let text = setting_text(current, key, &entry.fallback);
        notify_setting(plugin, key, |lua| lua.push_str(&text));
    }
}

/// Stores what the user chose for a setting, and tells the plugin unless an exception stands in for it.
fn choose(plugin: *mut Plugin, key: &str, value: Value, push_value: impl FnOnce(&mut Lua)) {
    let stored = host::setting_key(unsafe { &*plugin }, key);
    host::store(&stored, value);

    if exceptions::value(&stored).is_none() {
        notify_setting(plugin, key, push_value);
    }
}

fn notify_setting(plugin: *mut Plugin, key: &str, push_value: impl FnOnce(&mut Lua)) {
    let Some(mut lua) = unsafe { &*plugin }.lua() else {
        return;
    };

    lua.get_global("astral");
    lua.get_field(-1, "on_setting");
    lua.remove(-2);

    if lua.is_function(-1) {
        lua.push_str(key);
        push_value(&mut lua);
        host::call(plugin, 2, 0, "on_setting");
    } else {
        lua.pop(1);
    }

    host::refresh_decorations();
}

pub fn set_choice(identifier: &str, key: &str, value: &str) {
    let _held = host::lock();

    let Some(plugin) = host::find(identifier) else {
        return;
    };

    if exceptions::set_value(identifier, key, json!(value)) {
        return;
    }

    choose(plugin, key, json!(value), |lua| lua.push_str(value));
}

pub fn set_number(identifier: &str, key: &str, value: f64) {
    let _held = host::lock();

    let Some(plugin) = host::find(identifier) else {
        return;
    };

    let Some(entry) = (unsafe { &*plugin })
        .switches
        .iter()
        .rev()
        .find(|candidate| candidate.number && candidate.key == exceptions::setting_of(key))
        .cloned()
    else {
        return;
    };

    let stepped = host::stepped_number(&entry, value);

    if exceptions::set_value(identifier, key, json!(stepped)) {
        return;
    }

    let setting = host::setting_key(unsafe { &*plugin }, key);

    if host::stored_number(&setting, entry.fallback_number) == stepped {
        return;
    }

    choose(plugin, key, json!(stepped), |lua| push_number(lua, stepped));
}

pub fn set_switch(identifier: &str, key: &str, on: bool) {
    let _held = host::lock();

    let Some(plugin) = host::find(identifier) else {
        return;
    };

    if exceptions::set_value(identifier, key, json!(on)) {
        return;
    }

    choose(plugin, key, json!(on), |lua| lua.push_bool(on));
}

pub fn press_settings_button(identifier: &str, key: &str) {
    let _held = host::lock();

    let Some(plugin) = host::find(identifier) else {
        return;
    };

    if !unsafe { (*plugin).running() } {
        return;
    }

    let Some(reference) = (unsafe { &*plugin })
        .settings_buttons
        .iter()
        .find(|button| button.key == key && button.reference != NOREF)
        .map(|button| button.reference)
    else {
        return;
    };

    unsafe { host::push_callback(plugin, reference, false) };
    host::call_or_stop(plugin, 0, 0, "settings button");
}

pub fn set_text(identifier: &str, key: &str, value: &str) {
    let _held = host::lock();

    let Some(plugin) = host::find(identifier) else {
        return;
    };

    if unsafe { (*plugin).state.is_none() } {
        return;
    }

    let Some(setting) = (unsafe { &*plugin })
        .text_settings
        .iter()
        .rev()
        .find(|candidate| candidate.key == exceptions::setting_of(key))
        .cloned()
    else {
        return;
    };

    if value.len() > setting.maximum_length
        || (setting.color && !is_color_text(value))
        || exceptions::set_value(identifier, key, json!(value))
    {
        return;
    }

    let stored_key = host::setting_key(unsafe { &*plugin }, key);

    if host::stored_string(&stored_key, &setting.fallback) == value {
        return;
    }

    choose(plugin, key, json!(value), |lua| lua.push_str(value));
}

pub fn show_alert(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiDialogs)?;
    let (title, message) = (lua.check_text(1)?, lua.check_text(2)?);

    if letters(title.as_bytes()) > 120 || letters(message.as_bytes()) > 2048 {
        return Err("astral.ui.alert: text exceeds its limit".into());
    }

    match host::platform(crate::host::platform_call::Call::ShowAlert {
        title: &title,
        message: &message,
    }) {
        Platform::Missing => Err("astral.ui.alert: dialogs are unavailable on this build".into()),
        Platform::Threw => Err("astral.ui.alert: could not show the dialog".into()),
        Platform::Value(_) => Ok(0),
    }
}

fn confirm_text(
    lua: &mut Lua,
    field: &str,
    limit: usize,
    fallback: &str,
) -> Result<String, String> {
    lua.get_field(1, field);

    let value = if lua.is_string(-1) {
        lua.text(-1).unwrap_or_default()
    } else {
        fallback.to_owned()
    };

    lua.pop(1);

    if letters(value.as_bytes()) > limit {
        return Err(format!(
            "astral.ui.confirm: {field} exceeds {limit} characters"
        ));
    }

    Ok(value)
}

fn start_request(
    table: impl FnOnce(&mut Plugin) -> &mut std::collections::BTreeMap<u64, host::Callback>,
    plugin: &mut Plugin,
    lua: &mut Lua,
    index: c_int,
) -> u64 {
    let request = host::next_request();
    let callback = host::Callback::at(lua, plugin, index);
    table(plugin).insert(request, callback);

    request
}

fn abandon_request(
    table: impl FnOnce(&mut Plugin) -> &mut std::collections::BTreeMap<u64, host::Callback>,
    plugin: &mut Plugin,
    lua: &mut Lua,
    request: u64,
) {
    if let Some(callback) = table(plugin).remove(&request) {
        lua.release(callback.reference);
    }
}

fn confirm_details(lua: &mut Lua) -> Result<Vec<Detail>, String> {
    lua.get_field(1, "details");

    let details = if lua.is_table(-1) {
        lua.to_json(-1, 0).unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    lua.pop(1);
    let mut rows = Vec::new();

    for row in details.as_array().into_iter().flatten().take(6) {
        let text = row.get("text").and_then(Value::as_str).unwrap_or_default();

        if text.is_empty() || letters(text.as_bytes()) > 160 {
            return Err(
                "astral.ui.confirm: each detail needs text of at most 160 characters".into(),
            );
        }

        let icon = row
            .get("icon")
            .and_then(Value::as_str)
            .map(mana_asset)
            .unwrap_or_default();
        rows.push(Detail::new(icon, text));
    }

    Ok(rows)
}

pub fn mana_asset(name: &str) -> String {
    if name.starts_with("res://") {
        return name.to_owned();
    }

    let Some(stem) = name.strip_suffix("Icon").filter(|stem| !stem.is_empty()) else {
        return "res://astral_plug".into();
    };

    let mut asset = String::from("res://ic_mana");
    let characters = stem.as_bytes();

    for (index, &character) in characters.iter().enumerate() {
        let previous_digit = index > 0 && characters[index - 1].is_ascii_digit();

        if character.is_ascii_uppercase() || (character.is_ascii_digit() && !previous_digit) {
            asset.push('_');
        }

        asset.push(character.to_ascii_lowercase() as char);
    }

    asset
}

pub fn confirm(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiDialogs)?;
    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;

    let mut question = Question {
        title: confirm_text(lua, "title", 120, "")?,
        message: confirm_text(lua, "message", 2048, "")?,
        image: confirm_text(lua, "image", 2048, "")?,
        confirm: confirm_text(lua, "confirm", 40, "OK")?,
        cancel: confirm_text(lua, "cancel", 40, "Cancel")?,
        subtitle: confirm_text(lua, "subtitle", 160, "")?,
        icon: confirm_text(lua, "icon", 256, "")?,
        details: confirm_details(lua)?,
        destructive: false,
    };

    lua.get_field(1, "destructive");
    question.destructive = lua.to_bool(-1);
    lua.pop(1);

    if !question.icon.is_empty() {
        question.icon = mana_asset(&question.icon);
    }

    if question.title.is_empty() {
        return Err("astral.ui.confirm: give a title".into());
    }

    if !question.image.is_empty() && !question.image.starts_with("https://") {
        return Err("astral.ui.confirm: image must be an https URL".into());
    }

    host::private_text::check_media_fields(lua, 1, "astral.ui.confirm")?;

    if plugin.confirm_requests.len() >= 4 {
        return Err("astral.ui.confirm: at most 4 open dialogs per plugin".into());
    }

    if !host::platform_has(crate::host::platform_call::Method::Confirm) {
        return Err("astral.ui.confirm: dialogs are unavailable on this build".into());
    }

    let request = start_request(|plugin| &mut plugin.confirm_requests, plugin, lua, 2);

    if !host::platform_flag(crate::host::platform_call::Call::Confirm {
        request,
        question: &question,
    }) {
        abandon_request(|plugin| &mut plugin.confirm_requests, me(lua), lua, request);
        return Err("astral.ui.confirm: could not show the dialog".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

const HOUR_MS: i64 = 3_600_000;

pub fn add_to_calendar(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiDialogs)?;
    lua.check_type(1, lua::Type::Table)?;
    let title = confirm_text(lua, "title", 200, "")?;

    if title.is_empty() {
        return Err("astral.ui.add_to_calendar: title is missing".into());
    }

    let starts_ms = super::api::table_number(lua, 1, "starts_at")
        .ok_or("astral.ui.add_to_calendar: starts_at is missing")? as i64;
    let ends_ms = super::api::table_number(lua, 1, "ends_at")
        .map_or(starts_ms.saturating_add(HOUR_MS), |ends| ends as i64);

    if ends_ms < starts_ms {
        return Err("astral.ui.add_to_calendar: ends_at is before starts_at".into());
    }

    let location = confirm_text(lua, "location", 500, "")?;
    let notes = confirm_text(lua, "notes", 4000, "")?;

    lua.push_bool(host::platform_flag(
        crate::host::platform_call::Call::AddToCalendar {
            title: &title,
            starts_ms,
            ends_ms,
            location: &location,
            notes: &notes,
        },
    ));

    Ok(1)
}

pub fn pick_date(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiDialogs)?;
    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;

    let number = |lua: &mut Lua, field: &str| {
        lua.get_field(1, field);
        let value = lua.is_number(-1).then(|| lua.to_number(-1) as i64);
        lua.pop(1);
        value
    };

    let mode = confirm_text(lua, "mode", 16, "date")?;

    let Some(mode) = DateMode::named(&mode) else {
        return Err("astral.ui.pick_date: mode is date, time or datetime".into());
    };

    let question = DateQuestion {
        title: confirm_text(lua, "title", 120, "")?,
        mode,
        initial: number(lua, "initial"),
        minimum: number(lua, "minimum"),
        maximum: number(lua, "maximum"),
    };

    if plugin.date_requests.len() >= 2 {
        return Err("astral.ui.pick_date: at most 2 open pickers per plugin".into());
    }

    if !host::platform_has(crate::host::platform_call::Method::PickDate) {
        return Err("astral.ui.pick_date: date pickers are unavailable on this build".into());
    }

    let request = start_request(|plugin| &mut plugin.date_requests, plugin, lua, 2);

    if !host::platform_flag(crate::host::platform_call::Call::PickDate {
        request,
        question: &question,
    }) {
        abandon_request(|plugin| &mut plugin.date_requests, me(lua), lua, request);
        return Err("astral.ui.pick_date: could not show the picker".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

const MAX_EDIT_URL: usize = 4096;

pub fn edit_media(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::MediaSave)?;
    let url = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if url.len() > MAX_EDIT_URL || !is_https(&url) {
        return Err("astral.media.edit: give an https image URL".into());
    }

    host::private_text::check_media(lua, lua.marks_at(1), &url, "astral.media.edit")?;

    if !plugin.edit_requests.is_empty() {
        return Err("astral.media.edit: an editor is already open".into());
    }

    if !host::platform_has(crate::host::platform_call::Method::EditMedia) {
        return Err("astral.media.edit: the image editor is unavailable on this build".into());
    }

    let request = start_request(|plugin| &mut plugin.edit_requests, plugin, lua, 2);

    if !host::platform_flag(crate::host::platform_call::Call::EditMedia { request, url: &url }) {
        abandon_request(|plugin| &mut plugin.edit_requests, me(lua), lua, request);
        return Err("astral.media.edit: could not open the editor".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

const MAX_SHARED_BYTES: u64 = 64 << 20;
const MAX_SHARED_NAME: usize = 128;
const DISCORD_MEDIA_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

fn shared_file_name(name: &str) -> Option<String> {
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

    (!cleaned.is_empty()).then(|| cleaned.chars().take(MAX_SHARED_NAME).collect())
}

fn download_shared_file(request: u64, url: &str, name: &str) -> bool {
    let Some(bytes) = crate::network::http::fetch_https(url, MAX_SHARED_BYTES) else {
        return false;
    };

    let folder = crate::support::os::temporary_folder()
        .join("astral-shares")
        .join(request.to_string());
    let path = folder.join(name);

    if std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, bytes))
        .is_err()
    {
        return false;
    }

    host::platform_flag(crate::host::platform_call::Call::ShareText {
        text: &format!("file://{}", path.display()),
    })
}

pub fn share_file(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::MediaOffer)?;
    let url = lua.check_text(1)?;
    let name = lua.check_text(2)?;
    lua.check_type(3, lua::Type::Function)?;

    if url.len() > MAX_EDIT_URL || !is_https(&url) {
        return Err("astral.ui.share_file: give an https URL".into());
    }

    host::private_text::check_media(lua, lua.marks_at(1), &url, "astral.ui.share_file")?;

    let discord_media = DISCORD_MEDIA_HOSTS.contains(&host_of(&url).as_str());
    let reachable = (discord_media && lua.has_permission(Capability::NetDiscord))
        || lua.require_permission(Capability::Network).is_ok();

    if !reachable {
        return Err("astral.ui.share_file: needs network, or net.discord for Discord media".into());
    }

    let Some(name) = shared_file_name(&name) else {
        return Err("astral.ui.share_file: give a file name".into());
    };

    let request = start_request(|plugin| &mut plugin.file_shares, plugin, lua, 3);
    crate::support::executor::spawn(move || {
        let shared = download_shared_file(request, &url, &name);
        crate::host::complete_file_share(request, shared);
    });
    lua.push_integer(request as i64);

    Ok(1)
}

const MAX_CONVERTED_BYTES: u64 = 25 << 20;

fn converted_image(url: &str) -> Option<crate::render::convert::Converted> {
    let bytes = crate::network::http::fetch_https(url, MAX_CONVERTED_BYTES)?;

    crate::render::convert::to_png(&bytes)
}

pub fn convert_image(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let url = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if url.len() > MAX_EDIT_URL || !is_https(&url) {
        return Err("astral.image.convert: give an https URL".into());
    }

    host::private_text::check_media(lua, lua.marks_at(1), &url, "astral.image.convert")?;

    let discord_media = DISCORD_MEDIA_HOSTS.contains(&host_of(&url).as_str());
    let reachable = (discord_media && lua.has_permission(Capability::NetDiscord))
        || lua.require_permission(Capability::Network).is_ok();

    if !reachable {
        return Err("astral.image.convert: needs network, or net.discord for Discord media".into());
    }

    let request = start_request(|plugin| &mut plugin.image_conversions, plugin, lua, 2);
    crate::support::executor::spawn(move || {
        let converted = converted_image(&url);
        crate::host::complete_image_conversion(request, converted);
    });
    lua.push_integer(request as i64);

    Ok(1)
}

const MAX_PIXEL_SIDE: i64 = 256;

pub fn image_pixels(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let bytes = lua.check_bytes(1)?.to_vec();
    let side = lua.check_integer(2)?;
    lua.check_type(3, lua::Type::Function)?;

    if !(1..=MAX_PIXEL_SIDE).contains(&side) {
        return Err(format!(
            "astral.image.pixels: size is 1 to {MAX_PIXEL_SIDE}"
        ));
    }

    if bytes.len() as u64 > MAX_CONVERTED_BYTES {
        return Err("astral.image.pixels: the image exceeds 25 MB".into());
    }

    let request = start_request(|plugin| &mut plugin.image_conversions, plugin, lua, 3);
    crate::support::executor::spawn(move || {
        let pixels = crate::render::convert::to_rgba(&bytes, side as u32);
        crate::host::complete_image_conversion(request, pixels);
    });
    lua.push_integer(request as i64);

    Ok(1)
}

fn sheet_spec(lua: &mut Lua, index: c_int, function: &str) -> Result<Value, String> {
    lua.check_type(index, lua::Type::Table)?;

    let Some(mut spec) = (lua.to_json(index, 0)).filter(Value::is_object) else {
        return Err(format!("{function}: give a sheet table"));
    };

    host::private_text::check_media_fields(lua, index, function)?;

    super::sheet_text::resolve_rich_text(&mut spec);

    if crate::json::encoded_length(&spec) > 256 * 1024 {
        return Err(format!("{function}: the sheet exceeds 256 KiB"));
    }

    match web_items(&spec) {
        WebItems::None => {}
        WebItems::Insecure => {
            return Err(format!("{function}: a web item needs an https url or html"));
        }
        WebItems::Valid => lua
            .require_permission(Capability::Network)
            .map_err(|error| {
                format!("{function}: web items need the network permission ({error})")
            })?,
    }

    Ok(spec)
}

#[derive(PartialEq, Eq)]
enum WebItems {
    None,
    Valid,
    Insecure,
}

fn valid_web_item(item: &Value) -> bool {
    let html = item["html"].as_str().is_some_and(|html| !html.is_empty());
    let url = item["url"]
        .as_str()
        .is_some_and(|url| url.starts_with("https://"));

    html || url
}

fn web_items(value: &Value) -> WebItems {
    let mut found = WebItems::None;
    let mut pending = vec![value];

    while let Some(current) = pending.pop() {
        match current {
            Value::Array(items) => pending.extend(items),
            Value::Object(fields) => {
                if fields.get("type").and_then(Value::as_str) == Some(SheetItemType::Web.value()) {
                    if !valid_web_item(current) {
                        return WebItems::Insecure;
                    }

                    found = WebItems::Valid;
                }

                pending.extend(fields.values());
            }
            _ => {}
        }
    }

    found
}

fn sheet_id(lua: &mut Lua, function: &str) -> Result<u64, String> {
    let value = lua.check_integer(1)?;
    let sheet = if value > 0 { value as u64 } else { 0 };

    if !me(lua).sheets.contains_key(&sheet) {
        return Err(format!("{function}: that sheet is not open"));
    }

    Ok(sheet)
}

pub fn open_sheet(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiDialogs)?;
    let spec = sheet_spec(lua, 1, "astral.ui.sheet")?;
    lua.check_type(2, lua::Type::Function)?;

    if plugin.sheets.len() >= 4 {
        return Err("astral.ui.sheet: at most 4 open sheets per plugin".into());
    }

    if !host::platform_has(crate::host::platform_call::Method::OpenSheet) {
        return Err("astral.ui.sheet: sheets are unavailable on this build".into());
    }

    let sheet = start_request(|plugin| &mut plugin.sheets, plugin, lua, 2);

    if !host::platform_flag(crate::host::platform_call::Call::OpenSheet { sheet, spec: &spec }) {
        abandon_request(|plugin| &mut plugin.sheets, me(lua), lua, sheet);
        return Err("astral.ui.sheet: could not show the sheet".into());
    }

    lua.push_integer(sheet as i64);

    Ok(1)
}

pub fn update_sheet(lua: &mut Lua) -> Outcome {
    let sheet = sheet_id(lua, "astral.ui.sheet_update")?;
    let spec = sheet_spec(lua, 2, "astral.ui.sheet_update")?;
    host::platform(crate::host::platform_call::Call::UpdateSheet { sheet, spec: &spec });

    Ok(0)
}

pub fn close_sheet(lua: &mut Lua) -> Outcome {
    let sheet = sheet_id(lua, "astral.ui.sheet_close")?;
    host::platform(crate::host::platform_call::Call::CloseSheet { sheet });

    Ok(0)
}

fn toast_spec(lua: &mut Lua, index: c_int, function: &str) -> Result<Value, String> {
    lua.check_type(index, lua::Type::Table)?;

    let Some(spec) = (lua.to_json(index, 0)).filter(Value::is_object) else {
        return Err(format!("{function}: give a toast table"));
    };

    host::private_text::check_media_fields(lua, index, function)?;

    if crate::json::encoded_length(&spec) > 8 * 1024 {
        return Err(format!("{function}: the toast exceeds 8 KiB"));
    }

    Ok(spec)
}

fn toast_id(lua: &mut Lua) -> Result<Option<u64>, String> {
    let value = lua.check_integer(1)?;
    let toast = if value > 0 { value as u64 } else { 0 };

    Ok(me(lua).toasts.contains_key(&toast).then_some(toast))
}

pub fn show_toast(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiToasts)?;
    let spec = toast_spec(lua, 1, "astral.toasts.show")?;
    lua.check_type(2, lua::Type::Function)?;

    if plugin.toasts.len() >= 8 {
        return Err("astral.toasts.show: at most 8 toasts per plugin".into());
    }

    let toast = start_request(|plugin| &mut plugin.toasts, plugin, lua, 2);
    host::platform(crate::host::platform_call::Call::ShowToast { toast, spec: &spec });
    lua.push_integer(toast as i64);

    Ok(1)
}

pub fn update_toast(lua: &mut Lua) -> Outcome {
    let Some(toast) = (toast_id(lua))? else {
        return Ok(0);
    };

    let spec = toast_spec(lua, 2, "astral.toasts.update")?;
    host::platform(crate::host::platform_call::Call::ShowToast { toast, spec: &spec });

    Ok(0)
}

pub fn close_toast(lua: &mut Lua) -> Outcome {
    let Some(toast) = (toast_id(lua))? else {
        return Ok(0);
    };

    host::platform(crate::host::platform_call::Call::CloseToast { toast });

    Ok(0)
}

pub fn web_inject(lua: &mut Lua) -> Outcome {
    use crate::host::web_scripts::{
        MAX_HOSTS, MAX_SCRIPT_BYTES, MAX_SCRIPTS, WebScript, valid_host,
    };

    lua.require_declared(Capability::WebInject)?;
    lua.check_type(1, lua::Type::Table)?;
    let options = lua.to_json(1, 0).unwrap_or(Value::Null);
    let hosts: Vec<String> = options
        .get("hosts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_ascii_lowercase)
        .collect();

    if hosts.is_empty() || hosts.len() > MAX_HOSTS || !hosts.iter().all(|host| valid_host(host)) {
        return Err(format!(
            "astral.web.inject: hosts must be 1 to {MAX_HOSTS} domain names"
        ));
    }

    let Some(script) = options
        .get("script")
        .and_then(Value::as_str)
        .filter(|script| !script.is_empty())
    else {
        return Err("astral.web.inject: script is required".into());
    };

    if script.len() > MAX_SCRIPT_BYTES {
        return Err(format!(
            "astral.web.inject: script must be no larger than {} KiB",
            MAX_SCRIPT_BYTES >> 10
        ));
    }

    let plugin = me(lua);

    if plugin.web_scripts.len() >= MAX_SCRIPTS {
        return Err(format!(
            "astral.web.inject: at most {MAX_SCRIPTS} scripts per plugin"
        ));
    }

    plugin.web_scripts.push(WebScript {
        hosts,
        script: script.to_owned(),
    });

    Ok(0)
}

/// The accessibility id in the first argument, and whether it is only the start of one.
fn wanted_control(lua: &mut Lua, call: &str) -> Result<(String, bool), String> {
    let raw = lua.check_bytes(1)?;

    if raw.is_empty() || raw.len() > 128 {
        return Err(format!("{call}: identifiers are 1 to 128 characters"));
    }

    let mut wanted = String::from_utf8_lossy(raw).into_owned();
    let prefix = wanted.ends_with('*');

    if prefix {
        wanted.pop();
    }

    if wanted.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(format!("{call}: identifier has control characters"));
    }

    Ok((wanted, prefix))
}

pub fn send_event(lua: &mut Lua) -> Outcome {
    use crate::wire::send_event::Wanted;

    lua.require_permission(Capability::UiPress)?;

    let wanted = if lua.kind(1) == lua::Type::String {
        let (identifier, is_prefix) = wanted_control(lua, "astral.ui.send_event")?;
        Wanted::Identifier {
            identifier,
            is_prefix,
        }
    } else {
        Wanted::Node(node_at(lua, 1).map_err(|problem| format!("astral.ui.send_event: {problem}"))?)
    };
    let event = lua.check_text(2)?;

    let payload = if lua.kind(3) == lua::Type::Table {
        lua.to_json(3, 0).unwrap_or(Value::Bool(false))
    } else {
        Value::Null
    };

    push_sent(
        lua,
        crate::wire::send_event::send(&wanted, &event, &payload),
    )
}

const MESSAGE_ACTS: [&str; 6] = [
    "reply",
    "edit",
    "add_reaction",
    "copy_text",
    "view_profile",
    "message_actions",
];

fn push_sent(lua: &mut Lua, sent: Result<(), crate::wire::send_event::Refusal>) -> Outcome {
    match sent {
        Ok(()) => push_flag(lua, true),
        Err(refusal) => {
            lua.push_bool(false);
            lua.push_str(refusal.value());

            Ok(2)
        }
    }
}

pub fn act_on_message(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiPress)?;
    let message = lua.check_text(1)?;
    let action = lua.check_text(2)?;

    let Ok(message) = message.parse() else {
        return Err("astral.messages.act: message_id must be a message's id".into());
    };

    if !MESSAGE_ACTS.contains(&action.as_str()) {
        return Err("astral.messages.act: action must be an astral.MessageAct".into());
    }

    push_sent(
        lua,
        crate::wire::send_event::act_on_message(message, &action),
    )
}

pub fn press_node(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiPress)?;
    let (wanted, prefix) = wanted_control(lua, "astral.ui.press")?;
    let after = press_offset(lua)?;
    let label = press_label(lua)?;

    push_flag(
        lua,
        host::platform_flag(crate::host::platform_call::Call::PressNode {
            wanted: &wanted,
            prefix,
            after,
            label: &label,
        }),
    )
}

const MAX_PRESS_LABEL: usize = 128;

fn press_label(lua: &mut Lua) -> Result<String, String> {
    if lua.kind(2) != lua::Type::Table {
        return Ok(String::new());
    }

    let key = field_string(lua, 2, "string");
    let label = (!key.is_empty())
        .then(|| crate::discord::strings::shown(&super::host().config.preferred_languages, &key))
        .flatten()
        .unwrap_or_else(|| field_string(lua, 2, "label"));

    if letters(label.as_bytes()) > MAX_PRESS_LABEL {
        return Err("astral.ui.press: label is up to 128 characters".into());
    }

    Ok(label)
}

const MAX_PRESS_OFFSET: f64 = 32.0;

fn press_offset(lua: &mut Lua) -> Result<f64, String> {
    if lua.kind(2) != lua::Type::Table {
        return Ok(0.0);
    }

    let after = field_number(lua, 2, "after", 0.0);

    if after.fract() != 0.0 || !(0.0..=MAX_PRESS_OFFSET).contains(&after) {
        return Err("astral.ui.press: after is a whole number from 0 to 32".into());
    }

    Ok(after)
}

/// The newest node on screen that a selector stands for.
/// The newest drawn node of a selector, or nil and true while nobody can tell.
pub fn drawn_node(lua: &mut Lua) -> Outcome {
    use crate::wire::patch::Drawn;

    lua.require_permission(Capability::UiPatch)?;

    let wanted = crate::host::NodePatch {
        prefix: lua.check_text(1)?,
        kind: lua.opt_text(2, "")?,
        reference: NOREF,
        rule: None,
        event: None,
    };

    match crate::wire::patch::newest_drawn(|identifier, kind| wanted.covers(identifier, kind)) {
        Drawn::Node(node) => lua.push_integer(node.into()),
        Drawn::Nothing => lua.push_nil(),
        Drawn::Busy => {
            lua.push_nil();
            lua.push_bool(true);
            return Ok(2);
        }
    }

    Ok(1)
}

const NODE_METATABLE: &str = "astral.ui.node";

pub fn view_node(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiPatch)?;
    let id = lua.check_integer(1)?;

    let Some(id) = i32::try_from(id)
        .ok()
        .filter(|id| crate::wire::children::node_record(*id).is_some())
    else {
        lua.push_nil();
        return Ok(1);
    };

    lua.create_table(0, 4);
    lua.push_integer(id.into());
    lua.set_field(-2, "id");
    push_node_metatable(lua);
    lua.set_metatable(-2);

    Ok(1)
}

fn push_node_metatable(lua: &mut Lua) {
    if lua.new_metatable(NODE_METATABLE) {
        lua.push_function(node_field);
        lua.set_field(-2, "__index");
    }
}

fn load_node_record(lua: &mut Lua, id: i32) {
    let Some(record) = crate::wire::children::node_record(id) else {
        return;
    };

    for (key, value) in [
        ("type", &record.kind),
        ("identifier", &record.identifier),
        ("label", &record.label),
        ("text", &record.text),
    ] {
        if !value.is_empty() {
            lua.push_str(value);
            lua.set_field(1, key);
        }
    }
}

fn load_node_links(lua: &mut Lua, id: i32, key: &str) {
    if key == "parent" {
        if let Some(parent) = crate::wire::children::discord_parent(id) {
            lua.push_integer(parent.into());
            lua.set_field(1, "parent");
        }

        return;
    }

    let children = crate::wire::children::discord_children(id);
    lua.create_table(c_int::try_from(children.len()).unwrap_or(0), 0);

    for (position, child) in (1..).zip(children) {
        lua.push_integer(child.into());
        lua.raw_set_index(-2, position);
    }

    lua.set_field(1, "children");
}

fn node_field(lua: &mut Lua) -> Outcome {
    let key = lua.text(2).unwrap_or_default();
    lua.get_field(1, "id");
    let id = i32::try_from(lua.to_integer(-1)).unwrap_or(-1);
    lua.pop(1);

    match key.as_str() {
        "type" | "identifier" | "label" | "text" => load_node_record(lua, id),
        "parent" | "children" => load_node_links(lua, id, &key),
        _ => {}
    }

    lua.push_value(2);
    lua.raw_get(1);

    Ok(1)
}

pub fn last_press(lua: &mut Lua) -> Outcome {
    match super::events::last_press() {
        Some(identifier) => lua.push_str(&identifier),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn media_under(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiInsert)?;
    let identifier = lua.check_text(1)?;
    let found = crate::wire::media::media_under(&identifier);
    lua.create_table(found.len() as c_int, 0);

    for (index, uri) in found.iter().enumerate() {
        lua.push_str(uri);
        lua.raw_set_index(-2, index as i64 + 1);
    }

    Ok(1)
}

pub fn last_message(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMessages)?;

    let (channel, message) = {
        let host = host::host();
        (host.menu_channel, host.menu_message)
    };

    if channel == 0 || message == 0 {
        lua.push_nil();
        return Ok(1);
    }

    lua.create_table(0, 2);
    lua.push_str(&channel.to_string());
    lua.set_field(-2, "channel_id");
    lua.push_str(&message.to_string());
    lua.set_field(-2, "message_id");

    Ok(1)
}

pub fn register_image_rewrite(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiImages)?;
    let prefix = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if !prefix.starts_with("http") {
        return Err("astral.ui.image_rewrite: the prefix must start with http".into());
    }

    if plugin.image_rewriters.len() >= 16 {
        return Err("astral.ui.image_rewrite: at most 16 rewriters per plugin".into());
    }

    let reference = lua.reference_at(2);
    plugin.image_rewriters.push((prefix, reference));

    registrations::keep(lua, plugin, Registration::ImageRewriter(reference))
}

pub fn register_text_transform(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiText)?;
    lua.check_type(1, lua::Type::Function)?;

    if plugin.text_transforms.len() >= 8 {
        return Err("astral.ui.text_transform: at most 8 transforms per plugin".into());
    }

    let reference = lua.reference_at(1);
    plugin.text_transforms.push(reference);
    crate::wire::message_text::astral_wire_invalidate_transforms();
    host::refresh_decorations();

    registrations::keep(lua, plugin, Registration::TextTransform(reference))
}

fn string_field_or(lua: &mut Lua, index: c_int, name: &str, fallback: &str) -> String {
    lua.get_field(index, name);

    let value = if lua.is_string(-1) {
        lua.text(-1).unwrap_or_default()
    } else {
        fallback.to_owned()
    };

    lua.pop(1);

    value
}

pub fn register_command(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::Commands)?;
    lua.check_type(1, lua::Type::Table)?;

    if plugin.commands.len() >= 16 {
        return Err("astral.commands.register: at most 16 commands per plugin".into());
    }

    let command = Command::read(lua)?;

    match plugin
        .commands
        .iter_mut()
        .find(|existing| existing.name == command.name)
    {
        Some(existing) => {
            existing.release(lua);
            *existing = command;
        }
        None => plugin.commands.push(command),
    }

    Ok(0)
}

pub fn unregister_command(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::Commands)?;
    let name = lua.check_text(1)?;

    if let Some(index) = plugin
        .commands
        .iter()
        .position(|command| command.name == name)
    {
        plugin.commands.remove(index).release(lua);
    }

    Ok(0)
}

const MAX_COMMAND_DEPTH: u32 = 4;

thread_local! {
    static COMMAND_DEPTH: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
}

fn command_arguments(lua: &mut Lua) -> Result<Value, String> {
    if lua.is_none_or_nil(2) {
        return Ok(json!([]));
    }

    lua.check_type(2, lua::Type::Table)?;

    let Some(Value::Object(arguments)) = lua.to_json(2, 0) else {
        return Ok(json!([]));
    };

    Ok(Value::Array(
        arguments
            .into_iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect(),
    ))
}

fn command_context(lua: &mut Lua) -> Result<crate::host::http::CommandContext, String> {
    let mut context = crate::host::http::CommandContext {
        channel_id: crate::wire::ids::current_channel().to_string(),
        guild_id: None,
    };

    if lua.is_none_or_nil(3) {
        return Ok(context);
    }

    lua.check_type(3, lua::Type::Table)?;
    let channel = string_field_or(lua, 3, "channel_id", &context.channel_id);
    let guild = string_field_or(lua, 3, "guild_id", "");

    if !snowflake_text(&channel) || !(guild.is_empty() || snowflake_text(&guild)) {
        return Err("astral.commands.execute: channel_id and guild_id must be snowflakes".into());
    }

    context.channel_id = channel;
    context.guild_id = (!guild.is_empty()).then_some(guild);

    Ok(context)
}

pub fn execute_command(lua: &mut Lua) -> Outcome {
    let plugin: *mut Plugin = me(lua);
    lua.require_permission(Capability::Commands)?;
    let name = lua.check_text(1)?;
    let options = command_arguments(lua)?;
    let context = command_context(lua)?;
    let depth = COMMAND_DEPTH.get();

    if depth >= MAX_COMMAND_DEPTH {
        return Err("astral.commands.execute: commands nest more than 4 deep".into());
    }

    COMMAND_DEPTH.set(depth + 1);
    let reply = crate::host::http::execute_for(plugin, &name, &options, &context);
    COMMAND_DEPTH.set(depth);

    match reply? {
        Some(reply) => lua.push_json(&reply, 0),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn list_commands(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Commands)?;
    lua.push_json(&crate::host::http::command_list(), 0);

    Ok(1)
}

pub fn render_image(lua: &mut Lua) -> Outcome {
    let spec = if lua.is_table(1) {
        lua.to_json(1, 0).filter(Value::is_object)
    } else {
        None
    };

    let Some(spec) = spec else {
        return Err("astral.image.render: give a layout table".into());
    };

    let number =
        |name: &str, fallback: f64| spec.get(name).and_then(Value::as_f64).unwrap_or(fallback);

    let (width, height, scale) = (
        number("width", 0.0),
        number("height", 0.0),
        number("scale", 2.0),
    );

    if !(1.0..=2048.0).contains(&width)
        || !(1.0..=4096.0).contains(&height)
        || !(1.0..=3.0).contains(&scale)
    {
        return Err(
            "astral.image.render: width up to 2048, height up to 4096, scale 1 to 3".into(),
        );
    }

    if !spec
        .get("items")
        .and_then(Value::as_array)
        .is_some_and(|items| items.len() <= 2000)
    {
        return Err("astral.image.render: items must be a list of at most 2000 shapes".into());
    }

    let Some(Value::String(png)) =
        host::platform_value(crate::host::platform_call::Call::RenderImage { spec: &spec })
    else {
        return Ok(0);
    };

    let Some(bytes) = crate::host::install::decode_base64(&png) else {
        return Ok(0);
    };

    lua.push_bytes(&bytes);

    Ok(1)
}

pub fn pick_file(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::FilesRead)?;
    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;
    let count = lua.raw_len(1);

    if count == 0 || count > 16 {
        return Err("astral.files.pick: provide between 1 and 16 file extensions".into());
    }

    let mut extensions: Vec<String> = Vec::new();

    for index in 1..=count {
        lua.raw_get_index(1, index as i64);
        let extension = lua.check_text(-1);
        lua.pop(1);
        let mut extension = extension?;

        if extension.starts_with('.') {
            extension.remove(0);
        }

        if extension.is_empty()
            || extension.len() > 16
            || !extension
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'-')
        {
            return Err("astral.files.pick: invalid file extension".into());
        }

        let extension = extension.to_ascii_lowercase();

        if !extensions.contains(&extension) {
            extensions.push(extension);
        }
    }

    if !host::platform_has(crate::host::platform_call::Method::PickFile) {
        return Err("astral.files.pick: file selection is unavailable on this build".into());
    }

    let keeps_handle = lua.kind(3) == lua::Type::Table && {
        lua.get_field(3, "handle");
        let wanted = lua.kind(-1) == lua::Type::Boolean && lua.to_bool(-1);
        lua.pop(1);
        wanted
    };
    let request = start_request(|plugin| &mut plugin.file_picks, plugin, lua, 2);

    if keeps_handle {
        host::picked_files::want(request);
    }

    if !host::platform_flag(crate::host::platform_call::Call::PickFile {
        request,
        extensions: &extensions,
    }) {
        host::picked_files::unwant(request);
        abandon_request(|plugin| &mut plugin.file_picks, me(lua), lua, request);
        return Err("astral.files.pick: could not open the file picker".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

fn cancel_request(
    lua: &mut Lua,
    permission: Capability,
    table: impl FnOnce(&mut Plugin) -> &mut std::collections::BTreeMap<u64, host::Callback>,
    cancel: fn(u64) -> host::platform_call::Call<'static>,
) -> Outcome {
    lua.require_declared(permission)?;
    let value = lua.check_integer(1)?;

    if value <= 0 {
        return push_flag(lua, false);
    }

    let request = value as u64;

    let Some(callback) = table(me(lua)).remove(&request) else {
        return push_flag(lua, false);
    };

    lua.release(callback.reference);

    if host::permission_prompt::drop_held(request) || authorize::forget(request) {
        return push_flag(lua, true);
    }

    let call = cancel(request);

    if !matches!(call, host::platform_call::Call::CancelNetworkRequest { .. })
        || host::shared_gets::leave(request)
    {
        host::platform(call);
    }

    push_flag(lua, true)
}

pub fn release_picked_file(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::FilesRead)?;
    let handle = lua.check_text(1)?;
    let released = host::picked_files::release(me(lua).identifier(), &handle);

    push_flag(lua, released)
}

fn upload_range_field(lua: &mut Lua, field: &str, default: u64) -> Result<u64, String> {
    if lua.is_none_or_nil(3) {
        return Ok(default);
    }

    lua.check_type(3, lua::Type::Table)?;
    lua.get_field(3, field);
    let number = lua.integer(-1);
    let missing = lua.is_none_or_nil(-1);
    lua.pop(1);

    if missing {
        return Ok(default);
    }

    number
        .and_then(|number| u64::try_from(number).ok())
        .ok_or_else(|| {
            format!("astral.files.read_upload: options.{field} must be a whole number from 0")
        })
}

pub fn read_upload(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::FilesRead)?;
    let name = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    let range = uploads::Range {
        offset: upload_range_field(lua, "offset", 0)?,
        length: upload_range_field(lua, "length", uploads::MAX_READ_BYTES)?,
    };

    if name.is_empty() {
        return Err("astral.files.read_upload: name must not be empty".into());
    }

    if range.length == 0 || range.length > uploads::MAX_READ_BYTES {
        return Err("astral.files.read_upload: options.length must be 1 byte to 1 MiB".into());
    }

    let request = start_request(|plugin| &mut plugin.upload_reads, me(lua), lua, 2);
    let answered = Box::new(move |read| host::complete_upload_read(request, read));

    if let Err(error) = uploads::read(&name, range, answered) {
        abandon_request(|plugin| &mut plugin.upload_reads, me(lua), lua, request);
        lua.push_bool(false);
        lua.push_str(&error);
        return Ok(2);
    }

    push_flag(lua, true)
}

pub fn cancel_file_pick(lua: &mut Lua) -> Outcome {
    if let Ok(request) = lua.check_integer(1) {
        host::picked_files::unwant(request.max(0) as u64);
    }

    cancel_request(
        lua,
        Capability::FilesRead,
        |plugin| &mut plugin.file_picks,
        |request| host::platform_call::Call::CancelFilePick { request },
    )
}

fn valid_authorization_url(url: &str, maximum: usize) -> bool {
    url.len() <= maximum && is_https(url)
}

fn hex_value(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|digit| digit as u8)
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
            continue;
        }

        decoded.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

fn redirect_uri(url: &str) -> String {
    let Some(query) = url.find('?') else {
        return String::new();
    };

    let rest = &url[query + 1..];
    let parameters = &rest[..rest.find('#').unwrap_or(rest.len())];

    parameters
        .split('&')
        .find_map(|pair| pair.strip_prefix("redirect_uri="))
        .map(percent_decoded)
        .unwrap_or_default()
}

pub fn web_auth(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiWebAuth)?;
    let url = lua.check_text(1)?;
    let callback = lua.check_text(2)?;
    lua.check_type(3, lua::Type::Function)?;

    if !valid_authorization_url(&url, 4096) || !valid_authorization_url(&callback, 1024) {
        return Err("astral.ui.web_auth: URLs must be valid HTTPS URLs without credentials".into());
    }

    host::private_text::check(lua, &url, "astral.ui.web_auth")?;

    let redirects = redirect_uri(&url).starts_with(&callback);

    if (!same_origin(&url, &callback) && !redirects) || callback.contains(['?', '#']) {
        return Err(
            "astral.ui.web_auth: callback must be a path on the authorization URL's HTTPS host"
                .into(),
        );
    }

    if host::plugins()
        .into_iter()
        .any(|pending| unsafe { !(*pending).web_auth_requests.is_empty() })
    {
        return Err("astral.ui.web_auth: another authorization flow is already active".into());
    }

    if !host::platform_has(crate::host::platform_call::Method::WebAuth) {
        return Err(
            "astral.ui.web_auth: browser authorization is unavailable on this client".into(),
        );
    }

    let request = start_request(|plugin| &mut plugin.web_auth_requests, plugin, lua, 3);

    if !host::platform_flag(crate::host::platform_call::Call::WebAuth {
        request,
        url: &url,
        callback: &callback,
    }) {
        abandon_request(
            |plugin| &mut plugin.web_auth_requests,
            me(lua),
            lua,
            request,
        );
        return Err("astral.ui.web_auth: could not open the authorization window".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn cancel_web_auth(lua: &mut Lua) -> Outcome {
    cancel_request(
        lua,
        Capability::UiWebAuth,
        |plugin| &mut plugin.web_auth_requests,
        |request| host::platform_call::Call::CancelWebAuth { request },
    )
}

pub const fn event_permission(event: Event) -> Capability {
    match event {
        Event::AppForeground
        | Event::AppBackground
        | Event::AppInactive
        | Event::AppearanceChange
        | Event::FontScaleChange
        | Event::AppMemoryWarning
        | Event::AppScreenshot
        | Event::ScreenChange
        | Event::NetworkOnline
        | Event::NetworkOffline
        | Event::AddonsChange
        | Event::AccountSwitch => Capability::EventsLifecycle,
        Event::MessageCreate | Event::MessagesVisible => Capability::EventsMessages,
        Event::MessagesAhead => Capability::DiscordMessagesContent,
        Event::MessageFilter => Capability::EventsMessagesFilter,
        Event::Gateway => Capability::EventsGateway,
        Event::GatewaySend | Event::VoiceGatewaySend | Event::VoiceGatewayReceive => {
            Capability::GatewaySend
        }
        Event::NotificationReply | Event::NotificationPush => Capability::UiNotifications,
        Event::StickerPick | Event::EmojiPick | Event::GifPick | Event::ComposerChange => {
            Capability::UiComposer
        }
        Event::LinkOpen
        | Event::MessagePress
        | Event::MessageDoublePress
        | Event::PictureInPictureStart
        | Event::PictureInPictureStop
        | Event::SheetChange => Capability::UiNavigate,
        Event::AudioPlayback | Event::SoundPlay => Capability::Audio,
        Event::VoiceState | Event::VoiceSpeaking => Capability::DiscordVoice,
        Event::ShareReceive => Capability::ShareReceive,
        Event::BackgroundRefresh => Capability::Background,
    }
}

pub fn subscribe_event(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let name = lua.check_text(1)?;

    let Some(event) = Event::parse(&name) else {
        return Err(format!("astral.events.on: unsupported event '{name}'"));
    };

    lua.require_declared(event_permission(event))?;
    lua.check_type(2, lua::Type::Function)?;

    if plugin.event_callbacks.len() >= 32 {
        return Err("astral.events.on: at most 32 subscriptions per plugin".into());
    }

    let mut types = BTreeSet::new();
    let mut checked = false;

    if event == Event::Gateway && lua.is_table(3) {
        lua.get_field(3, "checked");
        checked = lua.to_bool(-1);
        lua.pop(1);
    }

    if matches!(
        event,
        Event::Gateway | Event::GatewaySend | Event::VoiceGatewaySend | Event::VoiceGatewayReceive
    ) && lua.is_table(3)
    {
        let count = lua.len(3);

        if count > 64 {
            return Err("astral.events.on: at most 64 gateway event types".into());
        }

        for index in 1..=count {
            lua.raw_get_index(3, index);
            let kind = lua
                .bytes(-1)
                .filter(|kind| !kind.is_empty() && kind.len() <= 64)
                .map(|kind| String::from_utf8_lossy(kind).into_owned());

            let Some(kind) = kind else {
                return Err("astral.events.on: gateway event types are strings".into());
            };

            types.insert(kind);
            lua.pop(1);
        }
    }

    let subscription = host::next_request();
    let reference = lua.reference_at(2);
    plugin.event_callbacks.insert(
        subscription,
        crate::host::EventCallback {
            event,
            reference,
            types,
            checked,
        },
    );
    host::refresh_event_mask(plugin);
    lua.push_integer(subscription as i64);

    Ok(1)
}

pub fn unsubscribe_event(lua: &mut Lua) -> Outcome {
    let value = lua.check_integer(1)?;

    if value <= 0 {
        return push_flag(lua, false);
    }

    let subscription = value as u64;

    let Some(event) = me(lua)
        .event_callbacks
        .get(&subscription)
        .map(|callback| callback.event)
    else {
        return push_flag(lua, false);
    };

    lua.require_declared(event_permission(event))?;

    if let Some(callback) = me(lua).event_callbacks.remove(&subscription) {
        lua.release(callback.reference);
        host::refresh_event_mask(me(lua));
    }

    push_flag(lua, true)
}

pub fn resend_gateway_presence(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::GatewaySend)?;

    push_flag(lua, crate::host::outgoing::resend_presence())
}

pub fn send_gateway_frame(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::GatewaySend)?;
    let op = lua.check_integer(1)?;
    let data = lua.to_json(2, 0).unwrap_or(Value::Null);

    if decision == Decision::Ask {
        let held = host::permission_prompt::hold(me(lua), 0, move |allowed| {
            if allowed {
                let _ = crate::host::outgoing::send(op, &data);
            }
        });

        return push_flag(lua, held);
    }

    let sent = crate::host::outgoing::send(op, &data)?;

    push_flag(lua, sent)
}

const MAX_DISPATCH_BATCH: usize = 1000;

fn gateway_frame(function: &str, kind: &str, data: &Value) -> Result<String, String> {
    if kind.is_empty() || kind.len() > 64 {
        return Err(format!("{function}: event types are 1 to 64 characters"));
    }

    if !kind
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
    {
        return Err(format!("{function}: '{kind}' is not a gateway event type"));
    }

    let message = json!({"op": 0, "t": kind, "s": null, "d": data}).to_string();

    if message.len() > 1 << 20 {
        return Err(format!("{function}: event exceeds 1 MB"));
    }

    Ok(message)
}

/// Delivers events that the running addon sends, unless addons keep answering each other's.
fn dispatch_from(
    lua: &Lua,
    kind: &str,
    frames: &[String],
) -> Result<bool, gateway_events::Problem> {
    let plugin = me(lua);
    let answered = plugin
        .started
        .as_ref()
        .and_then(|started| started.answers.as_ref());
    let senders = sent_frames::after(answered, plugin.identifier());

    if senders.is_loop() {
        report_answer_loop(&senders.names(), kind);
        return Err(gateway_events::Problem::answer_loop());
    }

    for frame in frames {
        sent_frames::remember(frame, &senders);
    }

    let joined = frames.join("\n");
    let delivered = host::platform_flag(match frames {
        [message] => Call::DispatchGateway { message },
        _ => Call::DispatchGatewayMany { messages: &joined },
    });

    if !delivered {
        for frame in frames {
            sent_frames::take(frame.as_bytes());
        }
    }

    Ok(delivered)
}

fn report_answer_loop(names: &[&str], kind: &str) {
    if let [first, .., last] = names {
        host::conflicts::record(first, last, &format!("gateway.dispatch {kind}"));
    }

    crate::support::log::log(
        crate::support::log::WARNING,
        "plugin",
        &format!(
            "Stopped {kind}: {} keep answering each other's events",
            names.join(" and ")
        ),
    );
}

pub fn dispatch_gateway_event(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MessagesLocal)?;
    let kind = lua.check_text(1)?;

    let Some(data) = lua.to_json(2, 0) else {
        return Err("astral.gateway.dispatch: data must be JSON-compatible".into());
    };

    let message = gateway_frame("astral.gateway.dispatch", &kind, &data)?;
    let problem = gateway_events::check(&kind, &data);

    match dispatch_from(lua, &kind, &[message]) {
        Ok(delivered) => answer_dispatch(
            lua,
            delivered,
            problem.map(|problem| (kind.as_str(), problem)),
        ),
        Err(problem) => answer_dispatch(lua, false, Some((&kind, problem))),
    }
}

fn answer_dispatch(
    lua: &mut Lua,
    delivered: bool,
    problem: Option<(&str, gateway_events::Problem)>,
) -> Outcome {
    lua.push_bool(delivered);

    if let Some((kind, problem)) = problem {
        gateway_events::report(me(lua).identifier(), kind, problem);
        problem.push(lua);
    } else if delivered {
        lua.push_nil();
    } else {
        gateway_events::Problem::undelivered().push(lua);
    }

    Ok(2)
}

pub fn dispatch_gateway_events(lua: &mut Lua) -> Outcome {
    const FUNCTION: &str = "astral.gateway.dispatch_many";
    lua.require_permission(Capability::MessagesLocal)?;

    let events = match lua.to_json(1, 0) {
        Some(Value::Array(events)) => events,
        Some(Value::Object(fields)) if fields.is_empty() => Vec::new(),
        _ => {
            return Err(format!(
                "{FUNCTION}: give a list of {{ type, data }} tables"
            ));
        }
    };

    if events.len() > MAX_DISPATCH_BATCH {
        return Err(format!(
            "{FUNCTION}: at most {MAX_DISPATCH_BATCH} events at a time"
        ));
    }

    let kind_of = |event: &Value| event["type"].as_str().unwrap_or_default().to_owned();
    let frames = events
        .iter()
        .map(|event| gateway_frame(FUNCTION, &kind_of(event), &event["data"]))
        .collect::<Result<Vec<_>, _>>()?;

    if frames.is_empty() {
        return answer_dispatch(lua, true, None);
    }

    let problem = events.iter().enumerate().find_map(|(index, event)| {
        let kind = kind_of(event);
        let problem = gateway_events::check(&kind, &event["data"])?;

        Some((kind, problem.at(index + 1)))
    });
    let first = kind_of(&events[0]);

    let delivered = match dispatch_from(lua, &first, &frames) {
        Ok(delivered) => delivered,
        Err(problem) => return answer_dispatch(lua, false, Some((&first, problem))),
    };

    answer_dispatch(
        lua,
        delivered,
        problem
            .as_ref()
            .map(|(kind, problem)| (kind.as_str(), *problem)),
    )
}

static LOCAL_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static DECORATOR_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn send_local_message_json(
    channel: &str,
    message: &Value,
    deliver: impl FnOnce(&str) -> bool,
) -> Option<String> {
    let now = crate::support::bridge::epoch_ms();
    let snowflake = (((now - 1_420_070_400_000) as u64) << 22)
        | (LOCAL_SEQUENCE.fetch_add(1, Ordering::Relaxed) & 0xFFF);
    let mut data = json!({
        "id": snowflake.to_string(), "channel_id": channel, "type": 0, "content": "", "flags": EPHEMERAL,
        "timestamp": crate::host::api::gateway_timestamp(now),
        "author": {"id": "1", "username": "astral", "global_name": "astral", "discriminator": "0", "bot": true, "public_flags": 0},
        "tts": false, "pinned": false, "mention_everyone": false, "mentions": [], "mention_roles": [], "attachments": [], "embeds": [], "components": [],
    });

    if let Some(guild) =
        crate::discord::cache::channel_guild(channel).filter(|guild| snowflake_text(guild))
    {
        data["guild_id"] = json!(guild);
    }

    for (key, value) in message.as_object().into_iter().flatten() {
        if key != "channel_id" && key != "id" {
            data[key] = value.clone();
        }
    }

    let text = json!({"op": 0, "t": "MESSAGE_CREATE", "s": null, "d": data}).to_string();

    if text.len() > 1 << 20 || !deliver(&text) {
        return None;
    }

    data["id"].as_str().map(str::to_owned)
}

pub fn send_local_message(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MessagesLocal)?;
    let channel = lua.check_text(1)?;

    if !snowflake_text(&channel) {
        return Err(format!(
            "astral.messages.send_local: '{channel}' is not a channel id"
        ));
    }

    let mut message = if lua.is_string(2) {
        json!({"content": String::from_utf8_lossy(lua.bytes(2).unwrap_or_default())})
    } else {
        let table = if lua.is_table(2) {
            lua.to_json(2, 0).filter(Value::is_object)
        } else {
            None
        };

        match table {
            Some(table) => table,
            None => return Err("astral.messages.send_local: give text or a message table".into()),
        }
    };

    controls::claim_message(me(lua).identifier(), &mut message, EPHEMERAL);

    let deliver = |text: &str| dispatch_local_frame(lua, "MESSAGE_CREATE", text);

    let Some(id) = send_local_message_json(&channel, &message, deliver) else {
        return Ok(0);
    };

    lua.push_str(&id);

    Ok(1)
}

fn local_target(lua: &mut Lua, function: &str) -> Result<(String, String), String> {
    lua.require_permission(Capability::MessagesLocal)?;
    let channel = lua.check_text(1)?;
    let message = lua.check_text(2)?;

    if !snowflake_text(&channel) || !snowflake_text(&message) {
        return Err(format!(
            "astral.messages.{function}: channel and message ids must be snowflakes"
        ));
    }

    Ok((channel, message))
}

fn dispatch_local_frame(lua: &Lua, kind: &str, text: &str) -> bool {
    dispatch_from(lua, kind, &[text.to_owned()]).unwrap_or(false)
}

fn dispatch_local(lua: &Lua, kind: &str, channel: &str, mut data: Value) -> bool {
    data["channel_id"] = json!(channel);

    if let Some(guild) =
        crate::discord::cache::channel_guild(channel).filter(|guild| snowflake_text(guild))
    {
        data["guild_id"] = json!(guild);
    }

    let text = json!({"op": 0, "t": kind, "s": null, "d": data}).to_string();

    text.len() <= 1 << 20 && dispatch_local_frame(lua, kind, &text)
}

pub fn edit_local_message(lua: &mut Lua) -> Outcome {
    let (channel, message) = local_target(lua, "edit_local")?;

    let fields = if lua.is_string(3) {
        Some(json!({"content": String::from_utf8_lossy(lua.bytes(3).unwrap_or_default())}))
    } else if lua.is_table(3) {
        lua.to_json(3, 0).filter(Value::is_object)
    } else {
        None
    };

    let Some(mut fields) = fields else {
        return Err("astral.messages.edit_local: give text or a message table".into());
    };

    controls::claim_edit(me(lua).identifier(), &channel, &message, &mut fields);

    let sent = dispatch_local(lua, "MESSAGE_UPDATE", &channel, fields);

    push_flag(lua, sent)
}

pub fn delete_local_message(lua: &mut Lua) -> Outcome {
    let (channel, message) = local_target(lua, "delete_local")?;

    let sent = dispatch_local(lua, "MESSAGE_DELETE", &channel, json!({"id": message}));

    push_flag(lua, sent)
}

const MAX_OUTGOING_TRANSFORMS: usize = 16;

fn register_function(
    lua: &mut Lua,
    permission: Option<Capability>,
    limit: usize,
    message: &str,
    registration: impl FnOnce(c_int) -> Registration,
    list: impl FnOnce(&mut Plugin) -> &mut Vec<c_int>,
) -> Outcome {
    if let Some(permission) = permission {
        lua.require_declared(permission)?;
    }

    lua.check_type(1, lua::Type::Function)?;
    let list = list(me(lua));

    if list.len() >= limit {
        return Err(message.into());
    }

    let reference = lua.reference_at(1);
    list.push(reference);

    registrations::keep(lua, me(lua), registration(reference))
}

pub fn register_outgoing_transform(lua: &mut Lua) -> Outcome {
    lua.require_declared(Capability::DiscordMessagesSend)?;
    lua.check_type(1, lua::Type::Function)?;

    if me(lua).outgoing_message_transforms.len() >= MAX_OUTGOING_TRANSFORMS {
        return Err("astral.messages.transform: at most 16 transforms per plugin".into());
    }

    let required = lua.is_table(2) && {
        lua.get_field(2, "required");
        let required = lua.is_true(-1);
        lua.pop(1);
        required
    };
    let reference = lua.reference_at(1);
    let plugin = me(lua);
    plugin.outgoing_message_transforms.push(OutgoingTransform {
        reference,
        required,
    });

    if required {
        plugin.required_hooks.push(RequiredHook::MessageText);
    }

    registrations::keep(lua, plugin, Registration::OutgoingTransform(reference))
}

pub fn register_media_save_handler(lua: &mut Lua) -> Outcome {
    register_function(
        lua,
        Some(Capability::MediaSave),
        4,
        "astral.media.on_save: at most 4 handlers per plugin",
        Registration::MediaSaveHandler,
        |plugin| &mut plugin.media_save_handlers,
    )
}

pub fn register_composer_decorator(lua: &mut Lua) -> Outcome {
    register_function(
        lua,
        Some(Capability::UiComposer),
        1,
        "astral.ui.composer: at most one formatter per plugin",
        Registration::ComposerFormatter,
        |plugin| &mut plugin.composer_decorators,
    )
}

pub fn register_message_background(lua: &mut Lua) -> Outcome {
    register_function(
        lua,
        Some(Capability::UiMessageBackground),
        1,
        "astral.ui.message_background: at most one decorator per plugin",
        Registration::MessageBackground,
        |plugin| &mut plugin.message_background_decorators,
    )
}

pub fn app_background(lua: &mut Lua) -> Outcome {
    let mut colors = [0u32; crate::wire::abi::PATCH_GRADIENT_STOPS];
    let mut angle = 0.0;

    let count = unsafe {
        crate::wire::backdrop::astral_wire_app_gradient(
            colors.as_mut_ptr(),
            colors.len(),
            &mut angle,
        )
    };

    if count == 0 {
        lua.push_nil();
        return Ok(1);
    }

    lua.push_json(&json!({ "angle": angle, "colors": colors[..count] }), 0);

    Ok(1)
}

pub fn style_text(lua: &mut Lua) -> Outcome {
    let registered = if lua.is_table(1) {
        let plugin = me(lua);

        if plugin.text_rules.len() >= MOST_TEXT_RULES {
            return Err(format!(
                "astral.ui.style_text: at most {MOST_TEXT_RULES} tables per plugin"
            ));
        }

        lua.push_value(1);
        let rule = TextRule::read(lua, plugin);
        lua.pop(1);
        let rule = Arc::new(rule.map_err(|error| format!("astral.ui.style_text: {error}"))?);
        plugin.text_rules.push(rule.clone());

        registrations::keep(lua, plugin, Registration::TextRule(rule))?
    } else {
        register_function(
            lua,
            None,
            usize::MAX,
            "",
            Registration::TextStyler,
            |plugin| &mut plugin.text_stylers,
        )?
    };

    crate::wire::message_text::astral_wire_invalidate_transforms();
    host::refresh_decorations();

    Ok(registered)
}

pub fn style_sheets(lua: &mut Lua) -> Outcome {
    register_function(
        lua,
        None,
        1,
        "astral.ui.style_sheets: at most one styler per plugin",
        Registration::SheetStyler,
        |plugin| &mut plugin.sheet_stylers,
    )
}

fn picked_slot(uri: &str) -> Option<String> {
    let slot = uri.strip_prefix("picked://")?;
    let valid = (2..=12).contains(&slot.len())
        && slot.starts_with('p')
        && slot[1..].bytes().all(|byte| byte.is_ascii_digit());

    valid.then(|| slot.to_owned())
}

pub fn picked_media(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MediaPicker)?;

    let Some(slot) = picked_slot(&lua.check_text(1)?) else {
        return Ok(0);
    };

    let Some(media) =
        host::platform_value(crate::host::platform_call::Call::PickedMedia { slot: &slot })
            .filter(Value::is_object)
    else {
        return Ok(0);
    };

    lua.new_table();

    if let Some(size) = media
        .get("size")
        .and_then(Value::as_i64)
        .filter(|size| *size >= 0)
    {
        lua.push_integer(size);
        lua.set_field(-2, "size");
    }

    lua.push_number(media.get("duration").and_then(Value::as_f64).unwrap_or(0.0));
    lua.set_field(-2, "duration");
    lua.push_str(
        media
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    lua.set_field(-2, "type");

    Ok(1)
}

pub fn picked_video_url(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MediaPicker)?;

    let Some(slot) = picked_slot(&lua.check_text(1)?) else {
        return Ok(0);
    };

    let Some(Value::String(url)) =
        host::platform_value(crate::host::platform_call::Call::PickedVideoUrl { slot: &slot })
    else {
        return Ok(0);
    };

    lua.push_str(&url);

    Ok(1)
}

fn offerable_name(name: &str) -> bool {
    if !(5..=64).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        return false;
    }

    if name.starts_with('.') || name.contains("..") {
        return false;
    }

    [".png", ".gif", ".webp", ".jpg", ".jpeg"]
        .iter()
        .any(|extension| name.len() > extension.len() && name.ends_with(extension))
}

pub fn offer_pick(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MediaOffer)?;
    let bytes = lua.check_bytes(1)?.to_vec();
    let name = lua.check_text(2)?;

    if bytes.is_empty() || bytes.len() > 1024 * 1024 {
        return Err("astral.media.offer_pick: the image is 1 byte to 1 MiB".into());
    }

    if !offerable_name(&name) {
        return Err("astral.media.offer_pick: name is a png, gif, webp or jpg file name".into());
    }

    let encoded = crate::host::install::encode_base64(&bytes);

    push_flag(
        lua,
        host::platform_flag(crate::host::platform_call::Call::OfferPick {
            encoded: &encoded,
            name: &name,
        }),
    )
}

fn prefixed_registration(
    lua: &mut Lua,
    permission: Capability,
    function: &str,
    accepts_table: bool,
) -> Result<(String, String), String> {
    lua.require_permission(permission)?;
    let prefix = lua.check_text(1)?;
    let kind = lua.opt_text(2, "")?;

    if !(accepts_table && lua.is_table(3)) {
        lua.check_type(3, lua::Type::Function)?;
    }

    if prefix.len() < 3 || prefix.len() >= 96 {
        return Err(format!("{function}: id prefix must be 3 to 95 characters"));
    }

    Ok((prefix, kind))
}

pub fn register_node_insert(lua: &mut Lua) -> Outcome {
    let (prefix, kind) =
        prefixed_registration(lua, Capability::UiInsert, "astral.ui.insert", false)?;
    let plugin = me(lua);

    if plugin.node_inserts.len() >= 16 {
        return Err("astral.ui.insert: at most 16 inserts per plugin".into());
    }

    let build = lua.reference_at(3);

    let press = if lua.is_function(4) {
        lua.reference_at(4)
    } else {
        NOREF
    };

    let arrange = lua.opt_text(5, "")?;
    let identifier = host::NEXT_INSERT.fetch_add(1, Ordering::Relaxed);
    plugin.node_inserts.push(crate::host::NodeInsert {
        identifier,
        prefix,
        kind,
        build,
        press,
        arrange,
    });
    host::sync_insert_prefixes();

    registrations::keep(lua, plugin, Registration::NodeInsert(identifier))
}

const PROFILE_TAB_LABEL: core::ops::RangeInclusive<usize> = 1..=32;

fn profile_tab_footer(lua: &mut Lua) -> Option<c_int> {
    if !lua.is_table(4) {
        return None;
    }

    lua.get_field(4, "footer");
    let footer = lua.is_function(-1).then(|| lua.reference_at(-1));
    lua.pop(1);

    footer
}

pub fn register_profile_tab(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiInsert)?;
    let label = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if !PROFILE_TAB_LABEL.contains(&label.chars().count()) {
        return Err("astral.ui.profile_tab: label must be 1 to 32 characters".into());
    }

    let plugin = me(lua);

    if plugin.profile_tabs.len() >= 2 || plugin.node_inserts.len() >= 16 {
        return Err("astral.ui.profile_tab: at most 2 profile tabs per plugin".into());
    }

    let build = lua.reference_at(2);

    let press = if lua.is_function(3) {
        lua.reference_at(3)
    } else {
        NOREF
    };

    let footer = profile_tab_footer(lua);
    let identifier = host::NEXT_INSERT.fetch_add(1, Ordering::Relaxed);
    plugin.node_inserts.push(crate::host::NodeInsert {
        identifier,
        prefix: crate::wire::profile_tabs::page_identifier(identifier),
        kind: String::new(),
        build,
        press,
        arrange: String::new(),
    });

    if let Some(footer) = footer {
        let footer_press = if lua.is_function(3) {
            lua.reference_at(3)
        } else {
            NOREF
        };

        plugin.node_inserts.push(crate::host::NodeInsert {
            identifier: host::NEXT_INSERT.fetch_add(1, Ordering::Relaxed),
            prefix: crate::wire::profile_tabs::footer_identifier(identifier),
            kind: String::new(),
            build: footer,
            press: footer_press,
            arrange: String::new(),
        });
    }

    plugin
        .profile_tabs
        .push(crate::wire::profile_tabs::Registered {
            identifier,
            label,
            footer: footer.is_some(),
        });
    host::sync_insert_prefixes();
    host::sync_profile_tabs();

    registrations::keep(lua, plugin, Registration::ProfileTab(identifier))
}

pub fn register_node_patch(lua: &mut Lua) -> Outcome {
    let (prefix, kind) = prefixed_registration(lua, Capability::UiPatch, "astral.ui.patch", true)?;
    let plugin = me(lua);

    if plugin.node_patches.len() >= 32 {
        return Err("astral.ui.patch: at most 32 patches per plugin".into());
    }

    let (reference, rule, registration) = if lua.is_table(3) {
        lua.push_value(3);
        let rule = PatchRule::read(lua, plugin);
        lua.pop(1);
        let rule = Arc::new(rule.map_err(|error| format!("astral.ui.patch: {error}"))?);

        (NOREF, Some(rule.clone()), Registration::NodePatchRule(rule))
    } else {
        let reference = lua.reference_at(3);

        (reference, None, Registration::NodePatch(reference))
    };

    plugin.node_patches.push(crate::host::NodePatch {
        prefix,
        kind,
        reference,
        rule,
        event: None,
    });
    host::sync_patch_prefixes();

    registrations::keep(lua, plugin, registration)
}

const TYPED_EVENTS: [&str; 4] = ["text", "submit", "keypress", "editing"];
const MOST_EVENT_NAME: usize = 48;

pub fn listen_to_nodes(lua: &mut Lua) -> Outcome {
    let (prefix, kind) = prefixed_registration(lua, Capability::UiPatch, "astral.ui.on", false)?;
    let name = lua.check_text(4)?;

    if name.is_empty()
        || name.len() > MOST_EVENT_NAME
        || !name.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("astral.ui.on: the event must be one of Phoenix's names, such as press".into());
    }

    let lower = name.to_ascii_lowercase();

    if TYPED_EVENTS.iter().any(|typed| lower.contains(typed)) {
        return Err(format!(
            "astral.ui.on: '{name}' carries typed text; use astral.ui.composer or an inserted input"
        ));
    }

    let plugin = me(lua);

    if plugin.node_patches.len() >= 32 {
        return Err("astral.ui.on: at most 32 patches and listeners per plugin".into());
    }

    let bit = crate::wire::view_events::want(&name)
        .ok_or("astral.ui.on: plugins already listen to 32 different events")?;
    let reference = lua.reference_at(3);
    plugin.node_patches.push(crate::host::NodePatch {
        prefix,
        kind,
        reference,
        rule: None,
        event: Some(crate::host::ViewEvent { name, bit }),
    });
    host::sync_patch_prefixes();
    crate::wire::patch::refresh_all_node_patches();
    lua.push_integer(i64::from(reference));

    Ok(1)
}

pub fn stop_listening_to_nodes(lua: &mut Lua) -> Outcome {
    let listener = lua.check_integer(1)?;
    let plugin = me(lua);
    let index = plugin
        .node_patches
        .iter()
        .position(|entry| entry.event.is_some() && i64::from(entry.reference) == listener);

    if let Some(index) = index {
        let removed = plugin.node_patches.remove(index);
        lua.release(removed.reference);
        host::sync_patch_prefixes();
        crate::wire::patch::refresh_all_node_patches();
    }

    lua.push_bool(index.is_some());

    Ok(1)
}

fn hide_selector(lua: &mut Lua, function: &str) -> Result<(String, String), String> {
    lua.require_permission(Capability::UiPatch)?;
    let prefix = lua.check_text(1)?;
    let kind = lua.opt_text(2, "")?;

    if prefix.len() < 3 || prefix.len() >= 96 {
        return Err(format!("{function}: id prefix must be 3 to 95 characters"));
    }

    Ok((prefix, kind))
}

pub fn hide_nodes(lua: &mut Lua) -> Outcome {
    let (prefix, kind) = hide_selector(lua, "astral.ui.hide")?;
    let plugin = me(lua);
    let exists = plugin
        .node_patches
        .iter()
        .any(|entry| entry.hides(&prefix, &kind));

    if !exists {
        if plugin.node_patches.len() >= 32 {
            return Err(
                "astral.ui.hide: at most 32 patches and hidden selectors per plugin".into(),
            );
        }

        plugin.node_patches.push(crate::host::NodePatch {
            prefix,
            kind,
            reference: NOREF,
            rule: None,
            event: None,
        });
        host::sync_patch_prefixes();
    }

    Ok(0)
}

pub fn show_nodes(lua: &mut Lua) -> Outcome {
    let (prefix, kind) = hide_selector(lua, "astral.ui.show")?;
    let plugin = me(lua);
    let before = plugin.node_patches.len();
    plugin
        .node_patches
        .retain(|entry| !entry.hides(&prefix, &kind));
    let removed = plugin.node_patches.len() != before;

    if removed {
        host::sync_patch_prefixes();
    }

    lua.push_bool(removed);

    Ok(1)
}

pub fn decorate(lua: &mut Lua) -> Outcome {
    let name = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    let Some(target @ Target::MessageAuthor) = Target::parse(&name) else {
        return Err(format!("astral.ui.decorate: unsupported target '{name}'"));
    };

    let press = if lua.is_none_or_nil(3) {
        None
    } else {
        lua.check_type(3, lua::Type::Function)?;
        Some(lua.reference_at(3))
    };

    let reference = lua.reference_at(2);
    let registration = DECORATOR_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    me(lua).decorators.push(crate::host::Decorator {
        target,
        reference,
        registration,
        press,
    });
    crate::host::nodes::forget_decorations();

    registrations::keep(lua, me(lua), Registration::Decorator(registration))
}

pub fn relabel(lua: &mut Lua) -> Outcome {
    let name = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    let Some(target) = Target::parse(&name) else {
        return Err(format!("astral.ui.relabel: unsupported target '{name}'"));
    };

    let reference = lua.reference_at(2);
    me(lua).relabelers.push((target, reference));

    registrations::keep(lua, me(lua), Registration::Relabeler(reference))
}

pub fn motion(lua: &mut Lua) -> Outcome {
    let name = lua.check_text(1)?;
    let enabled = lua.to_bool(2);

    let Some(kind) = crate::wire::motion::Motion::parse(&name) else {
        return Err(format!("astral.ui.motion: unsupported kind '{name}'"));
    };

    let disabled = &mut me(lua).motion_off;
    disabled.retain(|motion| *motion != kind);

    if !enabled {
        disabled.push(kind);
    }

    host::sync_motion();

    Ok(0)
}

pub fn animate(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiPatch)?;
    let node = node_argument(lua, 1)?;
    lua.check_type(2, lua::Type::Table)?;
    let named = |problem: String| format!("astral.ui.animate: {problem}");
    let targets = animate_targets(lua, 2).map_err(named)?;
    let spring = animate_spring(lua, 3);

    let from = if lua.is_table(4) {
        animate_targets(lua, 4).map_err(named)?
    } else {
        Vec::new()
    };

    if targets.is_empty() {
        return Err("astral.ui.animate: no properties to animate".to_owned());
    }

    if let Err(refusal) = crate::wire::springs::animate_from(node, &from, &targets, spring) {
        lua.push_bool(false);
        lua.push_str(refusal.message());
        return Ok(2);
    }

    host::platform(crate::host::platform_call::Call::WakeTweens);
    lua.push_bool(true);

    Ok(1)
}

const DEFAULT_MOMENTUM: f32 = 0.2;
const MAX_SNAP_POINTS: usize = 32;

fn point(lua: &mut Lua, index: c_int) -> Option<[f32; 2]> {
    let mut field =
        |name: &str| crate::host::api::table_number(lua, index, name).map(|value| value as f32);

    let point = [field("x")?, field("y")?];

    point.iter().all(|value| value.is_finite()).then_some(point)
}

fn snap_points(lua: &mut Lua, options: c_int) -> Result<Vec<[f32; 2]>, String> {
    lua.get_field(options, "points");

    let count = if lua.is_table(-1) {
        usize::try_from(lua.raw_len(-1)).unwrap_or(usize::MAX)
    } else {
        0
    };

    let mut points = Vec::new();

    if (1..=MAX_SNAP_POINTS).contains(&count) {
        for index in 1..=count {
            lua.raw_get_index(-1, index as i64);
            let top = lua.top();
            points.extend(point(lua, top));
            lua.pop(1);
        }
    }

    lua.pop(1);

    if points.is_empty() || points.len() != count {
        return Err(format!(
            "astral.ui.drag: points needs 1 to {MAX_SNAP_POINTS} tables of x and y"
        ));
    }

    Ok(points)
}

fn drag_bounds(points: &[[f32; 2]]) -> [f32; 4] {
    let edge = |axis: usize, pick: fn(f32, f32) -> f32| {
        points
            .iter()
            .map(|point| point[axis])
            .fold(points[0][axis], pick)
    };

    [
        edge(0, f32::min),
        edge(1, f32::min),
        edge(0, f32::max),
        edge(1, f32::max),
    ]
}

pub fn drag(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiPatch)?;
    let node = node_argument(lua, 1)?;

    if lua.is_none_or_nil(2) {
        crate::wire::springs::stop_drag(node);
        host::platform(crate::host::platform_call::Call::WakeTweens);
        lua.push_bool(true);
        return Ok(1);
    }

    lua.check_type(2, lua::Type::Table)?;
    let points = snap_points(lua, 2)?;
    let momentum = crate::host::api::table_number(lua, 2, "momentum")
        .filter(|value| value.is_finite())
        .map_or(DEFAULT_MOMENTUM, |value| value.clamp(0.0, 1.0) as f32);
    lua.get_field(2, "spring");
    let spring_index = lua.top();
    let spring = animate_spring(lua, spring_index);
    lua.pop(1);

    let drag = crate::wire::springs::Drag {
        bounds: drag_bounds(&points),
        points,
        momentum,
        spring,
    };

    if let Err(refusal) = crate::wire::springs::drag(node, &drag) {
        lua.push_bool(false);
        lua.push_str(refusal.message());
        return Ok(2);
    }

    host::platform(crate::host::platform_call::Call::WakeTweens);
    lua.push_bool(true);

    Ok(1)
}

fn node_argument(lua: &mut Lua, index: c_int) -> Result<i32, String> {
    if !lua.is_table(index) {
        lua.check_integer(index)?;
    }

    node_at(lua, index).map_err(|problem| format!("astral.ui.animate: {problem}"))
}

/// The node an addon names by its record or its number.
pub(super) fn node_at(lua: &mut Lua, index: c_int) -> Result<i32, String> {
    let id = if lua.is_table(index) {
        lua.get_field(index, "id");
        let id = lua.to_integer(-1);
        lua.pop(1);
        id
    } else {
        lua.integer(index).ok_or("node is not a node")?
    };

    i32::try_from(id)
        .ok()
        .filter(|id| {
            crate::wire::children::node_record(*id).is_some() || crate::wire::regions::draws(*id)
        })
        .ok_or_else(|| format!("unknown node {id}"))
}

pub(super) fn animate_targets(
    lua: &mut Lua,
    index: c_int,
) -> Result<Vec<(crate::wire::springs::Channel, crate::wire::springs::Level)>, String> {
    let mut targets = Vec::new();
    lua.push_nil();

    while lua.next(index) {
        let name = if lua.kind(-2) == lua::Type::String {
            lua.text(-2).unwrap_or_default()
        } else {
            String::new()
        };

        let Some(channel) = crate::wire::springs::Channel::parse(&name) else {
            lua.pop(2);
            return Err(format!("unsupported property '{name}'"));
        };

        let level = if channel.is_color() {
            animate_color(lua).map(crate::wire::springs::Level::Color)
        } else {
            lua.is_number(-1)
                .then(|| crate::wire::springs::Level::Number(lua.to_number(-1) as f32))
        };

        lua.pop(1);

        let Some(level) = level else {
            lua.pop(1);

            let wanted = if channel.is_color() {
                "color"
            } else {
                "number"
            };

            return Err(format!("'{name}' needs a {wanted}"));
        };

        targets.push((channel, level));
    }

    Ok(targets)
}

fn animate_color(lua: &mut Lua) -> Option<u32> {
    if lua.is_table(-1) {
        return crate::host::hooks::read_color(lua, "value");
    }

    if lua.is_integer(-1) {
        return u32::try_from(lua.to_integer(-1)).ok();
    }

    lua.text(-1).and_then(|text| plugin_hex(&text))
}

const SHORT_HEX: usize = 3;
const RGB_HEX: usize = 6;
const ARGB_HEX: usize = 8;

pub fn plugin_hex(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let value = u32::from_str_radix(digits, 16).ok()?;

    match digits.len() {
        SHORT_HEX => Some(
            [value >> 8, (value >> 4) & 0xF, value & 0xF]
                .iter()
                .fold(0xFF, |argb, digit| (argb << 8) | (digit * 0x11)),
        ),
        RGB_HEX => Some(0xFF00_0000 | value),
        ARGB_HEX => Some(value),
        _ => None,
    }
}

pub(super) fn animate_spring(lua: &mut Lua, index: c_int) -> crate::wire::springs::Spring {
    let base = crate::wire::springs::Spring::PHOENIX;

    let field = |lua: &mut Lua, name: &str, fallback: f32| {
        crate::host::api::table_number(lua, index, name).map_or(fallback, |value| value as f32)
    };

    crate::wire::springs::Spring {
        mass: field(lua, "mass", base.mass),
        stiffness: field(lua, "stiffness", base.stiffness),
        damping: field(lua, "damping", base.damping),
    }
}

pub fn set_message_text(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MessagesDisplay)?;
    let message = lua.message_argument(2)?;
    let owner = me(lua).identifier().to_owned();
    let texts = &mut host::host().displayed_texts;

    if lua.is_none_or_nil(3) {
        texts.remove(&message);
    } else {
        let text = lua.check_bytes(3)?;

        if text.is_empty() || text.len() > host::MAX_DISPLAYED_TEXT {
            return Err(format!(
                "astral.messages.set_text: text must be 1 to {} bytes",
                host::MAX_DISPLAYED_TEXT
            ));
        }

        let text = String::from_utf8_lossy(text).into_owned();
        let note = lua
            .table_text(4, "note")
            .map(|note| clip(&note, 48))
            .unwrap_or_default();

        if texts.len() >= host::MAX_DISPLAYED_TEXTS
            && !texts.contains_key(&message)
            && let Some(first) = texts.keys().next().copied()
        {
            texts.remove(&first);
        }

        if let Some((_, _, earlier)) = texts.get(&message) {
            crate::host::conflicts::record(earlier, &owner, "astral.messages.set_text");
        }

        crate::wire::provenance::answered(
            &owner,
            "astral.messages.set_text",
            crate::wire::provenance::Answer::Text(text.clone()),
            lua.origin_at(3).id(),
        );
        texts.insert(message, (text, note, owner));
    }

    host::refresh_decorations();

    Ok(0)
}

pub fn get_message_text(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MessagesDisplay)?;
    let message = lua.message_argument(1)?;

    match host::host().displayed_texts.get(&message) {
        Some((text, _, _)) => lua.push_str(text),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn message_action(lua: &mut Lua) -> Outcome {
    if lua.is_table(3) && lua.table_text(3, "after").is_some() {
        return Err("astral.ui.message_action: after only works with astral.ui.menu_action".into());
    }

    register_action(
        lua,
        "astral.ui.message_action",
        Registration::MessageAction,
        |plugin| &mut plugin.message_actions,
    )
}

pub fn menu_action(lua: &mut Lua) -> Outcome {
    register_action(
        lua,
        "astral.ui.menu_action",
        Registration::MenuAction,
        |plugin| &mut plugin.menu_actions,
    )
}

const ROW_ICON_LIMIT: usize = 120;

fn register_action(
    lua: &mut Lua,
    name: &str,
    registration: impl FnOnce(u64) -> Registration,
    actions: impl Fn(&mut Plugin) -> &mut Vec<crate::host::MessageAction>,
) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::UiMessageActions)?;
    let label = lua.check_bytes(1)?.to_vec();
    lua.check_type(2, lua::Type::Function)?;

    if label.is_empty() || letters(&label) > MESSAGE_ACTION_LABEL_LIMIT {
        return Err(format!("{name}: label must be 1 to 63 characters"));
    }

    if actions(plugin).len() >= 4 {
        return Err(format!("{name}: at most 4 actions per plugin"));
    }

    let mut icon = "res://ic_mana_puzzle_piece".to_owned();
    let mut when = NOREF;
    let mut danger = false;
    let mut keep_menu = false;
    let mut before_delete = false;
    let mut after = String::new();

    if lua.is_table(3) {
        if let Some(chosen) = lua
            .table_text(3, "icon")
            .filter(|chosen| chosen.starts_with("res://") && chosen.len() < ROW_ICON_LIMIT)
        {
            icon = chosen;
        }

        if let Some(row) = lua.table_text(3, "after") {
            if !row.starts_with("res://") || row.len() >= ROW_ICON_LIMIT {
                return Err(format!(
                    "{name}: after must be the res:// icon of one of Discord's rows"
                ));
            }

            after = row;
        }

        danger = lua.table_flag(3, "danger");
        keep_menu = lua.table_flag(3, "keep_menu");

        before_delete = match lua.table_text(3, "place").as_deref() {
            None | Some("top") => false,
            Some("before_delete") => true,
            Some(_) => {
                return Err(format!(
                    "{name}: place must be \"top\" or \"before_delete\""
                ));
            }
        };

        lua.get_field(3, "when");

        if lua.is_function(-1) {
            when = lua.reference();
        } else {
            lua.pop(1);
        }
    }

    let mut identifier = host::NEXT_MESSAGE_ACTION.fetch_add(1, Ordering::Relaxed);

    if identifier == 0 {
        identifier = host::NEXT_MESSAGE_ACTION.fetch_add(1, Ordering::Relaxed);
    }

    let reference = lua.reference_at(2);
    actions(plugin).push(crate::host::MessageAction {
        identifier,
        label: String::from_utf8_lossy(&label).into_owned(),
        icon,
        danger,
        keep_menu,
        before_delete,
        after,
        reference,
        when,
    });

    registrations::keep(lua, plugin, registration(identifier))
}

fn discord_api_url(url: &str) -> bool {
    Address::read(url).is_some_and(|address| {
        crate::network::policy::is_discord_host(&address.host)
            && (address.path().starts_with("/api/") || address.path() == "/api")
    })
}

fn valid_request_url(url: &str) -> bool {
    url.len() <= 4096 && is_https(url)
}

const MAX_BINARY_BODY: usize = 1 << 20;

fn network_options(mut options: Value) -> Result<Value, &'static str> {
    if !options.is_object() {
        return Err("astral.net.request: options must be an object");
    }

    let Some(url) = options.get("url").and_then(Value::as_str) else {
        return Err("astral.net.request: url is required");
    };

    if !valid_request_url(url) {
        return Err("astral.net.request: url must be an https URL without credentials");
    }

    if discord_api_url(url) {
        return Err("astral.net.request: Discord's API goes through astral.discord.request");
    }

    let method = match options.get("method") {
        None => "GET".to_owned(),
        Some(Value::String(method)) => method.to_ascii_uppercase(),
        Some(_) => return Err("astral.net.request: method must be a string"),
    };

    if !["DELETE", "GET", "HEAD", "PATCH", "POST", "PUT"].contains(&method.as_str()) {
        return Err("astral.net.request: unsupported method");
    }

    options["method"] = json!(method);

    match options.get("headers") {
        None => options["headers"] = json!({}),
        Some(Value::Object(headers)) if headers.len() <= 32 => {
            for (name, value) in headers {
                let Some(value) = value.as_str().filter(|_| host::safe_header_name(name)) else {
                    return Err("astral.net.request: invalid header");
                };

                if !host::safe_header_value(value) {
                    return Err("astral.net.request: invalid header value");
                }
            }
        }
        Some(_) => {
            return Err("astral.net.request: headers must be an object with at most 32 entries");
        }
    }

    if let Some(body) = options.get("body") {
        if !body.as_str().is_some_and(|body| body.len() <= 256 << 10) {
            return Err("astral.net.request: body must be a string no larger than 256 KiB");
        }

        if method == "GET" || method == "HEAD" {
            return Err("astral.net.request: GET and HEAD requests cannot have a body");
        }
    }

    if let Some(encoded) = options.get("body_base64") {
        if options.get("body").is_some() {
            return Err("astral.net.request: pass body or body_base64, not both");
        }

        if method == "GET" || method == "HEAD" {
            return Err("astral.net.request: GET and HEAD requests cannot have a body");
        }

        let decoded = encoded
            .as_str()
            .and_then(crate::host::install::decode_base64);

        if !decoded.is_some_and(|bytes| bytes.len() <= MAX_BINARY_BODY) {
            return Err("astral.net.request: body_base64 must be base64 of at most 1 MiB");
        }
    }

    if let Some(form) = options.get("form") {
        validate_form(form, &options, &method)?;
    }

    let longest = if options.get("form").is_some() {
        MAX_FORM_TIMEOUT_MS
    } else {
        MAX_TIMEOUT_MS
    };

    let mut timeout = 15000;

    if let Some(value) = options.get("timeout_ms") {
        let Some(requested) = value.as_i64().or_else(|| {
            value
                .as_u64()
                .map(|value| value.min(i64::MAX as u64) as i64)
        }) else {
            return Err("astral.net.request: timeout_ms must be an integer");
        };

        if !(1000..=longest).contains(&requested) {
            return Err(if longest == MAX_TIMEOUT_MS {
                "astral.net.request: timeout_ms must be between 1000 and 30000"
            } else {
                "astral.net.request: timeout_ms must be between 1000 and 600000 for a form"
            });
        }

        timeout = requested;
    }

    options["timeout_ms"] = json!(timeout);

    Ok(options)
}

const MAX_TIMEOUT_MS: i64 = 30_000;
const MAX_FORM_TIMEOUT_MS: i64 = 10 * 60 * 1000;
const MAX_FORM_FIELDS: usize = 32;

fn short_text(value: Option<&Value>, longest: usize) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| text.len() <= longest && !text.contains(['\r', '\n']))
}

fn validate_form(form: &Value, options: &Value, method: &str) -> Result<(), &'static str> {
    if options.get("body").is_some() || options.get("body_base64").is_some() {
        return Err("astral.net.request: pass form or a body, not both");
    }

    if method != "POST" && method != "PUT" {
        return Err("astral.net.request: a form needs POST or PUT");
    }

    match form.get("fields") {
        None => {}
        Some(Value::Object(fields)) if fields.len() <= MAX_FORM_FIELDS => {
            for (name, value) in fields {
                if short_text(Some(&Value::String(name.clone())), 256).is_none()
                    || !value.as_str().is_some_and(|value| value.len() <= 4096)
                {
                    return Err("astral.net.request: form fields must be short text");
                }
            }
        }
        Some(_) => {
            return Err(
                "astral.net.request: form.fields must be an object with at most 32 entries",
            );
        }
    }

    let Some(file) = form.get("file").filter(|file| file.is_object()) else {
        return Err("astral.net.request: form.file is required");
    };

    if short_text(file.get("field"), 256).is_none_or(str::is_empty)
        || short_text(file.get("handle"), 64).is_none()
        || short_text(file.get("name"), 256).is_none_or(str::is_empty)
        || file
            .get("type")
            .is_some_and(|kind| short_text(Some(kind), 128).is_none())
    {
        return Err("astral.net.request: form.file needs field, handle and name");
    }

    Ok(())
}

fn resolve_form(plugin: &str, options: &mut Value) -> Result<(), &'static str> {
    let Some(file) = options
        .get_mut("form")
        .and_then(|form| form.get_mut("file"))
    else {
        return Ok(());
    };

    let handle = file
        .get("handle")
        .and_then(Value::as_str)
        .unwrap_or_default();

    let Some(path) = host::picked_files::path_of(plugin, handle) else {
        return Err("astral.net.request: form.file.handle is not a file this plugin picked");
    };

    file["path"] = json!(path.to_string_lossy());

    if file.get("type").is_none() {
        file["type"] = json!("application/octet-stream");
    }

    Ok(())
}

fn network_call(
    method: host::platform_call::Method,
    request: u64,
    options: &Value,
) -> host::platform_call::Call<'_> {
    match method {
        host::platform_call::Method::NetworkStream => {
            host::platform_call::Call::NetworkStream { request, options }
        }
        _ => host::platform_call::Call::NetworkRequest { request, options },
    }
}

fn send_network(method: host::platform_call::Method, request: u64, options: Value) -> bool {
    let sent = match method {
        host::platform_call::Method::NetworkRequest => {
            let sent = host::shared_gets::start(request, &options);

            if sent.is_none() {
                host::expire_shared_request(request, &options);
            }

            sent
        }
        _ => Some(options),
    };

    let failed = sent.is_some_and(|sent| {
        matches!(
            host::platform(network_call(method, request, &sent)),
            Platform::Threw | Platform::Missing
        )
    });

    if failed {
        host::shared_gets::leave(request);
    }

    !failed
}

pub(super) fn send_discord(request: u64, options: &Value) -> bool {
    !matches!(
        host::platform(host::platform_call::Call::DiscordRequest { request, options }),
        Platform::Threw | Platform::Missing
    )
}

fn consent(plugin: &Plugin, options: &Value) -> Result<Option<Access>, String> {
    let Some(access) = signs_in(options) else {
        return Ok(None);
    };

    let access = access
        .ok_or("astral.discord.request: signing in to an app needs one client_id and its scopes")?;

    if !authorize::must_ask(plugin, &access) {
        return Ok(None);
    }

    if !host::platform_has(crate::host::platform_call::Method::OpenSheet) {
        return Err("astral.discord.request: cannot ask to sign in on this build".into());
    }

    if authorize::already_asks(plugin) {
        return Err("astral.discord.request: a sign-in already waits for an answer".into());
    }

    Ok(Some(access))
}

fn send_or_ask(plugin: &str, request: u64, access: Option<Access>, options: Value) -> bool {
    match access {
        None => send_discord(request, &options),
        Some(access) => {
            authorize::ask(plugin.to_owned(), request, access, options);
            true
        }
    }
}

fn hold_request(
    lua: &mut Lua,
    request: u64,
    name: &str,
    send: impl FnOnce() -> bool + Send + 'static,
) -> Outcome {
    let held = host::permission_prompt::hold(me(lua), request, move |allowed| {
        let error = if !allowed {
            "permission denied"
        } else if !send() {
            "could not start the request"
        } else {
            return;
        };

        host::complete_network_request(
            request,
            &json!({ "ok": false, "status": 0, "error": error }),
        );
    });

    if !held {
        abandon_request(|plugin| &mut plugin.network_requests, me(lua), lua, request);
        return Err(format!("{name}: too many requests wait for a permission"));
    }

    lua.push_integer(request as i64);

    Ok(1)
}

fn start_network(lua: &mut Lua, method: host::platform_call::Method, name: &str) -> Outcome {
    let decision = lua.require_declared(Capability::Network)?;

    if !host::platform_has(method) {
        return Err("astral.net is unavailable on this client".into());
    }

    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;
    let mut options =
        network_options(lua.to_json(1, 0).unwrap_or(Value::Null)).map_err(str::to_owned)?;
    host::require_network_host(
        lua,
        options
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        name,
    )?;
    host::private_text::check(
        lua,
        options
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        name,
    )?;
    resolve_form(me(lua).identifier(), &mut options).map_err(str::to_owned)?;
    let request = start_request(|plugin| &mut plugin.network_requests, me(lua), lua, 2);
    host::text_origins::asks(request, || address_of(&options, "url"));

    if decision == Decision::Ask {
        return hold_request(lua, request, name, move || {
            send_network(method, request, options)
        });
    }

    if !send_network(method, request, options) {
        abandon_request(|plugin| &mut plugin.network_requests, me(lua), lua, request);
        return Err(format!("{name}: could not start the request"));
    }

    lua.push_integer(request as i64);

    Ok(1)
}

fn address_of(options: &Value, field: &str) -> String {
    options[field].as_str().unwrap_or_default().to_owned()
}

pub fn network_request(lua: &mut Lua) -> Outcome {
    start_network(
        lua,
        host::platform_call::Method::NetworkRequest,
        "astral.net.request",
    )
}

pub fn network_stream(lua: &mut Lua) -> Outcome {
    start_network(
        lua,
        host::platform_call::Method::NetworkStream,
        "astral.net.stream",
    )
}

fn discord_path(path: &str) -> bool {
    path.len() <= 2048
        && path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains("..")
        && !path.contains('\\')
        && !path.contains('#')
        && !crate::host::http::contains_control(path)
}

fn discord_route(options: &Value) -> &str {
    let path = options["path"].as_str().unwrap_or_default();

    crate::host::http::api_path(path.split('?').next().unwrap_or(path))
}

/// Which app a request would sign in to, or `None` when it signs in to none.
fn signs_in(options: &Value) -> Option<Option<Access>> {
    (discord_route(options) == authorize::ROUTE && options["method"] != "GET")
        .then(|| Access::read(options))
}

fn shielded_discord_request(method: &str, options: &Value) -> bool {
    let path = options
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or_default();

    let body = match options.get("body") {
        Some(Value::String(body)) => body.clone(),
        Some(Value::Null) | None => String::new(),
        Some(body) => body.to_string(),
    };

    let route = discord_route(options);

    route != authorize::ROUTE
        && !public_application_assets(method, route)
        && crate::host::http::shielded(method, path, body.as_bytes())
}

fn public_application_assets(method: &str, route: &str) -> bool {
    method.eq_ignore_ascii_case("GET")
        && route
            .strip_prefix("/oauth2/applications/")
            .and_then(|rest| rest.strip_suffix("/assets"))
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
}

fn discord_request_options(mut options: Value) -> Result<Value, &'static str> {
    if !options.is_object() {
        return Err("astral.discord.request: options must be a table");
    }

    if !options
        .get("path")
        .and_then(Value::as_str)
        .is_some_and(discord_path)
    {
        return Err("astral.discord.request: path must start with / and stay inside Discord's API");
    }

    let method = match options.get("method") {
        None => "GET".to_owned(),
        Some(Value::String(method)) => method.to_ascii_uppercase(),
        Some(_) => return Err("astral.discord.request: method must be a string"),
    };

    if !["DELETE", "GET", "PATCH", "POST", "PUT"].contains(&method.as_str()) {
        return Err("astral.discord.request: unsupported method");
    }

    options["method"] = json!(method);

    match options.get("body") {
        None | Some(Value::Null) => {}
        Some(_) if method == "GET" => {
            return Err("astral.discord.request: GET requests cannot have a body");
        }
        Some(Value::String(body)) if body.len() <= DISCORD_BODY_LIMIT => {}
        Some(Value::String(_)) => {
            return Err("astral.discord.request: body must be no larger than 1 MiB");
        }
        Some(body) => {
            let encoded = body.to_string();

            if encoded.len() > DISCORD_BODY_LIMIT {
                return Err("astral.discord.request: body must be no larger than 1 MiB");
            }

            options["body"] = json!(encoded);
        }
    }

    Ok(options)
}

const PLATFORM_GATED: [(&str, crate::host::platform_call::Method); 7] = [
    (
        "astral.ui.confirm",
        crate::host::platform_call::Method::Confirm,
    ),
    (
        "astral.ui.pick_date",
        crate::host::platform_call::Method::PickDate,
    ),
    (
        "astral.ui.sheet",
        crate::host::platform_call::Method::OpenSheet,
    ),
    (
        "astral.ui.web_auth",
        crate::host::platform_call::Method::WebAuth,
    ),
    (
        "astral.media.edit",
        crate::host::platform_call::Method::EditMedia,
    ),
    (
        "astral.files.pick",
        crate::host::platform_call::Method::PickFile,
    ),
    (
        "astral.discord.request",
        crate::host::platform_call::Method::DiscordRequest,
    ),
];

fn push_raw_json(lua: &mut Lua, raw: &str) {
    match serde_json::from_str::<Value>(raw) {
        Ok(value) => lua.push_json(&value, 0),
        Err(_) => lua.push_nil(),
    }
}

pub fn lazy_field(lua: &mut Lua) -> Outcome {
    let raw = lua.check_bytes(1)?.to_vec();
    let key = lua.check_text(2)?;

    match sonic_rs::get(raw.as_slice(), [key.as_str()]) {
        Ok(found) => {
            let _within = astral_pluto_vm::origins::within(|| key.as_str().into());
            push_raw_json(lua, found.as_raw_str());
        }
        Err(_) => lua.push_nil(),
    }

    Ok(1)
}

pub fn lazy_all(lua: &mut Lua) -> Outcome {
    let raw = lua.check_text(1)?;
    push_raw_json(lua, &raw);

    Ok(1)
}

pub fn register_lazy(lua: &mut Lua) -> Outcome {
    lua.check_type(1, lua::Type::Function)?;
    lua.check_type(2, lua::Type::Function)?;
    lua.check_type(3, lua::Type::Table)?;
    lua.check_type(4, lua::Type::Table)?;

    for (position, key) in [
        (1, crate::json::LAZY_NEW),
        (2, crate::json::LAZY_MATERIALIZE),
        (3, crate::json::LAZY_METATABLE),
        (4, crate::json::RESPONSE_METATABLE),
    ] {
        lua.push_value(position);
        lua.set_field(lua::REGISTRYINDEX, key);
    }

    Ok(0)
}

pub fn mark_task(lua: &mut Lua) -> Outcome {
    lua.mark_task(1);
    Ok(0)
}

pub fn platform_supports(lua: &mut Lua) -> Outcome {
    let path = lua.check_text(1)?;

    if path == "astral.ui.send_event" || path == "astral.messages.act" {
        return push_flag(lua, crate::wire::send_event::is_supported());
    }

    match PLATFORM_GATED.iter().find(|(gated, _)| *gated == path) {
        Some((_, method)) => lua.push_bool(host::platform_has(*method)),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn needs_discord_api(lua: &mut Lua) -> Outcome {
    lua.require_declared(Capability::DiscordApi)?;

    Ok(0)
}

pub fn discord_request(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::DiscordApi)?;

    if !host::platform_has(crate::host::platform_call::Method::DiscordRequest) {
        return Err("astral.discord.request is unavailable on this client".into());
    }

    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;
    let options =
        discord_request_options(lua.to_json(1, 0).unwrap_or(Value::Null)).map_err(str::to_owned)?;

    if shielded_discord_request(options["method"].as_str().unwrap_or_default(), &options) {
        return Err("astral.discord.request: sign-in, MFA, OAuth and account security routes are off limits".into());
    }

    let access = consent(me(lua), &options)?;

    let request = start_request(|plugin| &mut plugin.network_requests, me(lua), lua, 2);
    me(lua).discord_requests.insert(request);
    host::text_origins::asks(request, || address_of(&options, "path"));
    let plugin = me(lua).identifier().to_owned();

    if decision == Decision::Ask {
        return hold_request(lua, request, "astral.discord.request", move || {
            send_or_ask(&plugin, request, access, options)
        });
    }

    if !send_or_ask(&plugin, request, access, options) {
        abandon_request(|plugin| &mut plugin.network_requests, me(lua), lua, request);
        return Err("astral.discord.request: could not start the request".into());
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn cancel_network_request(lua: &mut Lua) -> Outcome {
    cancel_request(
        lua,
        Capability::Network,
        |plugin| &mut plugin.network_requests,
        |request| host::platform_call::Call::CancelNetworkRequest { request },
    )
}

const SHARED_PREFIX: &str = "@";

fn shared_owner(identifier: &str, module: &str) -> Result<&'static Plugin, String> {
    let Some(owner) = super::find(identifier).map(|owner| unsafe { &*owner }) else {
        return Err(format!(
            "shared module '{module}' needs {identifier}, which is not installed"
        ));
    };

    if !super::runnable(owner) {
        return Err(format!(
            "{identifier} is unsigned; turn on developer mode to load its modules"
        ));
    }

    if !owner
        .package
        .shared_modules
        .iter()
        .any(|shared| shared == module)
    {
        return Err(format!(
            "{identifier} does not share a module named '{module}'"
        ));
    }

    Ok(owner)
}

fn marked_module(chunk: &str, source: &str) -> Option<String> {
    let mut insertions = crate::pins::insertions(chunk, source);

    if crate::branches::hunting() {
        insertions.append(&mut crate::branches::insertions(chunk, source));
    }

    (!insertions.is_empty()).then(|| crate::origins::splice(source, insertions))
}

pub fn require(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    let name = lua.check_text(1)?;

    lua.get_field(lua::REGISTRYINDEX, "astral.loaded");
    lua.get_field(-1, &name);

    if lua.kind(-1) != lua::Type::Nil {
        return Ok(1);
    }

    lua.pop(1);

    if let Some(library) = name
        .strip_prefix("pluto:")
        .filter(|library| crate::sandbox::is_pluto_library(library))
    {
        lua.get_field(lua::REGISTRYINDEX, "_LOADED");
        lua.get_field(-1, library);

        return Ok(1);
    }

    let (owner, module) = match name
        .strip_prefix(SHARED_PREFIX)
        .and_then(|rest| rest.split_once('/'))
    {
        Some((identifier, module)) => (shared_owner(identifier, module)?, module),
        None => (&*plugin, name.as_str()),
    };

    let Some((source, bytecode)) = owner
        .package
        .modules
        .get(module)
        .and_then(|found| found.code())
    else {
        return Err(format!(
            "module '{module}' not found in {}",
            owner.identifier()
        ));
    };

    let chunk = format!("={}/{module}", owner.identifier());
    let binary = owner.signed && !bytecode.is_empty();
    crate::live_values::loads(&format!("{}/{module}", owner.identifier()), source);
    let defined;

    let code = if binary {
        bytecode
    } else {
        let marked = core::str::from_utf8(source)
            .ok()
            .and_then(|text| marked_module(&format!("{}/{module}", owner.identifier()), text));
        defined = crate::platform_constants::source_for(
            marked.as_ref().map_or(source, |text| text.as_bytes()),
            crate::platform_constants::current(),
        );
        defined.as_slice()
    };

    let loaded = if binary {
        lua.load(code, &chunk, Mode::Bytecode)
    } else {
        crate::compiler::from_folder(Path::new(&owner.package.directory), || {
            crate::plugins::bytecode_cache::load_source(lua, code, &chunk)
        })
    };

    if !loaded {
        let message = lua.text(-1).unwrap_or_default();
        return Err(message);
    }

    lua.push_str(&name);

    if !lua.pcall(1, 1) {
        let message = lua.text(-1).unwrap_or_default();
        return Err(message);
    }

    if lua.kind(-1) == lua::Type::Nil {
        lua.pop(1);
        lua.push_bool(true);
    }

    lua.push_value(-1);
    lua.set_field(-3, &name);

    Ok(1)
}

fn setting_path(lua: &mut Lua, function: &str) -> Result<Vec<u32>, String> {
    lua.check_type(1, lua::Type::Table)?;
    let count = lua.len(1);

    if !(1..=16).contains(&count) {
        return Err(format!("{function}: a path has 1 to 16 field numbers"));
    }

    let mut path = Vec::with_capacity(count as usize);

    for index in 1..=count {
        lua.raw_get_index(1, index);
        let valid = lua.is_integer(-1);
        let field = lua.to_integer(-1);
        lua.pop(1);

        if !valid || !(1..=((1 << 29) - 1)).contains(&field) {
            return Err(format!(
                "{function}: field numbers are integers from 1 to 536870911"
            ));
        }

        path.push(field as u32);
    }

    Ok(path)
}

pub fn override_setting(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordSettings)?;
    let path = setting_path(lua, "astral.discord.override_setting")?;

    let value =
        match lua.kind(2) {
            lua::Type::Boolean => u64::from(lua.to_bool(2)),
            _ if lua.is_integer(2) && lua.to_integer(2) >= 0 => (lua.to_integer(2)) as u64,
            _ => return Err(
                "astral.discord.override_setting: the value is a boolean or a non-negative integer"
                    .into(),
            ),
        };

    let plugin = me(lua).identifier().to_owned();
    let changed = crate::discord::settings_override::set(&plugin, path, value)
        .map_err(|error| format!("astral.discord.override_setting: {error}"))?;

    if changed {
        crate::discord::settings_override::redispatch();
    }

    push_flag(lua, changed)
}

pub fn clear_setting(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordSettings)?;
    let path = setting_path(lua, "astral.discord.clear_setting")?;
    let plugin = me(lua).identifier().to_owned();
    let changed = crate::discord::settings_override::clear(&plugin, &path);

    if changed {
        crate::discord::settings_override::redispatch();
    }

    push_flag(lua, changed)
}

#[cfg(test)]
mod tests {
    use super::network_options;
    use serde_json::json;

    #[test]
    fn binary_bodies_are_base64_up_to_a_mebibyte() {
        let encoded = crate::host::install::encode_base64(&[0, 255, 1, 254]);
        let options =
            json!({ "url": "https://example.com/upload", "method": "PUT", "body_base64": encoded });
        assert!(network_options(options).is_ok());
        let both = json!({ "url": "https://example.com/upload", "method": "PUT", "body": "x", "body_base64": "AA==" });
        assert!(network_options(both).is_err());
        let invalid = json!({ "url": "https://example.com/upload", "method": "PUT", "body_base64": "not base64!" });
        assert!(network_options(invalid).is_err());
        let large = crate::host::install::encode_base64(&vec![7; (1 << 20) + 1]);
        assert!(network_options(json!({ "url": "https://example.com/upload", "method": "PUT", "body_base64": large })).is_err());
        assert!(
            network_options(json!({ "url": "https://example.com/a", "body_base64": "AA==" }))
                .is_err()
        );
    }
}
