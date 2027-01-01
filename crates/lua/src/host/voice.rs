use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::enums::Event;
use crate::handle::Lua;
use crate::host::api::Outcome;
use crate::plugins::capability::Capability;

const SPEAKING: i64 = 5;
const CLIENT_CONNECT: i64 = 12;
const CLIENT_DISCONNECT: i64 = 13;
const CLIENTS_CONNECT: i64 = 11;
const SESSION_DESCRIPTION: i64 = 4;
const VIDEO: i64 = 12;
const MAX_STREAMS: usize = 8;

const VOICE_KINDS: [&str; 5] = [
    "INITIAL_GUILD",
    "READY",
    "READY_SUPPLEMENTAL",
    "GUILD_CREATE",
    "VOICE_STATE_UPDATE",
];

const LISTED_STATE: &[u8] = b"\"voice_states\":[{";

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
const RESTART: Duration = Duration::from_secs(5);

/// One person in a call, small enough to keep for everyone while no plugin asks.
#[derive(Clone, Copy)]
struct State {
    channel: u64,
    guild: u64,
    flags: u8,
}

#[derive(Clone, Default)]
struct Voice {
    me: String,
    states: BTreeMap<u64, State>,
    /// The server Discord sent before the list of the others, which leaves it out.
    first: Option<u64>,
    ssrcs: BTreeMap<u64, String>,
    speaking: BTreeSet<String>,
    unfollowed: Option<Instant>,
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
    first: None,
    ssrcs: BTreeMap::new(),
    speaking: BTreeSet::new(),
    unfollowed: None,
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
    voice_states: Vec<Received>,
}

#[derive(Deserialize)]
struct Received {
    user_id: String,
    channel_id: Option<String>,
    guild_id: Option<String>,
    #[serde(default)]
    self_mute: bool,
    #[serde(default)]
    self_deaf: bool,
    #[serde(default)]
    self_video: bool,
    #[serde(default)]
    self_stream: bool,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    deaf: bool,
    #[serde(default)]
    suppress: bool,
}

impl Received {
    fn state(&self, guild: Option<&str>) -> Option<State> {
        let raised = [
            self.self_mute,
            self.self_deaf,
            self.self_video,
            self.self_stream,
            self.mute,
            self.deaf,
            self.suppress,
        ];
        let guild = self.guild_id.as_deref().or(guild);

        Some(State {
            channel: self.channel_id.as_deref()?.parse().ok()?,
            guild: guild.and_then(|guild| guild.parse().ok()).unwrap_or(0),
            flags: raised
                .iter()
                .enumerate()
                .fold(0, |flags, (bit, raised)| flags | (u8::from(*raised) << bit)),
        })
    }
}

impl State {
    fn describe(self, user: u64) -> Value {
        let mut described = json!({
            "user_id": user.to_string(),
            "channel_id": self.channel.to_string(),
        });

        if self.guild != 0 {
            described["guild_id"] = self.guild.to_string().into();
        }

        for (bit, field) in STATE_FIELDS.iter().enumerate() {
            described[field] = (self.flags & (1 << bit) != 0).into();
        }

        described
    }
}

fn voice() -> std::sync::MutexGuard<'static, Voice> {
    VOICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn field<T: serde::de::DeserializeOwned>(message: &[u8], path: &[&str]) -> Option<T> {
    let raw = sonic_rs::get(message, path).ok()?;
    serde_json::from_str(raw.as_raw_str()).ok()
}

fn insert(voice: &mut Voice, received: &Received, guild: Option<&str>) {
    let Ok(user) = received.user_id.parse() else {
        return;
    };

    match received.state(guild) {
        Some(state) if voice.states.len() < MAX_STATES || voice.states.contains_key(&user) => {
            voice.states.insert(user, state);
        }
        Some(_) => {}
        None => {
            voice.states.remove(&user);
        }
    }
}

fn learn_listed(voice: &mut Voice, message: &[u8]) {
    if !crate::support::bytes::contains(message, LISTED_STATE) {
        return;
    }

    let guilds: Vec<GuildVoice> = field(message, &["d", "guilds"]).unwrap_or_default();

    for guild in guilds {
        for state in &guild.voice_states {
            insert(voice, state, Some(&guild.id));
        }
    }
}

fn learn_ready(message: &[u8]) {
    let mut fresh = Voice {
        me: field(message, &["d", "user", "id"]).unwrap_or_default(),
        ..Voice::default()
    };

    let mut voice = voice();

    if let Some(first) = voice.first {
        fresh.states = core::mem::take(&mut voice.states);
        fresh.states.retain(|_, state| state.guild == first);
    }

    learn_listed(&mut fresh, message);
    *voice = fresh;
}

fn learn_guild(message: &[u8]) -> Option<u64> {
    let guild = field::<GuildVoice>(message, &["d"])?;
    let id = guild.id.parse().ok()?;

    let mut voice = voice();
    voice.states.retain(|_, state| state.guild != id);

    for state in &guild.voice_states {
        insert(&mut voice, state, Some(&guild.id));
    }

    Some(id)
}

fn learn_update(message: &[u8]) -> Option<Value> {
    let update: Received = field(message, &["d"])?;
    let user: u64 = update.user_id.parse().ok()?;
    let mut voice = voice();
    let channel_of = |voice: &Voice| voice.states.get(&user).map(|state| state.channel);
    let previous = channel_of(&voice);
    insert(&mut voice, &update, None);
    let is_me = update.user_id == voice.me;

    if is_me && previous != channel_of(&voice) {
        voice.speaking.clear();
        voice.ssrcs.clear();
        forget_media();
    }

    let mut payload = voice.states.get(&user).map_or_else(
        || json!({ "user_id": update.user_id }),
        |state| state.describe(user),
    );
    payload["me"] = is_me.into();

    Some(payload)
}

/// Follows calls even while no plugin asks, so one turned on during a call knows who is there.
pub fn observe_gateway(message: &[u8], kind: &crate::host::events::EventKind) {
    let crate::host::events::EventKind::Named(kind) = kind else {
        return;
    };

    if !VOICE_KINDS.contains(&kind.as_str()) {
        return;
    }

    match kind.as_str() {
        "READY" => learn_ready(message),
        "READY_SUPPLEMENTAL" => learn_listed(&mut voice(), message),
        "INITIAL_GUILD" => {
            let first = learn_guild(message);
            voice().first = first;
        }
        "GUILD_CREATE" => {
            learn_guild(message);
        }
        _ => {
            if let Some(payload) = learn_update(message) {
                crate::host::events::emit_payload(Event::VoiceState, &payload);
            }
        }
    }
}

/// Drops who is in which call when Discord's events did not pass through astral for a while, since
/// the list is out of date then. A plugin that only restarts keeps it.
pub(super) fn note_running_plugins() {
    let is_followed = crate::host::events::needs_gateway_events();
    let mut voice = voice();

    if !is_followed {
        voice.unfollowed.get_or_insert_with(Instant::now);
        return;
    }

    let is_outdated = voice
        .unfollowed
        .take()
        .is_some_and(|since| since.elapsed() >= RESTART);

    if is_outdated {
        *voice = Voice::default();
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
    ) {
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
    let me = voice.me.parse().ok()?;

    voice.states.get(&me).map(|state| state.describe(me))
}

fn channel_members(channel: &str) -> Vec<Value> {
    let voice = voice();

    let Ok(channel) = channel.parse::<u64>() else {
        return Vec::new();
    };

    voice
        .states
        .iter()
        .filter(|(_, state)| state.channel == channel)
        .map(|(id, state)| {
            let mut member = state.describe(*id);
            let user = id.to_string();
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
