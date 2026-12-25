use serde_json::{Value, json};

use crate::permissions::{
    MANAGE_CHANNELS, MOVE_MEMBERS, MUTE_MEMBERS, REQUEST_TO_SPEAK, USE_SOUNDBOARD,
};
use crate::rest::{Answer, Call, Refusal, invalid, missing_permissions, refuse, unknown};
use crate::state::{STAGE, World, text};

const MODERATES: u64 = MANAGE_CHANNELS | MUTE_MEMBERS | MOVE_MEMBERS;
const TOPIC: usize = 120;
const MEMBERS_ONLY: u64 = 2;
const STAGE_STARTED: u64 = 27;
const STAGE_ENDED: u64 = 28;
const STAGE_TOPIC: u64 = 31;

const STANDARD_SOUNDS: [(&str, &str, &str); 7] = [
    ("1", "quack", "🦆"),
    ("2", "airhorn", "🔊"),
    ("3", "cricket", "🦗"),
    ("4", "golf clap", "👏"),
    ("5", "sad horn", "🎺"),
    ("7", "ba dum tss", "🥁"),
    ("8", "cricket night", "🌙"),
];

fn unknown_stage() -> Refusal {
    unknown(10067, "Stage Instance")
}

/// The sounds every account can play.
pub(crate) fn standard_sounds() -> Value {
    STANDARD_SOUNDS
        .iter()
        .map(|(id, name, emoji)| {
            json!({ "sound_id": id, "name": name, "volume": 1.0, "emoji_id": null, "emoji_name": emoji, "available": true })
        })
        .collect()
}

impl World {
    pub(crate) fn moderates_stage(&self, channel: &str, user: &str) -> bool {
        self.permissions(user, channel) & MODERATES == MODERATES
    }

    /// Whether someone who enters a stage only listens at first.
    pub(crate) fn listens_at(&self, channel: &str, user: &str) -> bool {
        self.channels
            .get(channel)
            .is_some_and(|found| found["type"] == STAGE)
            && !self.moderates_stage(channel, user)
    }

    fn stage(&self, channel: &str) -> Result<(String, Value), Refusal> {
        let guild = self.guild_of(channel).ok_or_else(unknown_stage)?;
        let stage = self
            .guilds
            .get(&guild)
            .and_then(|found| found.stages.get(channel))
            .cloned()
            .ok_or_else(unknown_stage)?;

        Ok((guild, stage))
    }

    pub(crate) fn stage_route(&mut self, call: &Call<'_>, rest: &[&str]) -> Option<Answer> {
        match (call.method, rest) {
            ("POST", []) => Some(self.open_stage(call.body)),
            ("GET", [channel]) => Some(self.stage(channel).map(|(_, stage)| stage)),
            ("PATCH", [channel]) => Some(self.edit_stage(channel, call.body)),
            ("DELETE", [channel]) => Some(self.close_stage(channel)),
            _ => None,
        }
    }

    fn stage_notice(&mut self, channel: &str, kind: u64, topic: &str) {
        let me = self.me.clone();
        let mut message = self.compose(channel, &me, topic);
        message["type"] = json!(kind);
        self.post(message);
    }

    fn open_stage(&mut self, body: &Value) -> Answer {
        let channel = text(body, "channel_id").to_owned();
        let found = self.readable(&channel)?;

        if found["type"] != STAGE {
            return Err(refuse(
                400,
                50024,
                "Cannot execute action on this channel type",
            ));
        }

        if !self.moderates_stage(&channel, &self.me) {
            return Err(missing_permissions());
        }

        if text(body, "topic").trim().is_empty() {
            return Err(invalid(
                "topic",
                "BASE_TYPE_REQUIRED",
                "This field is required",
            ));
        }

        crate::limits::at_most(body, "topic", TOPIC)?;
        let guild = text(&found, "guild_id").to_owned();

        if self.guilds[&guild].stages.contains_key(&channel) {
            return Err(refuse(400, 150_006, "The Stage is already open"));
        }

        let stage = json!({
            "id": self.fresh_id(), "guild_id": guild, "channel_id": channel, "topic": body["topic"],
            "privacy_level": MEMBERS_ONLY, "discoverable_disabled": true, "invite_code": null,
            "guild_scheduled_event_id": body["guild_scheduled_event_id"],
        });
        self.keep_stage(&guild, &channel, stage.clone(), "STAGE_INSTANCE_CREATE");
        self.stage_notice(&channel, STAGE_STARTED, text(body, "topic"));

        Ok(stage)
    }

