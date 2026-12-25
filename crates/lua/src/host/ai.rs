use core::ffi::c_int;
use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::api::Outcome;
use super::platform_call::Call;
use super::{Platform, platform};
use crate::handle::Lua;
use crate::plugins::capability::Capability;

pub const MAX_PROMPT: usize = 32 << 10;
pub const MAX_INSTRUCTIONS: usize = 8 << 10;
pub const MAX_TOKENS: i64 = 4096;
pub const MAX_SCHEMA: usize = 16 << 10;
pub const MAX_TOOLS: usize = 8;
pub const MAX_TOOL_NAME: usize = 64;
pub const MAX_TOOL_DESCRIPTION: usize = 1 << 10;
pub const MAX_TOOL_RESULT: usize = 16 << 10;
const SCHEMA_DEPTH: i32 = 8;

type ToolCallbacks = Vec<(String, u64)>;

static TOOLS: Mutex<Option<HashMap<u64, ToolCallbacks>>> = Mutex::new(None);

struct ToolSpec {
    name: String,
    description: String,
    parameters: Value,
    call: c_int,
}

fn unsupported() -> Value {
    json!({ "available": false, "reason": "unsupported_system" })
}

pub fn availability() -> Value {
    match platform(crate::host::platform_call::Call::AiAvailability) {
        Platform::Value(value) if value.is_object() => value,
        _ => unsupported(),
    }
}

pub fn available(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;

    if !lua.push_json_protected(&availability(), 0) {
        return Err("astral.ai.available: could not build the result".into());
    }

    Ok(1)
}

fn field_text(lua: &mut Lua, table: c_int, key: &str) -> String {
    lua.get_field(table, key);
    let text = lua
        .to_json(-1, 1)
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    lua.pop(1);

    text
}

fn field_json(lua: &mut Lua, table: c_int, key: &str) -> Value {
    lua.get_field(table, key);
    let value = lua.to_json(-1, SCHEMA_DEPTH).unwrap_or(Value::Null);
    lua.pop(1);

    value
}

fn checked_schema(schema: &Value, what: &str) -> Result<(), String> {
    if !schema.is_object() {
        return Err(format!("astral.ai.generate: {what} is a JSON Schema table"));
    }

    if crate::json::encoded_length(schema) > MAX_SCHEMA {
        return Err(format!(
            "astral.ai.generate: {what} is at most {MAX_SCHEMA} bytes"
        ));
    }

    Ok(())
}

fn tool_name_valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TOOL_NAME
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn tool_specs(lua: &mut Lua, options: c_int) -> Result<(Vec<ToolSpec>, Option<c_int>), String> {
    if lua.get_field(options, "tools") == crate::api::Type::Nil {
        lua.pop(1);
        return Ok((Vec::new(), None));
    }

    let tools = lua.absolute(-1);

    if !lua.is_table(tools) {
        lua.pop(1);
        return Err("astral.ai.generate: tools is a list of tool tables".into());
    }

    let count = lua.raw_len(tools) as usize;
    let mut specs = Vec::with_capacity(count);
    let mut failure = None;

    if count > MAX_TOOLS {
        failure = Some(format!("astral.ai.generate: at most {MAX_TOOLS} tools"));
    }

    for position in 1..=count.min(MAX_TOOLS) {
        lua.raw_get_index(tools, position as crate::api::Integer);
        let entry = lua.absolute(-1);

        if !lua.is_table(entry) {
            lua.pop(1);
            failure = Some(format!(
                "astral.ai.generate: tool {position} is not a table"
            ));
            break;
        }

        let name = field_text(lua, entry, "name");
        let description = field_text(lua, entry, "description");
        let parameters = field_json(lua, entry, "parameters");
        lua.get_field(entry, "call");
        let call = lua.absolute(-1);

        let problem = if !tool_name_valid(&name) {
            Some(format!(
                "astral.ai.generate: tool {position} needs a name of letters, digits and _ up to {MAX_TOOL_NAME} bytes"
            ))
        } else if description.is_empty() || description.len() > MAX_TOOL_DESCRIPTION {
            Some(format!(
                "astral.ai.generate: tool {name} needs a description up to {MAX_TOOL_DESCRIPTION} bytes"
            ))
        } else if specs.iter().any(|spec: &ToolSpec| spec.name == name) {
            Some(format!("astral.ai.generate: two tools are named {name}"))
        } else if !lua.is_function(call) {
            Some(format!(
                "astral.ai.generate: tool {name} needs a call function"
            ))
        } else {
            checked_schema(&parameters, &format!("tool {name} parameters")).err()
        };

        if let Some(problem) = problem {
            lua.pop(2);
            failure = Some(problem);
            break;
        }

        specs.push(ToolSpec {
            name,
            description,
            parameters,
            call,
        });
    }

    if let Some(failure) = failure {
        lua.pop(lua.top() - tools + 1);
        return Err(failure);
    }

    Ok((specs, Some(tools)))
}

