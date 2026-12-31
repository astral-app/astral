use std::collections::{BTreeMap, BTreeSet};

use astral_mirror::{Person, Reply};
use serde_json::{Value, json};

use crate::bots::{Promise, THINKING};
use crate::buckets::Bucket;
use crate::calls::Call;
use crate::ids;
use crate::mirrored::has_flag;
use crate::permissions::{self, EVERYTHING, MEMBER};
use crate::previews::{Previews, drop_unlinked};

pub const TEXT: u64 = 0;
pub const DM: u64 = 1;
pub const VOICE: u64 = 2;
pub const GROUP_DM: u64 = 3;
pub const CATEGORY: u64 = 4;
pub const ANNOUNCEMENT: u64 = 5;
pub const PUBLIC_THREAD: u64 = 11;
pub const STAGE: u64 = 13;
pub const FORUM: u64 = 15;
pub const MEDIA: u64 = 16;

pub const FRIEND: i64 = 1;
pub const BLOCKED: i64 = 2;
pub const REQUESTED: i64 = 3;

#[derive(Clone, Debug, Default)]
pub struct Guild {
    pub properties: Value,
    pub roles: BTreeMap<String, Value>,
    pub members: BTreeMap<String, Value>,
    pub emojis: Vec<Value>,
    pub stickers: Vec<Value>,
    pub sounds: Vec<Value>,
    pub events: BTreeMap<String, Value>,
    pub goers: BTreeMap<String, BTreeSet<String>>,
    pub stages: BTreeMap<String, Value>,
    pub webhooks: BTreeMap<String, Value>,
    pub audit: Vec<Value>,
    pub member_count: u64,
    pub online: u64,
}

const MAXIMUM_MEMBERS: u64 = 250_000;
const TYPING_MS: i64 = 10_000;

impl Guild {
    pub(crate) fn described(&self) -> Value {
        let mut described = json!({
            "afk_channel_id": null,
            "afk_timeout": 300,
            "application_id": null,
            "discovery_splash": null,
            "home_header": null,
            "incidents_data": null,
            "max_members": MAXIMUM_MEMBERS,
            "max_presences": null,
            "max_video_channel_users": 25,
            "mfa_level": 0,
            "public_updates_channel_id": null,
            "region": "us-west",
            "safety_alerts_channel_id": null,
            "widget_channel_id": null,
            "widget_enabled": false,
            "roles": self.roles.values().collect::<Vec<_>>(),
            "emojis": self.emojis,
            "stickers": self.stickers,
        });

        for (name, value) in self.properties.as_object().into_iter().flatten() {
            described[name] = value.clone();
        }

        described
    }

    pub(crate) fn forget_role(&mut self, role: &str) -> Option<Vec<String>> {
        self.roles.remove(role)?;
        let mut holders = Vec::new();

        for (user, member) in &mut self.members {
            if let Some(roles) = member["roles"].as_array_mut()
                && roles.iter().any(|known| known == role)
            {
                roles.retain(|known| known != role);
                holders.push(user.clone());
            }
        }

        Some(holders)
    }
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub me: String,
    pub users: BTreeMap<String, Value>,
    pub faces: BTreeMap<String, Person>,
    pub guilds: BTreeMap<String, Guild>,
    pub standard_stickers: Vec<Value>,
    pub channels: BTreeMap<String, Value>,
    pub order: Vec<String>,
    pub messages: BTreeMap<String, BTreeMap<u64, Value>>,
    pub complete: BTreeSet<String>,
    /// The oldest message of each chat the app has loaded, or nothing for a world that holds them all.
    pub loaded: Option<BTreeMap<String, u64>>,
    pub quotes: BTreeMap<String, Reply>,
    pub relationships: BTreeMap<String, Value>,
    pub read_states: BTreeMap<String, Value>,
    pub guild_settings: BTreeMap<String, Value>,
    pub presences: BTreeMap<String, Value>,
    pub voices: BTreeMap<String, Value>,
    pub calls: BTreeMap<String, Call>,
    pub acquaintances: BTreeSet<String>,
    pub notes: BTreeMap<String, String>,
    pub bans: BTreeMap<String, BTreeSet<String>>,
    pub typing: BTreeMap<String, BTreeMap<String, i64>>,
    pub settings: BTreeMap<u64, String>,
    pub now_ms: i64,
    pub unsimulated: Vec<String>,
    pub(crate) sent_at: BTreeMap<String, i64>,
    pub(crate) asked_at: Vec<i64>,
    pub(crate) buckets: BTreeMap<String, Bucket>,
    pub invites: BTreeMap<String, Value>,
    /// The files of added emoji, stickers and sounds, by their id, as data addresses.
    pub uploads: BTreeMap<String, String>,
    /// Why the next request is made, for the audit log.
    pub reason: Option<String>,
    pub viewing_as: Option<Vec<String>>,
    pub(crate) hidden: BTreeSet<String>,
    pub(crate) rights_changed: bool,
    pub(crate) promises: Vec<Promise>,
    pub(crate) previews: Previews,
    pub unhurried: bool,
    events: Vec<Value>,
    sequence: u64,
    created: u64,
    revision: u64,
}