    fn keep_stage(&mut self, guild: &str, channel: &str, stage: Value, kind: &str) {
        if let Some(found) = self.guilds.get_mut(guild) {
            found.stages.insert(channel.to_owned(), stage.clone());
        }

        self.emit(kind, stage);
    }

    fn edit_stage(&mut self, channel: &str, body: &Value) -> Answer {
        let (guild, mut stage) = self.stage(channel)?;

        if !self.moderates_stage(channel, &self.me) {
            return Err(missing_permissions());
        }

        crate::limits::at_most(body, "topic", TOPIC)?;

        if let Some(topic) = body["topic"].as_str() {
            stage["topic"] = json!(topic);
            self.keep_stage(&guild, channel, stage.clone(), "STAGE_INSTANCE_UPDATE");
            self.stage_notice(channel, STAGE_TOPIC, topic);
        }

        Ok(stage)
    }

    fn close_stage(&mut self, channel: &str) -> Answer {
        let (guild, stage) = self.stage(channel)?;

        if !self.moderates_stage(channel, &self.me) {
            return Err(missing_permissions());
        }

        if let Some(found) = self.guilds.get_mut(&guild) {
            found.stages.remove(channel);
        }

        let topic = text(&stage, "topic").to_owned();
        self.emit("STAGE_INSTANCE_DELETE", stage);
        self.stage_notice(channel, STAGE_ENDED, &topic);

        Ok(Value::Null)
    }

    /// Raises a hand, comes on stage or goes back to listening.
    pub(crate) fn edit_voice_state(&mut self, user: &str, body: &Value) -> Answer {
        let user = if user == "@me" {
            self.me.clone()
        } else {
            user.to_owned()
        };
        let Some(mut state) = self.voices.get(&user).cloned() else {
            return Err(unknown(10065, "Voice State"));
        };
        let channel = text(&state, "channel_id").to_owned();
        let moderates = self.moderates_stage(&channel, &self.me);
        let speaks = body["suppress"] == false;

        if (user != self.me || speaks)
            && !moderates
            && state["request_to_speak_timestamp"].is_null()
        {
            return Err(missing_permissions());
        }

        if body["request_to_speak_timestamp"].is_string()
            && self.permissions(&user, &channel) & REQUEST_TO_SPEAK == 0
        {
            return Err(missing_permissions());
        }

        for field in ["suppress", "request_to_speak_timestamp"] {
            if let Some(value) = body.get(field) {
                state[field] = value.clone();
            }
        }

        if speaks {
            state["request_to_speak_timestamp"] = Value::Null;
        }

        self.voices.insert(user, state.clone());
        self.emit("VOICE_STATE_UPDATE", state);

        Ok(Value::Null)
    }

    /// Plays a soundboard sound for everyone in the voice channel.
    pub(crate) fn play_sound(&mut self, channel: &str, user: &str, body: &Value) -> Answer {
        if self.voice_of(user) != Some(channel) {
            return Err(refuse(
                400,
                50167,
                "You must be in the voice channel to play a sound",
            ));
        }

        if self.permissions(user, channel) & USE_SOUNDBOARD == 0 {
            return Err(missing_permissions());
        }

        let wanted = &body["sound_id"];
        let sound = standard_sounds()
            .as_array()
            .into_iter()
            .flatten()
            .chain(self.guilds.values().flat_map(|guild| &guild.sounds))
            .find(|sound| &sound["sound_id"] == wanted)
            .cloned()
            .ok_or_else(|| unknown(10097, "Soundboard Sound"))?;
        let guild = self.guild_of(channel);
        self.emit(
            "VOICE_CHANNEL_EFFECT_SEND",
            json!({
                "channel_id": channel, "guild_id": guild, "user_id": user, "sound_id": sound["sound_id"],
                "sound_volume": sound["volume"], "animation_type": 1, "animation_id": 0,
                "emoji": { "id": sound["emoji_id"], "name": sound["emoji_name"], "animated": false },
            }),
        );

        Ok(Value::Null)
    }
}