fn register_tools(lua: &mut Lua, specs: &[ToolSpec]) -> Vec<(String, u64)> {
    specs
        .iter()
        .map(|spec| (spec.name.clone(), super::start_callback(lua, spec.call)))
        .collect()
}

fn release_tools(lua: &mut Lua, tools: &[(String, u64)]) {
    for (_, callback) in tools {
        super::release_callback(lua, *callback);
    }
}

fn remember_tools(request: u64, tools: Vec<(String, u64)>) {
    if tools.is_empty() {
        return;
    }

    if let Ok(mut known) = TOOLS.lock() {
        known
            .get_or_insert_with(HashMap::new)
            .insert(request, tools);
    }
}

fn tool_callback(request: u64, name: &str) -> Option<u64> {
    TOOLS
        .lock()
        .ok()?
        .as_ref()?
        .get(&request)
        .and_then(|tools| {
            tools
                .iter()
                .find(|(tool, _)| tool == name)
                .map(|(_, callback)| *callback)
        })
}

fn truncated_result(text: String) -> String {
    if text.len() <= MAX_TOOL_RESULT {
        return text;
    }

    let mut end = MAX_TOOL_RESULT;

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    text[..end].to_owned()
}

/// Runs a plugin's tool for a generation in progress and returns its answer as text for the model.
pub fn call_tool(request: u64, name: &str, arguments: &Value) -> String {
    let _held = super::lock();

    let Some(callback) = tool_callback(request, name) else {
        return format!("error: no tool named {name}");
    };

    let Some((plugin, callback)) =
        super::take_callback(|plugin| plugin.network_requests.get(&callback).cloned())
    else {
        return "error: the plugin that owns this tool stopped".into();
    };

    let Some(mut lua) = super::running_callback(plugin, callback.reference, false) else {
        return "error: the plugin that owns this tool stopped".into();
    };

    if !lua.push_json_protected(arguments, 0) {
        lua.pop(1);
        return "error: the arguments could not be read".into();
    }

    if !callback.call_or_stop(plugin, 1, 1, "ai tool") {
        return format!("error: the {name} tool failed");
    }

    let answer = match lua.to_json(-1, SCHEMA_DEPTH) {
        Some(Value::String(text)) => text,
        Some(Value::Null) | None => String::new(),
        Some(value) => value.to_string(),
    };

    lua.pop(1);

    truncated_result(answer)
}

/// Releases the tools of a finished generation.
pub fn forget_tools(request: u64) {
    let Some(tools) = TOOLS
        .lock()
        .ok()
        .and_then(|mut known| known.as_mut()?.remove(&request))
    else {
        return;
    };

    let _held = super::lock();

    for (_, callback) in tools {
        if let Some((plugin, callback)) =
            super::take_callback(|plugin| plugin.network_requests.remove(&callback))
            && let Some(mut lua) = unsafe { &*plugin }.lua()
        {
            lua.release(callback.reference);
        }
    }
}

