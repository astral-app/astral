use core::ffi::c_int;
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use astral_pluto_vm::marks::{self, Marks};
use serde_json::Value;

use super::Plugin;
use crate::handle::Lua;
use crate::plugins::package::{PRIVATE_MEDIA_API, PRIVATE_TEXT_API};
use crate::support::address;

const DEEPEST_SPEC: usize = 16;
const MOST_LOGGED: usize = 256;

/// The fields of a sheet, toast or dialog that name something the phone downloads.
const MEDIA_FIELDS: [&str; 6] = [
    "avatar_url",
    "decoration_url",
    "guild_badge_url",
    "icon",
    "image",
    "url",
];

static LOGGED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn described(marks: Marks) -> &'static str {
    if marks.contains(Marks::MESSAGE) {
        "message text"
    } else {
        "account data"
    }
}

fn problem(plugin: &Plugin, marks: Marks, url: &str, call: &str) -> Option<String> {
    if marks.is_empty() {
        return None;
    }

    let host = address::host_of(url);

    if crate::discord::policy::is_discord_host(&host) || plugin.package.lists_network_host(&host) {
        return None;
    }

    if host.is_empty() {
        return Some(format!(
            "{call}: {} is in an address that is not a valid URL",
            described(marks)
        ));
    }

    Some(format!(
        "{call}: {} would go to {host}, which network_hosts in manifest.toml does not list",
        described(marks)
    ))
}

/// Refuses to send text made from messages or account data to a host the manifest does not name.
pub fn check(lua: &Lua, url: &str, call: &str) -> Result<(), String> {
    let Some(plugin) = (unsafe { super::plugin_of(lua).as_ref() }) else {
        return Ok(());
    };

    let Some(problem) = problem(plugin, marks::current(), url, call) else {
        return Ok(());
    };

    if plugin.package.min_api_version >= PRIVATE_TEXT_API {
        return Err(problem);
    }

    super::developer_log(&format!("{}: {problem}", plugin.identifier()));

    Ok(())
}

/// Logs what a redraw would otherwise repeat many times a second.
fn log_once(plugin: &Plugin, problem: &str) {
    let line = format!("{}: {problem}", plugin.identifier());
    let mut logged = LOGGED.lock().unwrap_or_else(PoisonError::into_inner);

    if logged.len() < MOST_LOGGED && logged.insert(line.clone()) {
        super::developer_log(&line);
    }
}

/// The same check for the address of a picture, video or sound that the phone downloads.
pub fn check_media(lua: &Lua, marks: Marks, url: &str, call: &str) -> Result<(), String> {
    unsafe { super::plugin_of(lua).as_ref() }
        .map_or(Ok(()), |plugin| media_allowed(plugin, marks, url, call))
}

fn media_allowed(plugin: &Plugin, marks: Marks, url: &str, call: &str) -> Result<(), String> {
    if !url.starts_with("http") {
        return Ok(());
    }

    let Some(problem) = problem(plugin, marks, url, call) else {
        return Ok(());
    };

    log_once(plugin, &problem);

    if plugin.package.min_api_version >= PRIVATE_MEDIA_API {
        return Err(problem);
    }

    Ok(())
}

/// Leaves out every address in `value`, read from the table on top of the stack, that would carry
/// private text to an unnamed host.
pub fn keep_drawable(plugin: &Plugin, lua: &mut Lua, value: &mut Value, call: &str) {
    match value {
        Value::Object(fields) => fields.retain(|key, item| {
            lua.get_field(-1, key);
            is_drawable(plugin, lua, item, call)
        }),
        Value::Array(items) => {
            let mut index = 0;

            items.retain_mut(|item| {
                index += 1;
                lua.raw_get_index(-1, index);
                is_drawable(plugin, lua, item, call)
            });
        }
        _ => {}
    }
}

fn is_drawable(plugin: &Plugin, lua: &mut Lua, item: &mut Value, call: &str) -> bool {
    if lua.is_table(-1) {
        keep_drawable(plugin, lua, item, call);
        lua.pop(1);

        return true;
    }

    let allowed = !lua.is_string(-1) || may_draw(plugin, lua, -1, call);
    lua.pop(1);

    allowed
}

/// Whether what `plugin` draws may use the address at `index`; a refused one is left out.
pub fn may_draw(plugin: &Plugin, lua: &Lua, index: c_int, call: &str) -> bool {
    let marks = lua.marks_at(index);

    marks.is_empty()
        || lua
            .text(index)
            .is_none_or(|url| media_allowed(plugin, marks, &url, call).is_ok())
}

/// Checks every address in the table at `index`, each by the text it was made from.
pub fn check_media_fields(lua: &mut Lua, index: c_int, call: &str) -> Result<(), String> {
    if marks::current().is_empty() {
        return Ok(());
    }

    let top = lua.top();
    lua.push_value(index);
    let checked = check_fields(lua, call, 0);
    lua.set_top(top);

    checked
}

fn check_fields(lua: &mut Lua, call: &str, depth: usize) -> Result<(), String> {
    if depth >= DEEPEST_SPEC || !lua.is_table(-1) {
        return Ok(());
    }

    lua.push_nil();

    while lua.next(-2) {
        let names_media = lua.kind(-2) == crate::api::Type::String
            && lua
                .text(-2)
                .is_some_and(|name| MEDIA_FIELDS.contains(&name.as_str()));

        if names_media && let Some(url) = lua.text(-1) {
            check_media(lua, lua.marks_at(-1), &url, call)?;
        }

        check_fields(lua, call, depth + 1)?;
        lua.pop(1);
    }

    Ok(())
}
