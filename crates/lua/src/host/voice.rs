use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::enums::Event;
use crate::handle::Lua;
use crate::host;
use crate::host::api::Outcome;
use crate::plugins::capability::Capability;

const SPEAKING: i64 = 5;
const CLIENT_CONNECT: i64 = 12;
const CLIENT_DISCONNECT: i64 = 13;
const CLIENTS_CONNECT: i64 = 11;
const SESSION_DESCRIPTION: i64 = 4;
const VIDEO: i64 = 12;
const MAX_STREAMS: usize = 8;
const VOICE_KINDS: [&str; 3] = ["READY", "GUILD_CREATE", "VOICE_STATE_UPDATE"];
const STATE_FIELDS: [&str; 7] = [
    "self_mute",
    "self_deaf",
    "self_video",
    "self_stream",
    "mute",
    "deaf",
    "suppress",
];
const MAX_STATES: usize = 50_000;

#[derive(Clone, Default)]
struct Voice {
    me: String,
    states: BTreeMap<String, Value>,
    ssrcs: BTreeMap<u64, String>,
    speaking: BTreeSet<String>,
}

#[derive(Clone, Default)]
struct Media {
    audio_codec: Option<String>,
    video_codec: Option<String>,
    streams: Vec<Value>,
}

static MEDIA: Mutex<Media> = Mutex::new(Media {
    audio_codec: None,
    video_codec: None,
    streams: Vec::new(),
});

fn media() -> std::sync::MutexGuard<'static, Media> {
    MEDIA
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn stream_quality(stream: &Value) -> Value {
    let resolution = stream.get("max_resolution").unwrap_or(&Value::Null);
    let mut quality = json!({});

    for (from, to) in [
        ("rid", "rid"),
        ("type", "type"),
        ("active", "active"),
        ("quality", "quality"),
        ("max_bitrate", "bitrate"),
        ("max_framerate", "framerate"),
    ] {
        if let Some(value) = stream.get(from).filter(|value| !value.is_null()) {
            quality[to] = value.clone();
        }
    }

    for key in ["width", "height"] {
        if let Some(value) = resolution.get(key).filter(|value| value.is_number()) {
            quality[key] = value.clone();
        }
    }

    quality
}

fn observe_media(op: i64, data: &Value) {
    match op {
        SESSION_DESCRIPTION => {
            let mut media = media();
            media.audio_codec = text(data, "audio_codec").or(media.audio_codec.take());
            media.video_codec = text(data, "video_codec").or(media.video_codec.take());
        }
        VIDEO => {
            if let Some(streams) = data.get("streams").and_then(Value::as_array) {
                media().streams = streams
                    .iter()
                    .take(MAX_STREAMS)
                    .map(stream_quality)
                    .collect();
            }
        }
        _ => {}
    }
}

pub fn forget_media() {
    *media() = Media::default();
}

static VOICE: Mutex<Voice> = Mutex::new(Voice {
    me: String::new(),
    states: BTreeMap::new(),
    ssrcs: BTreeMap::new(),
    speaking: BTreeSet::new(),
});

/// Who is in which voice channel and how they stream, at one moment.
#[derive(Clone)]
pub struct Moment {
    voice: Voice,
    media: Media,
}

pub fn moment() -> Moment {
    Moment {
        voice: voice().clone(),
        media: media().clone(),
    }
}

pub fn put_back(moment: &Moment) {
    voice().clone_from(&moment.voice);
    media().clone_from(&moment.media);
}

#[derive(Deserialize)]
struct GuildVoice {
    id: String,
    #[serde(default)]
    voice_states: Vec<Value>,
}

fn voice() -> std::sync::MutexGuard<'static, Voice> {
    VOICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn compact(state: &Value, guild: Option<&str>) -> Option<(String, Value)> {
    let user = text(state, "user_id")?;
    let channel = text(state, "channel_id")?;
    let mut compacted = json!({ "user_id": user, "channel_id": channel });

    if let Some(guild) = text(state, "guild_id").or_else(|| guild.map(str::to_owned)) {
        compacted["guild_id"] = guild.into();
    }

    for field in STATE_FIELDS {
        compacted[field] = state
            .get(field)
            .and_then(Value::as_bool)
            .unwrap_or(false)
            .into();
    }

    Some((user, compacted))
}

pub fn tracking() -> bool {
    let _held = host::lock();

    host::plugins().into_iter().any(|plugin| {
        let plugin = unsafe { &*plugin };
        plugin.running() && plugin.permissions.contains(&Capability::DiscordVoice)
    })
}

fn field<T: serde::de::DeserializeOwned>(message: &[u8], path: &[&str]) -> Option<T> {
    let raw = sonic_rs::get(message, path).ok()?;
    serde_json::from_str(raw.as_raw_str()).ok()
}

fn insert(voice: &mut Voice, user: String, state: Value) {
    if voice.states.len() < MAX_STATES || voice.states.contains_key(&user) {
        voice.states.insert(user, state);
    }
}

fn learn_ready(message: &[u8]) {
    let me: Option<String> = field(message, &["d", "user", "id"]);
    let guilds: Vec<GuildVoice> = field(message, &["d", "guilds"]).unwrap_or_default();
    let mut voice = voice();
    *voice = Voice::default();
    voice.me = me.unwrap_or_default();

    for guild in guilds {
        for state in &guild.voice_states {
            if let Some((user, state)) = compact(state, Some(&guild.id)) {
                insert(&mut voice, user, state);
            }
        }
    }
}

