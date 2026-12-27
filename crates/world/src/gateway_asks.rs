use serde_json::{Value, json};

use crate::people::VoiceState;
use crate::permissions::{
    BAN_MEMBERS, CONNECT, KICK_MEMBERS, MANAGE_ROLES, MOVE_MEMBERS, VIEW_CHANNEL,
};
use crate::state::{World, text};

const CHUNK_SIZE: usize = 1000;
const MOST_NAMED: usize = 100;
const LONGEST_NONCE: usize = 32;
const LISTS_EVERYONE: u64 = MANAGE_ROLES | KICK_MEMBERS | BAN_MEMBERS;

fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::Array(values) => values
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Value::String(one) => vec![one.clone()],
        _ => Vec::new(),
    }
}

/// What Discord's gateway does with a frame from my own connection. Like Discord, it says nothing when it refuses.
impl World {
    /// Joins, moves between and leaves voice channels, and changes how I sit there. Tells whether Discord obeys.
    pub fn ask_voice(&mut self, asked: &Value) -> bool {
        let me = self.me.clone();
        let channel = text(asked, "channel_id").to_owned();
        let guild = text(asked, "guild_id").to_owned();

        if channel.is_empty() && self.voice_of(&me).is_none() {
            return false;
        }

        if !channel.is_empty()
            && self.voice_of(&me) != Some(&channel)
            && !self.may_sit(&me, &guild, &channel)
        {
            return false;
        }

        self.voice_state(
            &guild,
            &me,
            &VoiceState {
                voice: channel,
                muted: asked["self_mute"] == true,
                deafened: asked["self_deaf"] == true,
                ..VoiceState::default()
            },
        );

        true
    }

    fn may_sit(&self, user: &str, guild: &str, channel: &str) -> bool {
        let Some(found) = self.channels.get(channel) else {
            return false;
        };

        if text(found, "guild_id") != guild {
            return false;
        }

        let granted = self.permissions(user, channel);
        let places = found["user_limit"].as_u64().unwrap_or_default();
        let is_full = places > 0 && self.callers_in(channel).len() as u64 >= places;

        granted & VIEW_CHANNEL != 0
            && granted & CONNECT != 0
            && (!is_full || granted & MOVE_MEMBERS != 0)
    }

    /// Answers a request for members with chunks that carry its nonce.
    pub fn ask_members(&mut self, asked: &Value) {
        for guild in texts(&asked["guild_id"]) {
            if self
                .guilds
                .get(&guild)
                .is_some_and(|found| found.members.contains_key(&self.me))
            {
                self.send_members(&guild, asked);
            }
        }
    }

    fn send_members(&mut self, guild: &str, asked: &Value) {
        let known: Vec<String> = self.guilds[guild].members.keys().cloned().collect();
        let wanted = texts(&asked["user_ids"]);
        let (people, missing) = if wanted.is_empty() {
            let typed = text(asked, "query").to_lowercase();
            let limit =
                usize::try_from(asked["limit"].as_u64().unwrap_or_default()).unwrap_or(MOST_NAMED);

            if typed.is_empty()
                && limit == 0
                && self.guild_permissions(&self.me, guild) & LISTS_EVERYONE == 0
            {
                return;
            }

            let limit = if typed.is_empty() && limit == 0 {
                known.len()
            } else {
                limit.clamp(1, MOST_NAMED)
            };
            let people = known
                .into_iter()
                .filter(|person| typed.is_empty() || self.is_called(guild, person, &typed))
                .take(limit)
                .collect();

            (people, Vec::new())
        } else {
            wanted
                .into_iter()
                .take(MOST_NAMED)
                .partition::<Vec<_>, _>(|person| known.contains(person))
        };
        let count = people.len().div_ceil(CHUNK_SIZE).max(1);

        for index in 0..count {
            let shown = people.iter().skip(index * CHUNK_SIZE).take(CHUNK_SIZE);
            let mut chunk = json!({
                "guild_id": guild,
                "members": shown.clone().map(|person| self.member(guild, person)).collect::<Vec<_>>(),
                "chunk_index": index,
                "chunk_count": count,
            });

            if !missing.is_empty() {
                chunk["not_found"] = json!(missing);
            }

            if asked["presences"] == true {
                chunk["presences"] = shown
                    .filter_map(|person| self.presences.get(person).cloned())
                    .collect();
            }

            if let Some(nonce) = asked["nonce"].as_str()
                && nonce.len() <= LONGEST_NONCE
            {
                chunk["nonce"] = json!(nonce);
            }

            self.emit("GUILD_MEMBERS_CHUNK", chunk);
        }
    }

    fn is_called(&self, guild: &str, person: &str, start: &str) -> bool {
        let member = self.member(guild, person);

        [
            &member["nick"],
            &member["user"]["global_name"],
            &member["user"]["username"],
        ]
        .iter()
        .filter_map(|name| name.as_str())
        .any(|name| name.to_lowercase().starts_with(start))
    }
}
