use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::expressions::Shelf;
use crate::ids;
use crate::permissions::VIEW_AUDIT_LOG;
use crate::rest::{Answer, Call};
use crate::state::{World, is_private, is_thread, text};

const KEPT: usize = 500;
const PAGE: usize = 50;
const MEMBER_BANNED: u64 = 22;
const ROLES_CHANGED: u64 = 25;
const MESSAGE_DELETED: u64 = 72;
const MESSAGES_DELETED: u64 = 73;

const NOT_CHANGES: [&str; 14] = [
    "id",
    "guild_id",
    "sound_id",
    "user",
    "user_id",
    "creator",
    "user_count",
    "version",
    "last_message_id",
    "token",
    "url",
    "guild",
    "channel",
    "inviter",
];

/// What a request is about to do to a server, as the audit log tells it.
pub(crate) struct Deed {
    guild: String,
    action: u64,
    target: Option<String>,
    subject: Subject,
    before: Value,
    options: Value,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Subject {
    Server,
    Channel,
    Role,
    Member,
    Invite,
    Webhook,
    Shelf(Shelf),
    Event,
    Stage,
    Nothing,
}

fn step(method: &str) -> u64 {
    match method {
        "POST" => 0,
        "PATCH" => 1,
        _ => 2,
    }
}

fn changes(before: &Value, after: &Value) -> Vec<Value> {
    let empty = Map::new();
    let (old, new) = (
        before.as_object().unwrap_or(&empty),
        after.as_object().unwrap_or(&empty),
    );
    let fields: BTreeSet<&String> = old.keys().chain(new.keys()).collect();

    fields
        .into_iter()
        .filter(|field| !NOT_CHANGES.contains(&field.as_str()))
        .filter_map(|field| {
            let (was, is) = (
                old.get(field).unwrap_or(&Value::Null),
                new.get(field).unwrap_or(&Value::Null),
            );

            if was == is {
                return None;
            }

            let mut change = json!({ "key": field });

            if !was.is_null() {
                change["old_value"] = was.clone();
            }

            if !is.is_null() {
                change["new_value"] = is.clone();
            }

            Some(change)
        })
        .collect()
}

impl World {
    fn subject(&self, guild: &str, subject: Subject, id: &str) -> Value {
        let Some(found) = self.guilds.get(guild) else {
            return Value::Null;
        };

        match subject {
            Subject::Server => Some(&found.properties),
            Subject::Channel => self.channels.get(id),
            Subject::Role => found.roles.get(id),
            Subject::Member => found.members.get(id),
            Subject::Invite => self.invites.get(id),
            Subject::Webhook => found.webhooks.get(id),
            Subject::Event => found.events.get(id),
            Subject::Stage => found.stages.get(id),
            Subject::Shelf(shelf) => shelf
                .held(found)
                .iter()
                .find(|entry| entry[shelf.id()] == id),
            Subject::Nothing => None,
        }
        .cloned()
        .unwrap_or_default()
    }

    fn server_deed(method: &str, guild: &str, rest: &[&str]) -> Option<(u64, Subject, String)> {
        let step = step(method);

        Some(match (method, rest) {
            ("PATCH", []) => (1, Subject::Server, guild.to_owned()),
            ("POST", ["channels"]) => (10, Subject::Channel, String::new()),
            ("POST", ["roles"]) => (30, Subject::Role, String::new()),
            ("PATCH" | "DELETE", ["roles", role]) => (30 + step, Subject::Role, (*role).to_owned()),
            ("DELETE", ["members", user]) => (20, Subject::Nothing, (*user).to_owned()),
            ("PUT", ["bans", user]) => (MEMBER_BANNED, Subject::Nothing, (*user).to_owned()),
            ("DELETE", ["bans", user]) => (23, Subject::Nothing, (*user).to_owned()),
            ("PATCH", ["members", user]) if *user != "@me" => {
                (24, Subject::Member, (*user).to_owned())
            }
            ("PUT" | "DELETE", ["members", user, "roles", _]) => {
                (ROLES_CHANGED, Subject::Nothing, (*user).to_owned())
            }
            ("POST", ["scheduled-events"]) => (100, Subject::Event, String::new()),
            ("PATCH" | "DELETE", ["scheduled-events", event]) => {
                (100 + step, Subject::Event, (*event).to_owned())
            }
            ("POST" | "PATCH" | "DELETE", [shelf, id @ ..]) if id.len() < 2 => {
                let shelf = Shelf::of(shelf)?;

                let first = match shelf {
                    Shelf::Emoji => 60,
                    Shelf::Sticker => 90,
                    Shelf::Sound => 130,
                };

                (
                    first + step,
                    Subject::Shelf(shelf),
                    id.first().map(|id| (*id).to_owned()).unwrap_or_default(),
                )
            }
            _ => return None,
        })
    }