fn learn_guild(message: &[u8]) {
    let Some(guild) = field::<GuildVoice>(message, &["d"]) else {
        return;
    };
    let mut voice = voice();
    voice
        .states
        .retain(|_, state| state.get("guild_id").and_then(Value::as_str) != Some(&guild.id));

    for state in &guild.voice_states {
        if let Some((user, state)) = compact(state, Some(&guild.id)) {
            insert(&mut voice, user, state);
        }
    }
}

fn learn_update(message: &[u8]) -> Option<Value> {
    let update: Value = field(message, &["d"])?;
    let user = text(&update, "user_id")?;
    let mut voice = voice();
    let previous = voice
        .states
        .get(&user)
        .and_then(|state| text(state, "channel_id"));

    match compact(&update, None) {
        Some((user, state)) => insert(&mut voice, user, state),
        None => {
            voice.states.remove(&user);
        }
    }

    if user == voice.me && previous != text(&update, "channel_id") {
        voice.speaking.clear();
        voice.ssrcs.clear();
        forget_media();
    }

    let mut payload = voice
        .states
        .get(&user)
        .cloned()
        .unwrap_or_else(|| json!({ "user_id": user }));
    payload["me"] = (user == voice.me).into();

    Some(payload)
}

pub fn observe_gateway(message: &[u8], kind: &crate::host::events::EventKind) {
    let crate::host::events::EventKind::Named(kind) = kind else {
        return;
    };

    if !VOICE_KINDS.contains(&kind.as_str()) || !tracking() {
        return;
    }

    match kind.as_str() {
        "READY" => learn_ready(message),
        "GUILD_CREATE" => learn_guild(message),
        _ => {
            if let Some(payload) = learn_update(message) {
                crate::host::events::emit_payload(Event::VoiceState, &payload);
            }
        }
    }
}

fn set_speaking(user: &str, speaking: bool) -> bool {
    let mut voice = voice();

    if speaking {
        voice.speaking.insert(user.to_owned())
    } else {
        voice.speaking.remove(user)
    }
}

fn speaking_user(data: &Value, outgoing: bool) -> Option<String> {
    if outgoing {
        let me = voice().me.clone();
        return (!me.is_empty()).then_some(me);
    }

    if let Some(user) = text(data, "user_id") {
        if let Some(ssrc) = data.get("ssrc").and_then(Value::as_u64) {
            voice().ssrcs.insert(ssrc, user.clone());
        }

        return Some(user);
    }

    let ssrc = data.get("ssrc").and_then(Value::as_u64)?;
    voice().ssrcs.get(&ssrc).cloned()
}

fn emit_speaking(user: &str, speaking: bool) {
    if set_speaking(user, speaking) {
        crate::host::events::emit_payload(
            Event::VoiceSpeaking,
            &json!({ "user_id": user, "speaking": speaking, "me": user == voice().me }),
        );
    }
}

pub fn observe_voice(op: i64, data: &Value, outgoing: bool) {
    observe_media(op, data);

    if !matches!(
        op,
        SPEAKING | CLIENT_CONNECT | CLIENT_DISCONNECT | CLIENTS_CONNECT
    ) || !tracking()
    {
        return;
    }

    match op {
        SPEAKING => {
            let Some(user) = speaking_user(data, outgoing) else {
                return;
            };
            let speaking = data.get("speaking").and_then(Value::as_i64).unwrap_or(0) != 0;
            emit_speaking(&user, speaking);
        }
        CLIENT_DISCONNECT => {
            if let Some(user) = text(data, "user_id") {
                emit_speaking(&user, false);
                voice().ssrcs.retain(|_, known| *known != user);
            }
        }
        _ => {}
    }
}

fn own_state() -> Option<Value> {
    let voice = voice();
    voice.states.get(&voice.me).cloned()
}

fn channel_members(channel: &str) -> Vec<Value> {
    let voice = voice();

    voice
        .states
        .values()
        .filter(|state| state.get("channel_id").and_then(Value::as_str) == Some(channel))
        .map(|state| {
            let mut member = state.clone();
            let user = text(state, "user_id").unwrap_or_default();
            member["speaking"] = voice.speaking.contains(&user).into();
            member["me"] = (user == voice.me).into();
            member
        })
        .collect()
}

pub fn state(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordVoice)?;

    match own_state() {
        Some(state) => lua.push_json(&state, 0),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn members(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordVoice)?;
    let requested = lua.opt_text(1, "")?;
    let channel = if requested.is_empty() {
        own_state()
            .and_then(|state| text(&state, "channel_id"))
            .unwrap_or_default()
    } else {
        requested
    };

    lua.push_json(&Value::Array(channel_members(&channel)), 0);
    Ok(1)
}

pub fn media_state(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordVoice)?;
    let state = {
        let media = media();
        let mut state = json!({ "streams": media.streams });

        if let Some(codec) = &media.audio_codec {
            state["audio_codec"] = codec.clone().into();
        }

        if let Some(codec) = &media.video_codec {
            state["video_codec"] = codec.clone().into();
        }

        state
    };

    lua.push_json(&state, 0);
    Ok(1)
}

pub fn speaking(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordVoice)?;
    let speaking: Vec<Value> = voice()
        .speaking
        .iter()
        .map(|user| Value::String(user.clone()))
        .collect();
    lua.push_json(&Value::Array(speaking), 0);
    Ok(1)
}