pub fn generate(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let prompt = lua.check_text(1)?;
    let has_options = lua.is_table(2);

    let instructions = if has_options {
        field_text(lua, 2, "instructions")
    } else {
        String::new()
    };

    let maximum_tokens = if has_options {
        field_json(lua, 2, "max_tokens").as_i64().unwrap_or(0)
    } else {
        0
    };

    let schema = if has_options {
        field_json(lua, 2, "schema")
    } else {
        Value::Null
    };

    lua.check_type(3, crate::api::Type::Function)?;

    if prompt.is_empty() || prompt.len() > MAX_PROMPT {
        return Err(format!(
            "astral.ai.generate: prompt is 1 to {MAX_PROMPT} bytes"
        ));
    }

    if instructions.len() > MAX_INSTRUCTIONS {
        return Err(format!(
            "astral.ai.generate: instructions are at most {MAX_INSTRUCTIONS} bytes"
        ));
    }

    if !(0..=MAX_TOKENS).contains(&maximum_tokens) {
        return Err(format!(
            "astral.ai.generate: max_tokens is 0 to {MAX_TOKENS}"
        ));
    }

    if !schema.is_null() {
        checked_schema(&schema, "schema")?;
    }

    let (specs, tools_base) = if has_options {
        tool_specs(lua, 2)?
    } else {
        (Vec::new(), None)
    };

    let spec = json!({
        "schema": schema,
        "tools": specs
            .iter()
            .map(|spec| json!({ "name": spec.name, "description": spec.description, "parameters": spec.parameters }))
            .collect::<Vec<_>>(),
    });
    let tools = register_tools(lua, &specs);

    if let Some(base) = tools_base {
        lua.pop(lua.top() - base + 1);
    }

    let request = super::start_callback(lua, 3);
    let started = matches!(
        platform(crate::host::platform_call::Call::AiGenerate {
            request,
            prompt: &prompt,
            instructions: &instructions,
            maximum_tokens,
            spec: &spec.to_string()
        }),
        Platform::Value(Value::Bool(true))
    );

    if !started {
        let reason = availability()["reason"]
            .as_str()
            .unwrap_or("unavailable")
            .to_owned();
        super::release_callback(lua, request);
        release_tools(lua, &tools);

        return Err(format!(
            "astral.ai.generate: on-device model unavailable ({reason})"
        ));
    }

    remember_tools(request, tools);
    lua.push_integer(request as i64);

    Ok(1)
}

pub const MAX_MEDIA: usize = 4 << 20;
pub const SPEECH_FORMATS: [&str; 6] = ["m4a", "wav", "caf", "mp3", "aiff", "aac"];

fn media(lua: &Lua, call: &str) -> Result<String, String> {
    let bytes = lua.check_bytes(1)?;

    if bytes.is_empty() || bytes.len() > MAX_MEDIA {
        return Err(format!("{call}: data is 1 byte to 4 MiB"));
    }

    Ok(super::install::encode_base64(bytes))
}

fn start_media(
    lua: &mut Lua,
    call: &str,
    callback: c_int,
    started: impl FnOnce(u64) -> bool,
) -> Outcome {
    let request = super::start_callback(lua, callback);

    if !started(request) {
        super::release_callback(lua, request);

        return Err(format!("{call}: unavailable on this device"));
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn vision_text(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let data = media(lua, "astral.vision.text")?;

    let options = if lua.is_table(2) {
        lua.to_json(2, 2).unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    let level = options["level"].as_str().unwrap_or("accurate").to_owned();
    lua.check_type(3, crate::api::Type::Function)?;

    if level != "fast" && level != "accurate" {
        return Err("astral.vision.text: level is \"fast\" or \"accurate\"".into());
    }

    start_media(lua, "astral.vision.text", 3, |request| {
        matches!(
            platform(Call::VisionText {
                request,
                data: &data,
                level: &level,
            }),
            Platform::Value(Value::Bool(true))
        )
    })
}

pub fn speech_available(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let language = lua.opt_text(1, "")?;

    let state = match platform(crate::host::platform_call::Call::SpeechAvailability {
        language: &language,
    }) {
        Platform::Value(value) if value.is_object() => value,
        _ => unsupported(),
    };

    if !lua.push_json_protected(&state, 0) {
        return Err("astral.speech.available: could not build the result".into());
    }

    Ok(1)
}

pub fn speech_transcribe(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let data = media(lua, "astral.speech.transcribe")?;

    let options = if lua.is_table(2) {
        lua.to_json(2, 2).unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    let format = options["format"].as_str().unwrap_or("m4a").to_owned();
    let language = options["language"].as_str().unwrap_or_default().to_owned();
    lua.check_type(3, crate::api::Type::Function)?;

    if !SPEECH_FORMATS.contains(&format.as_str()) {
        return Err(format!(
            "astral.speech.transcribe: format is one of {}",
            SPEECH_FORMATS.join(", ")
        ));
    }

    if language.len() > 35 {
        return Err("astral.speech.transcribe: language is a BCP 47 tag".into());
    }

    start_media(lua, "astral.speech.transcribe", 3, |request| {
        matches!(
            platform(Call::SpeechTranscribe {
                request,
                data: &data,
                format: &format,
                language: &language,
            }),
            Platform::Value(Value::Bool(true))
        )
    })
}
