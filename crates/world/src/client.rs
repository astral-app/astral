use serde_json::{Value, json};

use crate::calls::Call;
use crate::ids;
use crate::state::{World, is_thread, same_emoji, text};
use crate::visibility::is_hidden;

const KEY_WIDTH: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub table: &'static str,
    pub key: String,
    pub value: Option<String>,
}

fn padded(id: &str) -> String {
    format!("{id:0>KEY_WIDTH$}")
}

fn row(table: &'static str, parts: &[&str], value: &Value) -> Row {
    let key: Vec<String> = parts.iter().map(|part| padded(part)).collect();

    Row {
        table,
        key: key.join(":"),
        value: (!value.is_null()).then(|| value.to_string()),
    }
}

impl World {
    fn channel_rows(&self, id: &str) -> Vec<Row> {
        let Some(channel) = self.channels.get(id) else {
            return Vec::new();
        };

        let guild = text(channel, "guild_id");

        vec![
            row("channels", &[guild, id], channel),
            row(
                "channel_overwrites",
                &[guild, id],
                &channel["permission_overwrites"],
            ),
        ]
    }

    fn guild_row(&self, id: &str) -> Row {
        let stored = self.guilds.get(id).map_or(Value::Null, |guild| {
            json!({
                "id": id,
                "properties": guild.properties,
                "roles": guild.roles.values().collect::<Vec<_>>(),
                "emojis": guild.emojis,
                "stickers": guild.stickers,
                "member_count": guild.member_count,
            })
        });

        row("guilds", &[id], &stored)
    }

    pub(crate) fn message_row(&self, channel: &str, id: &str) -> Row {
        let stored = self
            .message(channel, id)
            .map_or(Value::Null, crate::rest::public);

        row("messages", &[channel, id], &stored)
    }

    fn member_row(&self, guild: &str, user: &str) -> Row {
        let stored = self
            .guilds
            .get(guild)
            .and_then(|found| found.members.get(user))
            .unwrap_or(&Value::Null);

        row("members", &[guild, user], stored)
    }

    fn relationship_row(&self, user: &str) -> Row {
        row(
            "relationships",
            &[user],
            self.relationships.get(user).unwrap_or(&Value::Null),
        )
    }

    fn read_row(&self, channel: &str) -> Row {
        let stored = self.read_states.get(channel).map_or(Value::Null, |state| {
            json!({
                "id": channel,
                "ack_message_id": state["last_message_id"],
                "mention_count": state["mention_count"],
                "badge_count": 0,
            })
        });

        row("read_states", &[channel], &stored)
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .users
            .iter()
            .map(|(id, user)| row("users", &[id], user))
            .collect();

        for (id, guild) in &self.guilds {
            rows.push(self.guild_row(id));
            rows.extend(guild.members.keys().map(|user| self.member_row(id, user)));
        }

        for id in self.channels.keys() {
            rows.extend(self.channel_rows(id));
        }

        for (channel, messages) in &self.messages {
            rows.extend(
                messages
                    .values()
                    .map(|message| self.message_row(channel, text(message, "id"))),
            );
        }

        rows.extend(
            self.relationships
                .keys()
                .map(|user| self.relationship_row(user)),
        );
        rows.extend(
            self.read_states
                .keys()
                .map(|channel| self.read_row(channel)),
        );
        rows.extend(
            self.guild_settings
                .iter()
                .map(|(guild, settings)| row("user_guild_settings", &[own_guild(guild)], settings)),
        );

        rows
    }

    fn receive_event(&mut self, event: &Value) {
        let id = text(event, "id").to_owned();
        let is_over = event["status"].as_u64().is_none_or(|status| status > 2);

        if let Some(found) = self.guilds.get_mut(text(event, "guild_id")) {
            if is_over {
                found.events.remove(&id);
                found.goers.remove(&id);
            } else {
                found.events.insert(id, event.clone());
            }
        }
    }

