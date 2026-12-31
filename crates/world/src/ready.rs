use serde_json::{Value, json};

use crate::state::{World, is_private, is_thread, text};

const SESSION: &str = "astralstudiosession00000000000000";
const RECONNECT: u8 = 7;
const INVALID_SESSION: u8 = 9;

impl World {
    pub fn guild_create(&self, id: &str) -> Option<Value> {
        let guild = self.guilds.get(id)?;
        let own = |channel: &&Value| channel["guild_id"] == id;
        let (threads, channels): (Vec<&Value>, Vec<&Value>) = self
            .channels
            .values()
            .filter(own)
            .partition(|channel| is_thread(channel));
        let threads: Vec<&Value> = threads
            .into_iter()
            .filter(|thread| self.sees(thread))
            .collect();
        let channels: Vec<Value> = channels
            .into_iter()
            .map(|channel| self.shown_channel_data(channel))
            .collect();
        let stages: Vec<&Value> = guild
            .stages
            .values()
            .filter(|stage| {
                self.channels
                    .get(text(stage, "channel_id"))
                    .is_none_or(|channel| self.sees(channel))
            })
            .collect();

        Some(json!({
            "id": id,
            "data_mode": "full",
            "properties": guild.properties,
            "roles": guild.roles.values().collect::<Vec<_>>(),
            "emojis": guild.emojis,
            "stickers": guild.stickers,
            "channels": channels,
            "threads": threads,
            "stage_instances": stages,
            "guild_scheduled_events": self.scheduled_events(id),
            "soundboard_sounds": guild.sounds,
            "member_count": guild.member_count,
            "premium_subscription_count": guild.properties["premium_subscription_count"],
            "large": guild.member_count > 250,
            "lazy": true,
            "joined_at": guild.members.get(&self.me).map(|member| member["joined_at"].clone()),
            "version": 1,
        }))
    }

    pub fn private_channels(&self) -> Vec<&Value> {
        self.channels
            .values()
            .filter(|channel| is_private(channel))
            .collect()
    }

    pub fn connect(&mut self) {
        self.note_hidden();
        let guilds: Vec<Value> = self
            .guilds
            .keys()
            .filter_map(|id| self.guild_create(id))
            .collect();
        let members: Vec<Value> = self
            .guilds
            .values()
            .map(|guild| {
                let mut own = guild.members.get(&self.me).cloned().unwrap_or_default();

                if own.is_object() {
                    own["user_id"] = json!(self.me);
                }

                json!([own])
            })
            .collect();
        let others: Vec<&Value> = self
            .users
            .iter()
            .filter(|(id, _)| **id != self.me)
            .map(|(_, user)| user)
            .collect();
        let ready = json!({
            "v": 9,
            "user": self.users[&self.me],
            "user_settings_proto": self.settings.get(&1),
            "guilds": guilds,
            "merged_members": members,
            "users": others,
            "relationships": self.relationships.values().collect::<Vec<_>>(),
            "read_state": { "entries": self.read_states.values().collect::<Vec<_>>(), "partial": false, "version": 1 },
            "user_guild_settings": { "entries": self.guild_settings.values().collect::<Vec<_>>(), "partial": false, "version": 1 },
            "private_channels": self.private_channels(),
            "notes": self.notes,
            "session_id": SESSION,
            "session_type": "normal",
            "sessions": [{ "session_id": SESSION, "status": "online", "active": true, "activities": [], "client_info": { "version": 0, "os": "ios", "client": "mobile" } }],
            "resume_gateway_url": "wss://gateway.discord.gg",
            "connected_accounts": [],
            "guild_join_requests": [],
            "experiments": [],
            "guild_experiments": [],
            "consents": { "personalization": { "consented": false } },
            "country_code": "US",
            "geo_ordered_rtc_regions": [],
            "friend_suggestion_count": 0,
            "analytics_token": "",
            "auth_session_id_hash": "",
            "static_client_session_id": "",
            "api_code_version": 1,
        });
        let friends: Vec<&Value> = self
            .relationships
            .keys()
            .filter_map(|user| self.presences.get(user))
            .collect();
        let supplemental = json!({
            "guilds": self.guilds.keys().map(|id| json!({ "id": id, "voice_states": self.voice_states(id), "embedded_activities": [] })).collect::<Vec<_>>(),
            "merged_members": self.guilds.keys().map(|_| json!([])).collect::<Vec<_>>(),
            "merged_presences": { "friends": friends, "guilds": self.guilds.keys().map(|_| json!([])).collect::<Vec<_>>() },
            "lazy_private_channels": [],
            "disclose": [],
        });
        self.emit("READY", ready);
        self.emit("READY_SUPPLEMENTAL", supplemental);
    }

    fn voice_states(&self, guild: &str) -> Vec<&Value> {
        self.voices
            .values()
            .filter(|state| state["guild_id"] == guild)
            .collect()
    }

    pub fn drop_session(&mut self, resumable: bool) {
        self.send_opcode(INVALID_SESSION, &json!(resumable));

        if resumable {
            self.resume();
        } else {
            self.restart();
        }
    }

    pub fn restart(&mut self) {
        self.restart_sequence();
        self.connect();
    }

    pub fn reconnect(&mut self) {
        self.send_opcode(RECONNECT, &Value::Null);
        self.resume();
    }

    pub fn resume(&mut self) {
        self.emit("RESUMED", json!({}));
    }
}