pub fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

pub fn is_thread(channel: &Value) -> bool {
    matches!(channel["type"].as_u64(), Some(10..=12))
}

pub fn is_private(channel: &Value) -> bool {
    matches!(channel["type"].as_u64(), Some(DM | GROUP_DM))
}

impl World {
    pub fn new(me: &str, name: &str, now_ms: i64) -> World {
        let mut world = World {
            me: me.to_owned(),
            now_ms,
            ..World::default()
        };

        let mut user = World::user(me, name);
        user["premium_type"] = json!(0);
        world.users.insert(me.to_owned(), user);
        world.settings.insert(1, String::new());
        world.settings.insert(2, String::new());

        world
    }

    pub fn user(id: &str, name: &str) -> Value {
        let username: String = name
            .to_lowercase()
            .chars()
            .filter(|character| character.is_ascii_alphanumeric() || "._".contains(*character))
            .collect();

        json!({
            "id": id,
            "username": if username.is_empty() { format!("user{}", &id[id.len().saturating_sub(4)..]) } else { username },
            "global_name": name,
            "discriminator": "0",
            "avatar": null,
            "avatar_decoration_data": null,
            "banner": null,
            "accent_color": null,
            "public_flags": 0,
            "flags": 0,
            "bot": false,
            "primary_guild": null,
            "collectibles": null,
        })
    }