    pub fn receive(&mut self, event: &Value) -> Vec<Row> {
        let data = &event["d"];
        let channel = text(data, "channel_id").to_owned();
        let before = self.revision();
        self.touch();

        match text(event, "t") {
            "MESSAGE_CREATE" => self.receive_message(data, &channel),
            "MESSAGE_UPDATE" => self.receive_edit(data, &channel),
            "MESSAGE_DELETE" => self.receive_deletes(&channel, &[text(data, "id").to_owned()]),
            "MESSAGE_DELETE_BULK" => {
                let gone: Vec<String> = data["ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str().map(str::to_owned))
                    .collect();

                self.receive_deletes(&channel, &gone)
            }
            "MESSAGE_REACTION_ADD" => self.receive_reaction(data, &channel, true),
            "MESSAGE_REACTION_REMOVE" => self.receive_reaction(data, &channel, false),
            "MESSAGE_POLL_VOTE_ADD" | "MESSAGE_POLL_VOTE_REMOVE" => {
                self.receive_vote(data, event["t"] == "MESSAGE_POLL_VOTE_ADD");

                vec![self.message_row(&channel, text(data, "message_id"))]
            }
            "MESSAGE_REACTION_REMOVE_ALL" => {
                let id = text(data, "message_id");

                if let Some(message) = self.message_mut(&channel, id) {
                    message["reactions"] = json!([]);
                }

                vec![self.message_row(&channel, id)]
            }
            "TYPING_START" => {
                self.note_typing(&channel, text(data, "user_id"));

                Vec::new()
            }
            "MESSAGE_ACK" => {
                let message = data["message_id"].clone();
                let state = self.read_state(&channel);
                state["last_message_id"] = message;
                state["mention_count"] = json!(0);

                vec![self.read_row(&channel)]
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" | "THREAD_CREATE" | "THREAD_UPDATE" => {
                if event["t"] == "CHANNEL_CREATE" && data["last_message_id"].is_null() {
                    self.complete.insert(text(data, "id").to_owned());
                }

                self.receive_channel(data)
            }
            "CHANNEL_DELETE" | "THREAD_DELETE" => {
                let id = text(data, "id").to_owned();
                let guild = text(data, "guild_id").to_owned();
                self.channels.remove(&id);
                self.order.retain(|known| *known != id);

                vec![row("channels", &[&guild, &id], &Value::Null)]
            }
            "GUILD_MEMBER_UPDATE" | "GUILD_MEMBER_ADD" => self.receive_member(data),
            "GUILD_MEMBER_REMOVE" => {
                let guild = text(data, "guild_id");
                let user = text(&data["user"], "id");

                if let Some(found) = self.guilds.get_mut(guild) {
                    found.members.remove(user);
                }

                vec![self.member_row(guild, user)]
            }
            "GUILD_UPDATE" => {
                let id = text(data, "id").to_owned();

                if let Some(found) = self.guilds.get_mut(&id) {
                    found.properties = data.clone();
                }

                vec![self.guild_row(&id)]
            }
            "GUILD_ROLE_CREATE" | "GUILD_ROLE_UPDATE" => {
                let guild = text(data, "guild_id").to_owned();
                let role = &data["role"];

                if let Some(found) = self.guilds.get_mut(&guild) {
                    found
                        .roles
                        .insert(text(role, "id").to_owned(), role.clone());
                }

                vec![self.guild_row(&guild)]
            }
            "GUILD_ROLE_DELETE" => {
                let guild = text(data, "guild_id").to_owned();

                if let Some(found) = self.guilds.get_mut(&guild) {
                    found.roles.remove(text(data, "role_id"));
                }

                vec![self.guild_row(&guild)]
            }
            "GUILD_DELETE" => {
                let id = text(data, "id").to_owned();
                self.guilds.remove(&id);
                self.channels
                    .retain(|_, channel| channel["guild_id"] != id.as_str());

                vec![self.guild_row(&id)]
            }
            "RELATIONSHIP_ADD" | "RELATIONSHIP_UPDATE" => {
                let user = text(data, "id").to_owned();
                self.relationships.insert(user.clone(), data.clone());

                vec![self.relationship_row(&user)]
            }
            "RELATIONSHIP_REMOVE" => {
                let user = text(data, "id").to_owned();
                self.relationships.remove(&user);

                vec![self.relationship_row(&user)]
            }
            "USER_UPDATE" => {
                let id = text(data, "id").to_owned();
                self.users.insert(id.clone(), data.clone());

                vec![row("users", &[&id], data)]
            }
            "USER_GUILD_SETTINGS_UPDATE" => {
                let guild = data["guild_id"].as_str().unwrap_or("@me").to_owned();
                self.guild_settings.insert(guild.clone(), data.clone());

                vec![row("user_guild_settings", &[own_guild(&guild)], data)]
            }
            "CALL_CREATE" | "CALL_UPDATE" => {
                let now_ms = self.now_ms;
                let call = self.calls.entry(channel).or_insert_with(|| Call {
                    since_ms: now_ms,
                    ..Call::default()
                });
                text(data, "message_id").clone_into(&mut call.message);
                call.ringing = data["ringing"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|person| person.as_str().map(str::to_owned))
                    .collect();

                Vec::new()
            }
            "CALL_DELETE" => {
                self.calls.remove(&channel);

                Vec::new()
            }
            "VOICE_STATE_UPDATE" => {
                self.receive_voice(data);

                Vec::new()
            }
            "READY_SUPPLEMENTAL" => {
                self.voices.clear();
                let guilds = data["guilds"].as_array().into_iter().flatten();

                for state in
                    guilds.flat_map(|guild| guild["voice_states"].as_array().into_iter().flatten())
                {
                    self.receive_voice(state);
                }

                Vec::new()
            }
            "GUILD_SCHEDULED_EVENT_CREATE"
            | "GUILD_SCHEDULED_EVENT_UPDATE"
            | "GUILD_SCHEDULED_EVENT_DELETE" => {
                self.receive_event(data);

                Vec::new()
            }
            "GUILD_SCHEDULED_EVENT_USER_ADD" | "GUILD_SCHEDULED_EVENT_USER_REMOVE" => {
                if let Some(found) = self.guilds.get_mut(text(data, "guild_id")) {
                    let goers = found
                        .goers
                        .entry(text(data, "guild_scheduled_event_id").to_owned())
                        .or_default();
                    let user = text(data, "user_id");

                    if event["t"] == "GUILD_SCHEDULED_EVENT_USER_ADD" {
                        goers.insert(user.to_owned());
                    } else {
                        goers.remove(user);
                    }
                }

                Vec::new()
            }
            "GUILD_EMOJIS_UPDATE" | "GUILD_STICKERS_UPDATE" => {
                if let Some(found) = self.guilds.get_mut(text(data, "guild_id")) {
                    if event["t"] == "GUILD_EMOJIS_UPDATE" {
                        found.emojis = data["emojis"].as_array().cloned().unwrap_or_default();
                    } else {
                        found.stickers = data["stickers"].as_array().cloned().unwrap_or_default();
                    }
                }

                Vec::new()
            }
            "GUILD_SOUNDBOARD_SOUND_CREATE"
            | "GUILD_SOUNDBOARD_SOUND_UPDATE"
            | "GUILD_SOUNDBOARD_SOUND_DELETE" => {
                if let Some(found) = self.guilds.get_mut(text(data, "guild_id")) {
                    found
                        .sounds
                        .retain(|sound| sound["sound_id"] != data["sound_id"]);

                    if event["t"] != "GUILD_SOUNDBOARD_SOUND_DELETE" {
                        found.sounds.push(data.clone());
                    }
                }

                Vec::new()
            }
            "STAGE_INSTANCE_CREATE" | "STAGE_INSTANCE_UPDATE" | "STAGE_INSTANCE_DELETE" => {
                if let Some(found) = self.guilds.get_mut(text(data, "guild_id")) {
                    if event["t"] == "STAGE_INSTANCE_DELETE" {
                        found.stages.remove(&channel);
                    } else {
                        found.stages.insert(channel, data.clone());
                    }
                }

                Vec::new()
            }
            "PRESENCE_UPDATE" => {
                let id = text(&data["user"], "id").to_owned();
                let mut presence = data.clone();
                presence["user"] = json!({ "id": id });
                self.presences.insert(id, presence);

                self.receive_user(&data["user"]).into_iter().collect()
            }
            _ => {
                self.untouch(before);

                Vec::new()
            }
        }
    }

    fn receive_voice(&mut self, state: &Value) {
        let user = text(state, "user_id").to_owned();

        if text(state, "channel_id").is_empty() {
            self.voices.remove(&user);
        } else {
            self.voices.insert(user, state.clone());
        }
    }

    fn receive_message(&mut self, data: &Value, channel: &str) -> Vec<Row> {
        let author = &data["author"];
        let author_id = text(author, "id").to_owned();
        let id = text(data, "id").to_owned();
        let mut rows = Vec::new();

        if !author_id.is_empty() && !self.users.contains_key(&author_id) {
            self.users.insert(author_id.clone(), author.clone());
            rows.push(row("users", &[&author_id], author));
        }

        let mut message = data.clone();

        if let Some(fields) = message.as_object_mut() {
            for transient in ["member", "guild_id", "nonce", "channel_type"] {
                fields.remove(transient);
            }
        }

        let is_first = self.remember_read(channel);
        self.insert(message.clone());
        self.stop_typing(channel, &author_id);

        if self.count_ping(&message) || is_first {
            rows.push(self.read_row(channel));
        }

        rows.push(self.message_row(channel, &id));
        rows.extend(self.channel_rows(channel).into_iter().take(1));

        rows
    }

    fn receive_edit(&mut self, data: &Value, channel: &str) -> Vec<Row> {
        let id = text(data, "id").to_owned();

        if let Some(message) = self.message_mut(channel, &id) {
            for (name, value) in data.as_object().into_iter().flatten() {
                if !["member", "guild_id", "reactions", "channel_type"].contains(&name.as_str()) {
                    message[name] = value.clone();
                }
            }
        }

        vec![self.message_row(channel, &id)]
    }

    pub(crate) fn receive_deletes(&mut self, channel: &str, gone: &[String]) -> Vec<Row> {
        if let Some(messages) = self.messages.get_mut(channel) {
            for id in gone {
                messages.remove(&ids::number(id));
            }
        }

        gone.iter()
            .map(|id| self.message_row(channel, id))
            .collect()
    }

    fn receive_reaction(&mut self, data: &Value, channel: &str, on: bool) -> Vec<Row> {
        let id = text(data, "message_id").to_owned();
        let user = text(data, "user_id").to_owned();
        let mut quiet = self.clone_for_reaction(channel, &id);
        quiet.react(channel, &id, &data["emoji"], &user, on);

        if let Some(reactions) = quiet
            .message(channel, &id)
            .map(|message| message["reactions"].clone())
            && let Some(message) = self.message_mut(channel, &id)
        {
            message["reactions"] = reactions;
        }

        vec![self.message_row(channel, &id)]
    }

    fn clone_for_reaction(&self, channel: &str, id: &str) -> World {
        let mut quiet = World::default();
        quiet.me.clone_from(&self.me);

        if let Some(message) = self.message(channel, id) {
            quiet.insert(message.clone());
        }

        quiet
    }

    fn receive_channel(&mut self, data: &Value) -> Vec<Row> {
        let id = text(data, "id").to_owned();
        let mut channel = data.clone();

        if let Some(fields) = channel.as_object_mut() {
            fields.remove("newly_created");
        }

        if self.channels.get(&id).is_some_and(is_hidden) && !is_hidden(&channel) {
            self.complete.remove(&id);

            if let Some(loaded) = &mut self.loaded {
                loaded.remove(&id);
            }
        }

        if !self.channels.contains_key(&id) && !is_thread(&channel) {
            self.order.push(id.clone());
        }

        self.channels.insert(id.clone(), channel);

        self.channel_rows(&id)
    }

    fn receive_member(&mut self, data: &Value) -> Vec<Row> {
        let guild = text(data, "guild_id").to_owned();
        let user = text(&data["user"], "id").to_owned();
        let mut member = data.clone();

        if let Some(fields) = member.as_object_mut() {
            fields.remove("user");
            fields.remove("guild_id");
            fields.insert("user_id".into(), json!(user));
        }

        if let Some(found) = self.guilds.get_mut(&guild) {
            found.members.insert(user.clone(), member);
        }

        self.receive_user(&data["user"])
            .into_iter()
            .chain([self.member_row(&guild, &user)])
            .collect()
    }

    fn receive_user(&mut self, user: &Value) -> Option<Row> {
        user["username"].as_str()?;
        let id = text(user, "id");
        self.users.insert(id.to_owned(), user.clone());

        Some(row("users", &[id], user))
    }
}

fn own_guild(guild: &str) -> &str {
    if guild == "@me" { "" } else { guild }
}

pub fn reacted(message: &Value, emoji: &Value) -> bool {
    message["reactions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|reaction| same_emoji(&reaction["emoji"], emoji) && reaction["me"] == true)
}
