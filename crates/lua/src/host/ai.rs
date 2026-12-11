use core::ffi::c_int;

use serde_json::{Value, json};

use super::api::Outcome;
use super::{Platform, platform};
use crate::handle::Lua;
use crate::plugins::capability::Capability;

pub const MAX_PROMPT: usize = 32 << 10;
pub const MAX_INSTRUCTIONS: usize = 8 << 10;
pub const MAX_TOKENS: i64 = 4096;

fn unsupported() -> Value {
    json!({ "available": false, "reason": "unsupported_system" })
}

pub fn availability() -> Value {
    match platform("aiAvailability", &json!([])) {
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

pub fn generate(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let prompt = lua.check_text(1)?;
    let options = if lua.is_table(2) {
        lua.to_json(2, 2).unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let instructions = options["instructions"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let maximum_tokens = options["max_tokens"].as_i64().unwrap_or(0);
    lua.check_type(3, crate::api::TFUNCTION)?;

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

    let request = super::start_callback(lua, 3);
    let started = matches!(
        platform(
            "aiGenerate",
            &json!([request, prompt, instructions, maximum_tokens])
        ),
        Platform::Value(Value::Bool(true))
    );

    if !started {
        let reason = availability()["reason"]
            .as_str()
            .unwrap_or("unavailable")
            .to_owned();
        super::release_callback(lua, request);

        return Err(format!(
            "astral.ai.generate: on-device model unavailable ({reason})"
        ));
    }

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
    method: &str,
    arguments: Value,
) -> Outcome {
    let request = super::start_callback(lua, callback);
    let mut arguments = arguments;

    if let Some(list) = arguments.as_array_mut() {
        list.insert(0, json!(request));
    }

    if !matches!(
        platform(method, &arguments),
        Platform::Value(Value::Bool(true))
    ) {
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
    lua.check_type(3, crate::api::TFUNCTION)?;

    if level != "fast" && level != "accurate" {
        return Err("astral.vision.text: level is \"fast\" or \"accurate\"".into());
    }

    start_media(
        lua,
        "astral.vision.text",
        3,
        "visionText",
        json!([data, level]),
    )
}

pub fn speech_available(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Ai)?;
    let language = lua.opt_text(1, "")?;
    let state = match platform("speechAvailability", &json!([language])) {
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
    lua.check_type(3, crate::api::TFUNCTION)?;

    if !SPEECH_FORMATS.contains(&format.as_str()) {
        return Err(format!(
            "astral.speech.transcribe: format is one of {}",
            SPEECH_FORMATS.join(", ")
        ));
    }

    if language.len() > 35 {
        return Err("astral.speech.transcribe: language is a BCP 47 tag".into());
    }

    start_media(
        lua,
        "astral.speech.transcribe",
        3,
        "speechTranscribe",
        json!([data, format, language]),
    )
}