    fn channel_deed(
        &self,
        call: &Call<'_>,
        channel: &str,
        rest: &[&str],
    ) -> Option<(u64, Subject, String, Value)> {
        let found = self.channels.get(channel)?;
        let own = channel.to_owned();

        let author = |message: &str| {
            self.message(channel, message)
                .map(|message| text(&message["author"], "id").to_owned())
        };

        Some(match (call.method, rest) {
            ("PATCH" | "DELETE", []) => {
                let first = if is_thread(found) { 110 } else { 10 };
                (
                    first + step(call.method),
                    Subject::Channel,
                    own,
                    Value::Null,
                )
            }
            ("POST", ["threads"] | ["messages", _, "threads"]) => {
                (110, Subject::Channel, String::new(), Value::Null)
            }
            ("POST", ["invites"]) => (40, Subject::Invite, String::new(), Value::Null),
            ("POST", ["webhooks"]) => (50, Subject::Webhook, String::new(), Value::Null),
            ("DELETE", ["messages", message]) => {
                let author = author(message).filter(|author| *author != self.me)?;
                (
                    MESSAGE_DELETED,
                    Subject::Nothing,
                    author,
                    json!({ "channel_id": channel, "count": "1" }),
                )
            }
            ("POST", ["messages", "bulk-delete"]) => (
                MESSAGES_DELETED,
                Subject::Nothing,
                own,
                json!({ "count": call.body["messages"].as_array().map_or(0, Vec::len).to_string() }),
            ),
            ("PUT" | "DELETE", ["pins", message] | ["messages", "pins", message]) => (
                if call.method == "PUT" { 74 } else { 75 },
                Subject::Nothing,
                author(message)?,
                json!({ "channel_id": channel, "message_id": message }),
            ),
            _ => return None,
        })
    }

    /// Notes what a request would change, before it is carried out.
    pub(crate) fn planned(&self, call: &Call<'_>) -> Option<Deed> {
        if call.method == "GET" {
            return None;
        }

        let (guild, action, subject, target, options) = match call.path.as_slice() {
            ["guilds", guild, rest @ ..] => {
                let (action, subject, target) = Self::server_deed(call.method, guild, rest)?;
                ((*guild).to_owned(), action, subject, target, Value::Null)
            }
            ["channels", channel, rest @ ..] => {
                if is_private(self.channels.get(*channel)?) {
                    return None;
                }

                let (action, subject, target, options) = self.channel_deed(call, channel, rest)?;
                (self.guild_of(channel)?, action, subject, target, options)
            }
            ["invites", code] if call.method == "DELETE" => (
                text(self.invites.get(*code)?, "guild_id").to_owned(),
                42,
                Subject::Invite,
                (*code).to_owned(),
                Value::Null,
            ),
            ["webhooks", id] => (
                self.webhook(id).ok()?.0,
                50 + step(call.method),
                Subject::Webhook,
                (*id).to_owned(),
                Value::Null,
            ),
            ["stage-instances", rest @ ..] => {
                let channel = rest
                    .first()
                    .copied()
                    .unwrap_or_else(|| text(call.body, "channel_id"));
                (
                    self.guild_of(channel)?,
                    83 + step(call.method),
                    Subject::Stage,
                    channel.to_owned(),
                    json!({ "channel_id": channel }),
                )
            }
            _ => return None,
        };

        Some(Deed {
            before: self.subject(&guild, subject, &target),
            target: (!target.is_empty()).then_some(target),
            guild,
            action,
            subject,
            options,
        })
    }