    pub fn fresh_id(&mut self) -> String {
        self.created += 1;

        ids::snowflake(self.now_ms, self.created % 4096)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn touch(&mut self) {
        self.revision += 1;
    }

    pub(crate) fn untouch(&mut self, revision: u64) {
        self.revision = revision;
    }

    pub(crate) fn emit(&mut self, kind: &str, data: Value) {
        self.tell_visibility();
        self.revision += 1;

        if self.keeps_quiet(kind, &data) {
            return;
        }

        let data = self.told_of_channel(kind, data);
        self.note_rights(kind);
        self.sequence += 1;
        let mut event = serde_json::Map::new();
        event.insert("op".into(), json!(0));
        event.insert("s".into(), json!(self.sequence));
        event.insert("t".into(), json!(kind));
        event.insert("d".into(), data);
        self.events.push(Value::Object(event));
    }

    pub(crate) fn send_opcode(&mut self, op: u8, data: &Value) {
        self.events.push(json!({ "op": op, "d": data }));
    }

    pub(crate) fn restart_sequence(&mut self) {
        self.sequence = 0;
    }

    pub fn take_events(&mut self) -> Vec<Value> {
        self.tell_visibility();
        std::mem::take(&mut self.events)
    }

    pub fn guild_of(&self, channel: &str) -> Option<String> {
        self.channels
            .get(channel)
            .and_then(|channel| channel["guild_id"].as_str())
            .map(str::to_owned)
    }

    pub(crate) fn worn_roles(&self, guild: &str, user: &str) -> Vec<String> {
        if let Some(roles) = self.viewing_as.as_ref().filter(|_| user == self.me) {
            return roles.clone();
        }

        self.guilds
            .get(guild)
            .and_then(|found| found.members.get(user))
            .and_then(|member| member["roles"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|role| role.as_str().map(str::to_owned))
            .collect()
    }

    fn base_permissions(&self, guild: &str, user: &str) -> (u64, Vec<String>) {
        let Some(found) = self.guilds.get(guild) else {
            return (0, Vec::new());
        };

        let roles = self.worn_roles(guild, user);

        if self.owns(guild, user) {
            return (EVERYTHING, roles);
        }

        let granted = roles
            .iter()
            .chain([&guild.to_owned()])
            .filter_map(|role| found.roles.get(role))
            .fold(0, |granted, role| {
                granted | permissions::bits(&role["permissions"])
            });

        (granted, roles)
    }

    pub fn permissions(&self, user: &str, channel: &str) -> u64 {
        self.channels
            .get(channel)
            .map_or(0, |found| self.granted_in(user, found))
    }

    pub(crate) fn granted_in(&self, user: &str, found: &Value) -> u64 {
        let Some(guild) = found["guild_id"].as_str() else {
            let takes_part = found["recipient_ids"]
                .as_array()
                .is_some_and(|people| people.iter().any(|person| person == user))
                || user == self.me;

            return if takes_part { MEMBER } else { 0 };
        };

        let ruling = if is_thread(found) {
            self.channels.get(text(found, "parent_id")).unwrap_or(found)
        } else {
            found
        };

        let (base, roles) = self.base_permissions(guild, user);

        let granted =
            permissions::in_channel(base, guild, user, &roles, &ruling["permission_overwrites"]);

        self.within_timeout(guild, user, base, granted)
    }

    pub fn guild_permissions(&self, user: &str, guild: &str) -> u64 {
        let (base, _) = self.base_permissions(guild, user);

        if base & permissions::ADMINISTRATOR != 0 {
            EVERYTHING
        } else {
            self.within_timeout(guild, user, base, base)
        }
    }

    pub fn relationship(&self, user: &str) -> i64 {
        self.relationships
            .get(user)
            .and_then(|relationship| relationship["type"].as_i64())
            .unwrap_or_default()
    }

    pub fn member(&self, guild: &str, user: &str) -> Value {
        let mut member = self
            .guilds
            .get(guild)
            .and_then(|guild| guild.members.get(user))
            .cloned()
            .unwrap_or(Value::Null);

        if member.is_object() {
            let banner = member["banner"].take();
            member["banner"] = banner;
            member["user"] = self.users.get(user).cloned().unwrap_or(Value::Null);
        }

        member
    }

    pub fn message(&self, channel: &str, id: &str) -> Option<&Value> {
        self.messages.get(channel)?.get(&ids::number(id))
    }

    pub(crate) fn message_mut(&mut self, channel: &str, id: &str) -> Option<&mut Value> {
        self.messages.get_mut(channel)?.get_mut(&ids::number(id))
    }

    pub fn compose(&mut self, channel: &str, author: &str, content: &str) -> Value {
        let id = self.fresh_id();
        let mut message = json!({
            "id": id,
            "channel_id": channel,
            "author": self.users.get(author).cloned().unwrap_or_else(|| World::user(author, "Unknown User")),
            "content": content,
            "timestamp": ids::timestamp(self.now_ms),
            "edited_timestamp": null,
            "tts": false,
            "mention_everyone": false,
            "mentions": [],
            "mention_roles": [],
            "attachments": [],
            "embeds": [],
            "pinned": false,
            "type": 0,
            "flags": 0,
            "components": [],
        });
        self.address(&mut message, &Value::Null);

        message
    }

    pub fn insert(&mut self, message: Value) {
        let channel = text(&message, "channel_id").to_owned();
        let id = text(&message, "id").to_owned();

        if let Some(found) = self.channels.get_mut(&channel)
            && ids::number(&id) > ids::number(text(found, "last_message_id"))
        {
            found["last_message_id"] = json!(id);
        }

        let counts = id != channel && message["type"] != crate::mirrored::THREAD_STARTER;
        let known = self
            .messages
            .entry(channel.clone())
            .or_default()
            .insert(ids::number(&id), message)
            .is_some();

        if !known
            && counts
            && let Some(thread) = self
                .channels
                .get_mut(&channel)
                .filter(|found| is_thread(found))
        {
            for count in ["message_count", "total_message_sent"] {
                thread[count] = json!(thread[count].as_u64().unwrap_or_default() + 1);
            }
        }
    }

    pub fn delivered(&self, message: &Value) -> Value {
        let mut event = crate::rest::public(message);
        let channel = text(message, "channel_id");

        if let Some(guild) = self.guild_of(channel) {
            event["guild_id"] = json!(guild);
            let mut member = self.member(&guild, text(&message["author"], "id"));

            if let Some(fields) = member.as_object_mut() {
                fields.remove("user");
                event["member"] = member;
            }
        }

        event["channel_type"] = self
            .channels
            .get(channel)
            .map_or(json!(0), |found| found["type"].clone());

        event
    }

    pub fn post(&mut self, message: Value) -> Value {
        let channel = text(&message, "channel_id").to_owned();
        self.stop_typing(&channel, text(&message["author"], "id"));
        self.remember_read(&channel);
        self.insert(message.clone());
        let event = self.delivered(&message);
        self.emit("MESSAGE_CREATE", event);
        self.count_ping(&message);
        self.await_preview(&message);

        message
    }

    pub(crate) fn count_ping(&mut self, message: &Value) -> bool {
        let mine = message["author"]["id"] == self.me.as_str();

        if !mine && !self.pings_me(message) {
            return false;
        }

        let state = self.read_state(text(message, "channel_id"));

        if mine {
            state["last_message_id"] = message["id"].clone();
            state["mention_count"] = json!(0);
        } else {
            state["mention_count"] = json!(state["mention_count"].as_i64().unwrap_or(0) + 1);
        }

        true
    }

    pub(crate) fn remember_read(&mut self, channel: &str) -> bool {
        if self.read_states.contains_key(channel) {
            return false;
        }

        let read = self
            .channels
            .get(channel)
            .and_then(|found| found["last_message_id"].as_str())
            .unwrap_or("0")
            .to_owned();
        self.read_state(channel)["last_message_id"] = json!(read);

        true
    }

    pub fn read_to(&self, channel: &str) -> Option<&str> {
        self.read_states.get(channel)?["last_message_id"].as_str()
    }

    pub fn read_state(&mut self, channel: &str) -> &mut Value {
        self.read_states.entry(channel.to_owned()).or_insert_with(
            || json!({ "id": channel, "last_message_id": "0", "mention_count": 0, "flags": 0 }),
        )
    }

    pub fn acknowledge(&mut self, channel: &str, message: &str) {
        let state = self.read_state(channel);

        if state["last_message_id"] == message && state["mention_count"] == 0 {
            return;
        }

        state["last_message_id"] = json!(message);
        state["mention_count"] = json!(0);
        self.emit(
            "MESSAGE_ACK",
            json!({ "channel_id": channel, "message_id": message, "version": self.sequence + 1, "flags": 0, "last_viewed": null }),
        );
    }

    pub fn channel_override(&self, channel: &str) -> Option<&Value> {
        let guild = self.guild_of(channel).unwrap_or_else(|| "@me".to_owned());

        self.guild_settings.get(&guild)?["channel_overrides"]
            .as_array()?
            .iter()
            .find(|entry| entry["channel_id"] == channel)
    }

    pub fn is_muted(&self, channel: &str) -> bool {
        self.channel_override(channel)
            .is_some_and(|own| self.is_muted_now(own))
    }

    pub fn unread(&self, channel: &str) -> bool {
        let newest = self
            .channels
            .get(channel)
            .map_or(0, |found| ids::number(text(found, "last_message_id")));
        let read = self
            .read_states
            .get(channel)
            .map_or(0, |state| ids::number(text(state, "last_message_id")));

        newest > read
    }

    pub fn react(&mut self, channel: &str, id: &str, emoji: &Value, user: &str, on: bool) -> bool {
        let mine = user == self.me;

        let Some(message) = self.message_mut(channel, id) else {
            return false;
        };

        if !message["reactions"].is_array() {
            message["reactions"] = json!([]);
        }

        let Some(reactions) = message["reactions"].as_array_mut() else {
            return false;
        };

        let at = reactions
            .iter()
            .position(|reaction| same_emoji(&reaction["emoji"], emoji));

        let position = match (at, on) {
            (Some(position), _) => position,
            (None, true) => {
                reactions.push(json!({
                    "emoji": emoji,
                    "count": 0,
                    "count_details": { "burst": 0, "normal": 0 },
                    "burst_colors": [],
                    "me": false,
                    "me_burst": false,
                    "burst_me": false,
                    "burst_count": 0,
                    "by": [],
                }));
                reactions.len() - 1
            }
            (None, false) => return true,
        };

        let reaction = &mut reactions[position];
        let mut by: Vec<Value> = reaction["by"].as_array().cloned().unwrap_or_default();
        let held = by.iter().any(|person| person == user);

        if held == on {
            return true;
        }

        let count = reaction["count"].as_i64().unwrap_or(0) + if on { 1 } else { -1 };

        if on {
            by.push(json!(user));
        } else {
            by.retain(|person| person != user);
        }

        reaction["by"] = json!(by);
        reaction["count"] = json!(count);
        reaction["count_details"]["normal"] = json!(count);

        if mine {
            reaction["me"] = json!(on);
        }

        if count <= 0 {
            reactions.remove(position);
        }

        let guild = self.guild_of(channel);
        let mut event = json!({
            "user_id": user, "channel_id": channel, "message_id": id, "emoji": emoji, "burst": false, "type": 0,
        });

        if let Some(guild) = guild {
            event["guild_id"] = json!(guild);
        }

        let kind = if on {
            "MESSAGE_REACTION_ADD"
        } else {
            "MESSAGE_REACTION_REMOVE"
        };

        self.emit(kind, event);

        true
    }

    pub fn remove_message(&mut self, channel: &str, id: &str) -> bool {
        let removed = self
            .messages
            .get_mut(channel)
            .and_then(|messages| messages.remove(&ids::number(id)))
            .is_some();

        if removed {
            let mut event = json!({ "id": id, "channel_id": channel });

            if let Some(guild) = self.guild_of(channel) {
                event["guild_id"] = json!(guild);
            }

            self.emit("MESSAGE_DELETE", event);
        }

        removed
    }

    pub(crate) fn remove_messages(&mut self, channel: &str, ids: &[String]) {
        if let Some(messages) = self.messages.get_mut(channel) {
            messages.retain(|id, _| !ids.iter().any(|gone| ids::number(gone) == *id));
        }

        let guild = self.guild_of(channel);
        self.emit(
            "MESSAGE_DELETE_BULK",
            json!({ "ids": ids, "channel_id": channel, "guild_id": guild }),
        );
    }

    pub fn edit_message(&mut self, channel: &str, id: &str, changes: &Value) -> Option<Value> {
        let edited = ids::timestamp(self.now_ms);
        let before = self.message(channel, id)?;
        let mut message = before.clone();

        for (name, value) in changes
            .as_object()?
            .iter()
            .filter(|(name, _)| *name != "allowed_mentions")
        {
            message[name] = value.clone();
        }

        if changes["content"].is_string() {
            if !has_flag(before, THINKING) {
                message["edited_timestamp"] = json!(edited);
            }

            self.address_after_edit(&mut message, before, &changes["allowed_mentions"]);
            drop_unlinked(&mut message, before);
        }

        self.message_mut(channel, id)?.clone_from(&message);
        let event = self.delivered(&message);
        self.emit("MESSAGE_UPDATE", event);

        if changes["content"].is_string() || changes["flags"].is_u64() {
            self.await_preview(&message);
        }

        Some(message)
    }

    pub fn note_typing(&mut self, channel: &str, user: &str) {
        self.typing
            .entry(channel.to_owned())
            .or_default()
            .insert(user.to_owned(), self.now_ms + TYPING_MS);
    }

    pub fn stop_typing(&mut self, channel: &str, user: &str) {
        if let Some(typing) = self.typing.get_mut(channel) {
            typing.remove(user);
        }
    }

    pub fn typing_in(&self, channel: &str) -> Vec<&str> {
        self.typing
            .get(channel)
            .into_iter()
            .flatten()
            .filter(|(user, until)| **until > self.now_ms && **user != self.me)
            .map(|(user, _)| user.as_str())
            .collect()
    }

    pub fn start_typing(&mut self, channel: &str, user: &str) {
        self.note_typing(channel, user);
        let mut event = json!({
            "channel_id": channel, "user_id": user, "timestamp": self.now_ms / 1000,
        });

        if let Some(guild) = self.guild_of(channel) {
            event["member"] = self.member(&guild, user);
            event["guild_id"] = json!(guild);
        }

        self.emit("TYPING_START", event);
    }

    pub fn set_presence(&mut self, user: &str, status: &str, activities: &Value) {
        let client = if status == "offline" {
            json!({})
        } else {
            json!({ "mobile": status })
        };

        let presence = json!({
            "user": { "id": user }, "status": status, "activities": activities, "client_status": client,
        });
        self.presences.insert(user.to_owned(), presence.clone());
        let guilds: Vec<String> = self
            .guilds
            .iter()
            .filter(|(_, guild)| guild.members.contains_key(user))
            .map(|(id, _)| id.clone())
            .collect();

        if guilds.is_empty() {
            self.emit("PRESENCE_UPDATE", presence.clone());
        }

        for guild in guilds {
            let mut event = presence.clone();
            event["guild_id"] = json!(guild);
            self.emit("PRESENCE_UPDATE", event);
        }
    }

    pub fn set_relationship(&mut self, user: &str, kind: Option<i64>) {
        match kind {
            Some(kind) => {
                let relationship = json!({
                    "id": user,
                    "type": kind,
                    "nickname": null,
                    "since": ids::timestamp(self.now_ms),
                    "user_ignored": false,
                });
                self.relationships
                    .insert(user.to_owned(), relationship.clone());
                let mut event = relationship;
                event["user"] = self.users.get(user).cloned().unwrap_or(Value::Null);
                self.emit("RELATIONSHIP_ADD", event);
            }
            None => {
                if let Some(removed) = self.relationships.remove(user) {
                    self.emit(
                        "RELATIONSHIP_REMOVE",
                        json!({ "id": user, "type": removed["type"] }),
                    );
                }
            }
        }
    }

    pub fn set_ignored(&mut self, user: &str, on: bool) {
        let known = self.relationships.contains_key(user);

        if !known && !on {
            return;
        }

        let event = if known {
            "RELATIONSHIP_UPDATE"
        } else {
            "RELATIONSHIP_ADD"
        };

        let relationship = self.relationships.entry(user.to_owned()).or_insert_with(|| {
            json!({ "id": user, "type": 0, "nickname": null, "since": ids::timestamp(self.now_ms) })
        });
        relationship["user_ignored"] = json!(on);
        let mut sent = relationship.clone();
        sent["user"] = self.users.get(user).cloned().unwrap_or(Value::Null);
        self.emit(event, sent);
    }
}

pub fn same_emoji(left: &Value, right: &Value) -> bool {
    match (left["id"].as_str(), right["id"].as_str()) {
        (Some(left), Some(right)) => left == right,
        (None, None) => left["name"] == right["name"],
        _ => false,
    }
}

pub(crate) fn mentioned(content: &str, opening: &str) -> Vec<String> {
    content
        .split(opening)
        .skip(1)
        .filter_map(|rest| rest.split_once('>'))
        .map(|(id, _)| id.trim_start_matches('!').to_owned())
        .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
        .collect()
}
