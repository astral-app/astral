use serde::Deserialize;
use serde_json::{Value, json};

use crate::ids;
use crate::shares::Part;
use crate::state::{BLOCKED, FRIEND, REQUESTED, World, text};

const MINUTE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Tie {
    None,
    Friend,
    Blocked,
    Requested,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct VoiceState {
    pub voice: String,
    pub stream: bool,
    pub muted: bool,
    pub deafened: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Act {
    Message {
        content: String,
        #[serde(default)]
        reply: String,
    },
    Share {
        part: Part,
        #[serde(default)]
        content: String,
        #[serde(default)]
        reply: String,
    },
    Typing,
    Direct,
    React {
        message: String,
        emoji: String,
    },
    Unreact {
        message: String,
        emoji: String,
    },
    Vote {
        message: String,
        answers: Vec<u64>,
    },
    Edit {
        message: String,
        content: String,
    },
    Delete {
        message: String,
    },
    Presence {
        status: String,
        #[serde(default)]
        activities: Vec<Value>,
    },
    Tie {
        tie: Tie,
    },
    Nickname {
        name: String,
    },
    Timeout {
        minutes: i64,
    },
    Join {
        #[serde(default)]
        name: String,
    },
    Leave,
    Ban,
    Voice(VoiceState),
    Ring,
    /// Shows interest in a server event, or no longer.
    Attend {
        event: String,
        #[serde(default)]
        leaves: bool,
    },
    /// Plays a soundboard sound in the voice channel they are in.
    Sound {
        sound: String,
    },
    /// Asks to speak on a stage.
    RaiseHand,
    Speak {
        #[serde(default)]
        speaking: bool,
    },
}

impl World {
    pub fn act(
        &mut self,
        user: &str,
        guild: &str,
        channel: &str,
        act: Act,
    ) -> Result<Value, String> {
        if let Act::Join { name } = &act {
            return self.arrive(guild, user, name);
        }

        if !self.users.contains_key(user) {
            return Err(format!("{user} is not on the simulated Discord"));
        }

        Ok(match act {
            Act::Message { content, reply } => self.write_as(user, channel, &content, &reply),
            Act::Share {
                part,
                content,
                reply,
            } => self.share(user, channel, part, &content, &reply)?,
            Act::Typing => {
                self.start_typing(channel, user);
                Value::Null
            }
            Act::Direct => self.private_channel(&[user.to_owned()])["id"].clone(),
            Act::React { message, emoji } => {
                json!(self.react(channel, &message, &emoji_named(&emoji), user, true))
            }
            Act::Unreact { message, emoji } => {
                json!(self.react(channel, &message, &emoji_named(&emoji), user, false))
            }
            Act::Vote { message, answers } => json!(self.vote(channel, &message, user, &answers)),
            Act::Edit { message, content } => self
                .edit_message(channel, &message, &json!({ "content": content }))
                .unwrap_or_default(),
            Act::Delete { message } => json!(self.remove_message(channel, &message)),
            Act::Presence { status, activities } => {
                self.set_presence(user, &status, &Value::Array(activities));
                Value::Null
            }
            Act::Tie { tie } => {
                self.set_relationship(
                    user,
                    match tie {
                        Tie::None => None,
                        Tie::Friend => Some(FRIEND),
                        Tie::Blocked => Some(BLOCKED),
                        Tie::Requested => Some(REQUESTED),
                    },
                );
                Value::Null
            }
            Act::Nickname { name } => {
                let nick = (!name.trim().is_empty()).then_some(name);
                self.change_member(guild, user, "nick", &json!(nick))?
            }
            Act::Timeout { minutes } => {
                let until =
                    (minutes > 0).then(|| ids::timestamp(self.now_ms + minutes * MINUTE_MS));
                self.change_member(guild, user, "communication_disabled_until", &json!(until))?
            }
            Act::Leave => json!(self.part(guild, user)),
            Act::Ban => {
                let person = self.users[user].clone();
                self.bans
                    .entry(guild.to_owned())
                    .or_default()
                    .insert(user.to_owned());
                self.emit(
                    "GUILD_BAN_ADD",
                    json!({ "guild_id": guild, "user": person }),
                );
                json!(self.part(guild, user))
            }
            Act::Attend { event, leaves } => self
                .attend(guild, &event, user, !leaves)
                .map_err(|refusal| text(&refusal.body, "message").to_owned())?,
            Act::Sound { sound } => {
                let place = self.voice_of(user).unwrap_or_default().to_owned();
                self.play_sound(&place, user, &json!({ "sound_id": sound }))
                    .map_err(|refusal| text(&refusal.body, "message").to_owned())?
            }
            Act::RaiseHand => {
                let asked = ids::timestamp(self.now_ms);
                self.edit_voice_state(user, &json!({ "request_to_speak_timestamp": asked }))
                    .map_err(|refusal| text(&refusal.body, "message").to_owned())?
            }
            Act::Join { .. } | Act::Speak { .. } => Value::Null,
            Act::Voice(state) => self.voice_state(guild, user, &state),
            Act::Ring => {
                let direct = text(&self.private_channel(&[user.to_owned()]), "id").to_owned();
                self.ring(&direct, user);
                self.pick_up(&direct, user);

                json!(direct)
            }
        })
    }

    pub(crate) fn voice_state(&mut self, guild: &str, user: &str, state: &VoiceState) -> Value {
        let channel = (!state.voice.is_empty()).then_some(state.voice.as_str());
        let before = self.voice_of(user).map(str::to_owned);
        let guild = channel
            .or(before.as_deref())
            .map_or(Some(guild.to_owned()), |place| {
                self.guild_of(place)
                    .or_else(|| (!self.is_direct_place(place)).then(|| guild.to_owned()))
            });
        let suppressed = channel.is_some_and(|channel| {
            if before.as_deref() == Some(channel) {
                self.voices[user]["suppress"] == true
            } else {
                self.listens_at(channel, user)
            }
        });
        let state = json!({
            "guild_id": guild,
            "channel_id": channel,
            "user_id": user,
            "session_id": format!("simulated-{user}"),
            "self_mute": state.muted,
            "self_deaf": state.deafened,
            "self_video": false,
            "self_stream": state.stream && channel.is_some(),
            "mute": false,
            "deaf": false,
            "suppress": suppressed,
            "request_to_speak_timestamp": null,
            "member": { "user": self.users[user].clone(), "roles": [] },
        });

        if channel.is_some() {
            self.voices.insert(user.to_owned(), state.clone());
        } else {
            self.voices.remove(user);
        }

        self.emit("VOICE_STATE_UPDATE", state.clone());

        if let Some(channel) = channel {
            self.picked_up(channel, user);
        }

        if let Some(before) = before.filter(|before| Some(before.as_str()) != channel) {
            self.hung_up(&before);
        }

        state
    }

    pub(crate) fn pick_up(&mut self, channel: &str, user: &str) {
        let state = VoiceState {
            voice: channel.to_owned(),
            ..VoiceState::default()
        };

        self.voice_state("", user, &state);
    }

    pub(crate) fn hang_up(&mut self, user: &str) {
        self.voice_state("", user, &VoiceState::default());
    }

    fn write_as(&mut self, user: &str, channel: &str, content: &str, reply: &str) -> Value {
        let message = self.compose_as(user, channel, content, reply);

        self.post(message)
    }

    pub(crate) fn compose_as(
        &mut self,
        user: &str,
        channel: &str,
        content: &str,
        reply: &str,
    ) -> Value {
        let mut message = self.compose(channel, user, content);

        if let Some(answered) = self.message(channel, reply).cloned() {
            let author = answered["author"].clone();
            message["type"] = json!(19);
            message["message_reference"] =
                json!({ "type": 0, "channel_id": channel, "message_id": answered["id"] });
            message["referenced_message"] = answered;

            if let Some(mentions) = message["mentions"].as_array_mut()
                && !mentions.contains(&author)
            {
                mentions.push(author);
            }
        }

        message
    }

    pub(crate) fn arrive(&mut self, guild: &str, user: &str, name: &str) -> Result<Value, String> {
        if !self.guilds.contains_key(guild) {
            return Err("There is no server to join".into());
        }

        let id = if self.users.contains_key(user) {
            user.to_owned()
        } else {
            let id = self.fresh_id();
            let name = Some(name.trim())
                .filter(|name| !name.is_empty())
                .unwrap_or("Newcomer");
            self.users.insert(id.clone(), World::user(&id, name));

            id
        };

        let joined = ids::timestamp(self.now_ms);

        if let Some(bans) = self.bans.get_mut(guild) {
            bans.remove(&id);
        }

        if let Some(found) = self.guilds.get_mut(guild)
            && !found.members.contains_key(&id)
        {
            found.members.insert(
                id.clone(),
                json!({ "user_id": id, "roles": [], "nick": null, "joined_at": joined, "flags": 0 }),
            );
            found.member_count += 1;
            let mut event = self.member(guild, &id);
            event["guild_id"] = json!(guild);
            self.emit("GUILD_MEMBER_ADD", event);
        }

        Ok(json!(id))
    }

    pub(crate) fn part(&mut self, guild: &str, user: &str) -> bool {
        if user == self.me {
            return self.forget_guild(guild);
        }

        let person = self.users.get(user).cloned().unwrap_or(Value::Null);

        let Some(found) = self.guilds.get_mut(guild) else {
            return false;
        };

        if found.members.remove(user).is_none() {
            return false;
        }

        found.member_count = found.member_count.saturating_sub(1);

        if self.voices.contains_key(user) {
            self.voice_state(guild, user, &VoiceState::default());
        }

        self.emit(
            "GUILD_MEMBER_REMOVE",
            json!({ "guild_id": guild, "user": person }),
        );

        true
    }

    fn change_member(
        &mut self,
        guild: &str,
        user: &str,
        field: &str,
        value: &Value,
    ) -> Result<Value, String> {
        let name = text(&self.users[user], "username").to_owned();
        let member = self
            .guilds
            .get_mut(guild)
            .and_then(|guild| guild.members.get_mut(user))
            .ok_or_else(|| format!("{name} is not in this server"))?;
        member[field] = value.clone();

        Ok(self.member_changed(guild, user))
    }
}

fn emoji_named(emoji: &str) -> Value {
    json!({ "id": null, "name": emoji })
}
