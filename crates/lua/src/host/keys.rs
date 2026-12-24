use core::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use super::api::Outcome;
use crate::api as lua;
use crate::handle::Lua;
use crate::host;

pub const COMMAND: u8 = 1;
pub const SHIFT: u8 = 2;
pub const OPTION: u8 = 4;
pub const CONTROL: u8 = 8;

const MAX_PER_PLUGIN: usize = 32;
const MAX_TITLE: usize = 64;

const NAMED_INPUTS: &[&str] = &[
    "up", "down", "left", "right", "escape", "tab", "return", "space", "delete",
];

#[derive(Clone, Debug, PartialEq)]
pub struct KeyCommand {
    pub id: u64,
    pub input: String,
    pub modifiers: u8,
    pub title: String,
}

type BuiltIn = (KeyCommand, fn());

pub struct KeyBinding {
    pub reference: c_int,
    pub command: KeyCommand,
}

static SUPPORTED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static PUBLISHED: Mutex<Vec<KeyCommand>> = Mutex::new(Vec::new());
static BUILT_IN: Mutex<Option<BuiltIn>> = Mutex::new(None);

pub fn set_supported(supported: bool) {
    SUPPORTED.store(supported, Ordering::Release);
}

fn built_in() -> Option<BuiltIn> {
    BUILT_IN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub fn set_built_in(command: KeyCommand, run: fn()) {
    *BUILT_IN.lock().unwrap_or_else(PoisonError::into_inner) = Some((command, run));
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

pub fn commands() -> Vec<KeyCommand> {
    built_in()
        .map(|(command, _)| command)
        .into_iter()
        .chain(
            PUBLISHED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        )
        .collect()
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

pub fn publish() {
    let commands: Vec<KeyCommand> = host::plugins()
        .into_iter()
        .flat_map(|plugin| {
            unsafe { &*plugin }
                .key_commands
                .values()
                .map(|binding| binding.command.clone())
        })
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
    let input = spec
        .get("input")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let single =
        input.chars().count() == 1 && input.chars().all(|character| !character.is_control());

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

pub fn register(lua: &mut Lua) -> Outcome {
    if !SUPPORTED.load(Ordering::Acquire) {
        return Err("astral.keys.register is unavailable on this client".into());
    }

    lua.check_type(1, lua::Type::Table)?;
    lua.check_type(2, lua::Type::Function)?;

    let registered = lua
        .plugin()
        .map(|plugin| plugin.key_commands.len())
        .ok_or("astral.keys is only available to plugins")?;

    if registered >= MAX_PER_PLUGIN {
        return Err(format!(
            "astral.keys.register: a plugin may register at most {MAX_PER_PLUGIN} key commands"
        ));
    }

    let spec = lua.to_json(1, 0).unwrap_or(Value::Null);
    let command = parse(&spec, host::next_request())?;
    let id = command.id;
    lua.push_value(2);
    let reference = lua.reference();

    if let Some(plugin) = lua.plugin_mut() {
        plugin
            .key_commands
            .insert(id, KeyBinding { reference, command });
    }

    publish();
    lua.push_integer(id as i64);

    Ok(1)
}

pub fn unregister(lua: &mut Lua) -> Outcome {
    let id = lua.to_integer(1) as u64;
    let removed = lua
        .plugin_mut()
        .ok_or("astral.keys is only available to plugins")?
        .key_commands
        .remove(&id);

    if let Some(binding) = removed {
        lua.release(binding.reference);
        publish();
    }

    Ok(0)
}

pub fn press(id: u64) -> bool {
    if let Some((_, run)) = built_in().filter(|(command, _)| command.id == id) {
        run();
        return true;
    }

    let _held = host::lock();
    let found = host::plugins().into_iter().find_map(|plugin| {
        let binding = unsafe { &*plugin }.key_commands.get(&id)?;
        Some((plugin, binding.reference))
    });

    let Some((plugin, reference)) = found else {
        return false;
    };

    if !unsafe { (*plugin).running() } {
        return false;
    }

    unsafe { host::push_callback(plugin, reference, false) };
    host::call_or_stop(plugin, 0, 0, "key command");
    true
}
