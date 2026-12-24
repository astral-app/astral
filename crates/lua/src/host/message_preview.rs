use core::cell::Cell;
use core::ffi::c_int;

use astral_pluto_vm::marks::{self, Marks};

use super::api::Outcome;
use super::{Plugin, events};
use crate::api as lua;
use crate::handle::Lua;

const OPERATION: &str = "preview";
const STAGE: &str = "messages.hook preview";
const MOST_HOOKS: usize = 16;

std::thread_local! {
    static PREVIEWING: Cell<bool> = const { Cell::new(false) };
}

struct Turn;

impl Turn {
    fn take() -> Option<Turn> {
        (!PREVIEWING.replace(true)).then_some(Turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        PREVIEWING.set(false);
    }
}

enum Asked {
    Same,
    Text(String),
    Unsent,
}

pub fn register(lua: &mut Lua) -> Outcome {
    lua.check_type(1, lua::Type::Function)?;
    let reference = lua.reference_at(1);
    let hooks = &mut unsafe { &mut *super::plugin_of(lua) }.send_previews;

    if hooks.len() >= MOST_HOOKS {
        lua.release(reference);
        return Err(format!(
            "astral.messages.hook: at most {MOST_HOOKS} send functions per plugin"
        ));
    }

    hooks.push(reference);

    Ok(0)
}

fn ask(plugin: *mut Plugin, hook: c_int, channel: &str, text: &str) -> Option<Asked> {
    let _turn = events::plugin_turn(plugin)?;
    let mut lua = Lua::of_plugin(unsafe { &*plugin })?;
    let top = lua.top();
    let _marks = marks::Scope::with(Marks::MESSAGE);
    lua.push_reference(hook);
    lua.push_str(text);
    lua.push_str(channel);

    if !super::call(plugin, 2, 1, STAGE) {
        lua.set_top(top);
        super::callback_failed(plugin);
        return None;
    }

    let answer = match lua.kind(-1) {
        lua::Type::Boolean if !lua.to_bool(-1) => Asked::Unsent,
        lua::Type::String => lua.text(-1).map_or(Asked::Same, Asked::Text),
        _ => Asked::Same,
    };

    lua.set_top(top);

    Some(answer)
}

/// What every plugin would turn this text into, or nothing when one would not send it.
fn preview(channel: &str, text: &str) -> Option<String> {
    let mut text = events::transform_outgoing_message(channel, OPERATION, text)
        .unwrap_or_else(|| text.to_owned());

    for plugin in super::plugins() {
        for hook in unsafe { &*plugin }.send_previews.clone() {
            if !unsafe { &*plugin }.running()
                || !super::scopes::allows_id(unsafe { (*plugin).identifier() }, channel)
            {
                break;
            }

            match ask(plugin, hook, channel, &text) {
                Some(Asked::Text(changed)) => text = changed,
                Some(Asked::Unsent) => return None,
                Some(Asked::Same) | None => {}
            }
        }
    }

    Some(text)
}

pub fn preview_message(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    let open = super::hooks::snowflake(crate::wire::ids::current_channel());
    let channel = lua.opt_text(2, &open)?;

    let Some(_turn) = Turn::take() else {
        return Err("astral.messages.preview: a preview is already being made".into());
    };

    let previewed = preview(&channel, &text);
    let _marks = marks::Scope::with(Marks::MESSAGE);

    match previewed {
        Some(text) => lua.push_str(&text),
        None => lua.push_nil(),
    }

    Ok(1)
}