    fn role_change(&self, call: &Call<'_>, guild: &str) -> Vec<Value> {
        let ["guilds", _, "members", _, "roles", role] = call.path.as_slice() else {
            return Vec::new();
        };

        let name = self.guilds[guild]
            .roles
            .get(*role)
            .map(|role| role["name"].clone());

        let key = if call.method == "PUT" {
            "$add"
        } else {
            "$remove"
        };

        vec![json!({ "key": key, "new_value": [{ "id": role, "name": name }] })]
    }

    /// Writes a finished deed into the server's audit log.
    pub(crate) fn log_deed(&mut self, deed: Deed, call: &Call<'_>, answer: &Value) {
        let reason = self.reason.take();

        if !self.guilds.contains_key(&deed.guild) {
            return;
        }

        let target = deed.target.unwrap_or_else(|| {
            ["id", "sound_id", "code"]
                .iter()
                .map(|field| text(answer, field))
                .find(|id| !id.is_empty())
                .unwrap_or_default()
                .to_owned()
        });

        let changed = if deed.action == ROLES_CHANGED {
            self.role_change(call, &deed.guild)
        } else {
            changes(
                &deed.before,
                &self.subject(&deed.guild, deed.subject, &target),
            )
        };

        if call.method == "PATCH" && changed.is_empty() {
            return;
        }

        let is_id = target.bytes().all(|byte| byte.is_ascii_digit()) && !target.is_empty();
        let mut entry = json!({
            "id": self.fresh_id(), "action_type": deed.action, "user_id": self.me, "target_id": is_id.then_some(target), "changes": changed,
        });

        if let Some(reason) = reason {
            entry["reason"] = json!(reason);
        }

        if !deed.options.is_null() {
            entry["options"] = deed.options;
        }

        if let Some(found) = self.guilds.get_mut(&deed.guild) {
            found.audit.push(entry.clone());
            let extra = found.audit.len().saturating_sub(KEPT);
            found.audit.drain(..extra);
        }

        entry["guild_id"] = json!(deed.guild);
        self.emit("GUILD_AUDIT_LOG_ENTRY_CREATE", entry);
    }

    pub(crate) fn audit_log(&self, guild: &str, call: &Call<'_>) -> Answer {
        self.allowed_in(guild, VIEW_AUDIT_LOG)?;
        let number = |name: &str| call.query(name).map(ids::number);
        let (before, after) = (number("before"), number("after"));
        let most = call
            .query("limit")
            .and_then(|most| most.parse().ok())
            .unwrap_or(PAGE)
            .clamp(1, 2 * PAGE);
        let found = &self.guilds[guild];
        let entries: Vec<&Value> = found
            .audit
            .iter()
            .rev()
            .filter(|entry| {
                let id = ids::number(text(entry, "id"));

                before.is_none_or(|before| id < before)
                    && after.is_none_or(|after| id > after)
                    && call
                        .query("user_id")
                        .is_none_or(|user| entry["user_id"] == user)
                    && call
                        .query("target_id")
                        .is_none_or(|target| entry["target_id"] == target)
                    && number("action_type").is_none_or(|action| entry["action_type"] == action)
            })
            .take(most)
            .collect();
        let named: BTreeSet<&str> = entries
            .iter()
            .flat_map(|entry| [text(entry, "user_id"), text(entry, "target_id")])
            .collect();

        Ok(json!({
            "audit_log_entries": entries,
            "users": named.iter().filter_map(|id| self.users.get(*id)).collect::<Vec<_>>(),
            "webhooks": found.webhooks.values().collect::<Vec<_>>(),
            "guild_scheduled_events": found.events.values().collect::<Vec<_>>(),
            "threads": named.iter().filter_map(|id| self.channels.get(*id)).filter(|channel| is_thread(channel)).collect::<Vec<_>>(),
            "integrations": [], "application_commands": [], "auto_moderation_rules": [],
        }))
    }

    /// Why someone was banned, if the audit log still knows.
    pub(crate) fn ban_reason(&self, guild: &str, user: &str) -> Value {
        self.guilds
            .get(guild)
            .into_iter()
            .flat_map(|found| found.audit.iter().rev())
            .find(|entry| entry["action_type"] == MEMBER_BANNED && entry["target_id"] == user)
            .map(|entry| entry["reason"].clone())
            .unwrap_or_default()
    }
}
