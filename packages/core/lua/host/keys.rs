use core::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use super::api::{Outcome, check_type};
use crate::lua::api::{self as lua, LuaState};
use crate::lua::host::{self as host, Plugin};
use crate::lua::json::to_json;

pub const COMMAND: u8 = 1;
pub const SHIFT: u8 = 2;
pub const OPTION: u8 = 4;
pub const CONTROL: u8 = 8;

const MAX_PER_PLUGIN: usize = 32;
const MAX_TITLE: usize = 64;
const NAMED_INPUTS: &[&str] = &["up", "down", "left", "right", "escape", "tab", "return", "space", "delete"];

#[derive(Clone, Debug, PartialEq)]
pub struct KeyCommand {
    pub id: u64,
    pub input: String,
    pub modifiers: u8,
    pub title: String,
}

pub struct KeyBinding {
    pub reference: c_int,
    pub command: KeyCommand,
}

static SUPPORTED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static PUBLISHED: Mutex<Vec<KeyCommand>> = Mutex::new(Vec::new());

pub fn set_supported(supported: bool) {
    SUPPORTED.store(supported, Ordering::Release);
}

pub fn commands() -> Vec<KeyCommand> {
    PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

pub fn publish() {
    let commands: Vec<KeyCommand> = host::plugins()
        .into_iter()
        .flat_map(|plugin| unsafe { &*plugin }.key_commands.values().map(|binding| binding.command.clone()))
        .collect();
    *PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner) = commands;
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

fn modifier(name: &str) -> Result<u8, String> {
    match name {
        "command" => Ok(COMMAND),
        "shift" => Ok(SHIFT),
        "option" | "alt" => Ok(OPTION),
        "control" => Ok(CONTROL),
        other => Err(format!("astral.keys.register: unknown modifier '{other}'")),
    }
}

fn input_of(spec: &Value) -> Result<String, String> {
    let input = spec.get("input").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    let single = input.chars().count() == 1 && input.chars().all(|character| !character.is_control());
    if single || NAMED_INPUTS.contains(&input.as_str()) {
        Ok(input)
    } else {
        Err("astral.keys.register: input must be one character or up, down, left, right, escape, tab, return, space or delete".into())
    }
}

pub fn parse(spec: &Value, id: u64) -> Result<KeyCommand, String> {
    let input = input_of(spec)?;
    let modifiers = spec
        .get("modifiers")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .try_fold(0u8, |flags, name| Ok::<u8, String>(flags | modifier(name)?))
        })
        .transpose()?
        .unwrap_or(0);
    let title: String = spec
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(MAX_TITLE)
        .collect();
    if title.is_empty() {
        return Err("astral.keys.register: a key command needs a title".into());
    }
    Ok(KeyCommand {
        id,
        input,
        modifiers,
        title,
    })
}

fn caller(state: *mut LuaState) -> Result<&'static mut Plugin, String> {
    let plugin = host::plugin_of(state);
    if plugin.is_null() {
        return Err("astral.keys is only available to plugins".into());
    }
    Ok(unsafe { &mut *plugin })
}

pub unsafe fn register(state: *mut LuaState) -> Outcome {
    if !SUPPORTED.load(Ordering::Acquire) {
        return Err("astral.keys.register is unavailable on this client".into());
    }
    let plugin = caller(state)?;
    unsafe { check_type(state, 1, lua::TTABLE) }?;
    unsafe { check_type(state, 2, lua::TFUNCTION) }?;
    if plugin.key_commands.len() >= MAX_PER_PLUGIN {
        return Err(format!(
            "astral.keys.register: a plugin may register at most {MAX_PER_PLUGIN} key commands"
        ));
    }
    let spec = unsafe { to_json(state, 1, 0) }.unwrap_or(Value::Null);
    let command = parse(&spec, host::next_request())?;
    let id = command.id;
    let reference = unsafe {
        lua::lua_pushvalue(state, 2);
        lua::reference(state)
    };
    plugin.key_commands.insert(id, KeyBinding { reference, command });
    publish();
    unsafe { lua::lua_pushinteger(state, id as i64) };
    Ok(1)
}

pub unsafe fn unregister(state: *mut LuaState) -> Outcome {
    let plugin = caller(state)?;
    let id = unsafe { lua::lua_tointegerx(state, 1, core::ptr::null_mut()) } as u64;
    if let Some(binding) = plugin.key_commands.remove(&id) {
        unsafe { lua::release(state, binding.reference) };
        publish();
    }
    Ok(0)
}

pub fn press(id: u64) -> bool {
    let _held = host::lock();
    let found = host::plugins().into_iter().find_map(|plugin| {
        let binding = unsafe { &*plugin }.key_commands.get(&id)?;
        Some((plugin, binding.reference))
    });
    let Some((plugin, reference)) = found else { return false };
    if !unsafe { (*plugin).running() } {
        return false;
    }
    unsafe { host::push_callback(plugin, reference, false) };
    host::call_or_stop(plugin, 0, 0, "key command");
    true
}
