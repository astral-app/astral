use serde_json::{Value, json};

use crate::ids;
use crate::limits;

use crate::permissions::{BAN_MEMBERS, MANAGE_CHANNELS, MANAGE_GUILD, MANAGE_ROLES};

use crate::bots::command_index;
use crate::expressions::Shelf;
use crate::rest::{Answer, Call, invalid, unknown};
use crate::state::{World, text};

const LOWEST_POSITION: u64 = 1;
const SEARCH_PAGE: usize = 25;

impl World {
    pub(crate) fn server_route(
        &mut self,
        call: &Call<'_>,
        guild: &str,
        rest: &[&str],
    ) -> Option<Answer> {
        match (call.method, rest) {
            ("PATCH", []) => Some(self.edit_guild(guild, call.body)),
            ("POST", ["channels"]) => Some(self.create_channel(guild, call.body)),
            ("POST", ["roles"]) => Some(self.create_role(guild, call.body)),
            ("PATCH", ["roles", role]) => Some(self.edit_role(guild, role, call.body)),
            ("DELETE", ["roles", role]) => Some(self.delete_role(guild, role)),
            ("GET", ["application-command-index"]) => Some(Ok(command_index())),
            (_, ["scheduled-events", rest @ ..]) => self.event_route(call, guild, rest),
            (_, [shelf, rest @ ..]) if Shelf::of(shelf).is_some() => {
                self.expression_route(call, guild, Shelf::of(shelf)?, rest)
            }
            ("GET", ["webhooks"]) => Some(self.webhooks_of(guild, None)),
            ("GET", ["invites"]) => Some(self.server_invites(guild)),
            ("GET", ["audit-logs"]) => Some(self.audit_log(guild, call)),
            ("PATCH", ["voice-states", user]) => Some(self.edit_voice_state(user, call.body)),
            ("GET", ["bans"]) => Some(self.banned(guild)),
            ("DELETE", ["bans", user]) => Some(self.unban(guild, user)),
            ("GET", ["threads", "active"]) => Some(Ok(self.active_threads(guild))),
            ("GET", ["messages", "search"]) => Some(Ok(self.search(call, &|world, channel| {
                world.channels[channel]["guild_id"] == guild
            }))),
            _ => None,
        }
    }

    fn edit_guild(&mut self, guild: &str, body: &Value) -> Answer {
        self.allowed_in(guild, MANAGE_GUILD)?;
        limits::server(body)?;

        let Some(found) = self.guilds.get_mut(guild) else {
            return Err(unknown(10004, "Guild"));
        };

        for (name, value) in body.as_object().into_iter().flatten() {
            found.properties[name] = value.clone();
        }

        let properties = found.properties.clone();
        self.emit("GUILD_UPDATE", properties);

        Ok(self.guilds[guild].described())
    }

    fn create_channel(&mut self, guild: &str, body: &Value) -> Answer {
        self.allowed_in(guild, MANAGE_CHANNELS)?;
        let name = named(body)?;
        limits::channel(body, &body["type"])?;
        let id = self.fresh_id();
        let position = self.channels.len();
        let channel = json!({
            "id": id, "type": body["type"].as_u64().unwrap_or(0), "guild_id": guild, "name": name, "position": position,
            "parent_id": body["parent_id"], "topic": body["topic"], "last_message_id": null,
            "rate_limit_per_user": body["rate_limit_per_user"].as_u64().unwrap_or(0),
            "permission_overwrites": body["permission_overwrites"].as_array().cloned().unwrap_or_default(), "flags": 0,
        });
        self.channels.insert(id.clone(), channel.clone());
        let after = body["parent_id"]
            .as_str()
            .and_then(|parent| {
                self.order.iter().rposition(|known| {
                    known == parent || self.channels[known]["parent_id"] == parent
                })
            })
            .map_or(self.order.len(), |at| at + 1);
        self.order.insert(after, id);
        self.emit("CHANNEL_CREATE", channel.clone());

        Ok(channel)
    }

    fn create_role(&mut self, guild: &str, body: &Value) -> Answer {
        self.allowed_in(guild, MANAGE_ROLES)?;
        limits::role(body)?;
        self.may_grant(guild, &Value::Null, &body["permissions"])?;
        let id = self.fresh_id();
        let mut role = json!({
            "id": id, "name": "new role", "color": 0,
            "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }, "hoist": false, "position": LOWEST_POSITION, "permissions": "0",
            "managed": false, "mentionable": false, "icon": null, "unicode_emoji": null, "flags": 0,
        });
        overlay(&mut role, body);

        if body["colors"].is_null() {
            role["colors"]["primary_color"] = role["color"].clone();
        }

        self.keep_role(guild, "GUILD_ROLE_CREATE", role)
    }

    fn edit_role(&mut self, guild: &str, role: &str, body: &Value) -> Answer {
        self.allowed_in(guild, MANAGE_ROLES)?;

        let Some(mut changed) = self.guilds[guild].roles.get(role).cloned() else {
            return Err(unknown(10011, "Role"));
        };

        self.above_role(guild, role)?;
        limits::role(body)?;
        self.may_grant(guild, &changed["permissions"], &body["permissions"])?;
        overlay(&mut changed, body);
        self.keep_role(guild, "GUILD_ROLE_UPDATE", changed)
    }

    fn keep_role(&mut self, guild: &str, event: &str, role: Value) -> Answer {
        if let Some(found) = self.guilds.get_mut(guild) {
            found
                .roles
                .insert(text(&role, "id").to_owned(), role.clone());
        }

        self.emit(event, json!({ "guild_id": guild, "role": role }));

        Ok(role)
    }

    fn delete_role(&mut self, guild: &str, role: &str) -> Answer {
        self.allowed_in(guild, MANAGE_ROLES)?;
        self.may_hand_out(guild, role)?;

        let Some(holders) = self
            .guilds
            .get_mut(guild)
            .and_then(|found| found.forget_role(role))
        else {
            return Err(unknown(10011, "Role"));
        };

        self.emit(
            "GUILD_ROLE_DELETE",
            json!({ "guild_id": guild, "role_id": role }),
        );

        for user in holders {
            self.member_changed(guild, &user);
        }

        Ok(Value::Null)
    }

    fn banned(&self, guild: &str) -> Answer {
        self.allowed_in(guild, BAN_MEMBERS)?;

        Ok(self
            .bans
            .get(guild)
            .into_iter()
            .flatten()
            .map(|user| json!({ "reason": self.ban_reason(guild, user), "user": self.users.get(user) }))
            .collect())
    }

    fn unban(&mut self, guild: &str, user: &str) -> Answer {
        self.allowed_in(guild, BAN_MEMBERS)?;

        if !self
            .bans
            .get_mut(guild)
            .is_some_and(|bans| bans.remove(user))
        {
            return Err(unknown(10026, "Ban"));
        }

        let person = self.users.get(user).cloned().unwrap_or(Value::Null);
        self.emit(
            "GUILD_BAN_REMOVE",
            json!({ "guild_id": guild, "user": person }),
        );

        Ok(Value::Null)
    }

    fn active_threads(&self, guild: &str) -> Value {
        let threads: Vec<&Value> = self
            .channels
            .values()
            .filter(|channel| {
                channel["guild_id"] == guild
                    && channel["thread_metadata"]["archived"] == false
                    && self.sees(channel)
            })
            .collect();

        json!({ "threads": threads, "members": [], "has_more": false })
    }

    pub(crate) fn archived_threads(&self, parent: &str) -> Value {
        let threads: Vec<&Value> = self
            .channels
            .values()
            .filter(|channel| {
                channel["parent_id"] == parent && channel["thread_metadata"]["archived"] == true
            })
            .collect();

        json!({ "threads": threads, "members": [], "has_more": false })
    }

    pub(crate) fn search(&self, call: &Call<'_>, within: &dyn Fn(&World, &str) -> bool) -> Value {
        let wanted = call.query("content").unwrap_or_default().to_lowercase();
        let words: Vec<&str> = wanted.split_whitespace().collect();
        let author = call.query("author_id");
        let only = call.query("channel_id");
        let skipped = call
            .query("offset")
            .and_then(|offset| offset.parse().ok())
            .unwrap_or(0);
        let mut found: Vec<&Value> = self
            .messages
            .iter()
            .filter(|(channel, _)| {
                self.channels.contains_key(*channel)
                    && within(self, channel)
                    && only.is_none_or(|only| only == channel.as_str())
                    && self
                        .require(channel, crate::permissions::READ_HISTORY)
                        .is_ok()
            })
            .flat_map(|(_, messages)| messages.values())
            .filter(|message| {
                let content = text(message, "content").to_lowercase();

                words.iter().all(|word| content.contains(word))
                    && author.is_none_or(|author| message["author"]["id"] == author)
            })
            .collect();
        found.sort_by_key(|message| std::cmp::Reverse(ids::number(text(message, "id"))));
        let total = found.len();
        let page: Vec<Value> = found
            .into_iter()
            .skip(skipped)
            .take(SEARCH_PAGE)
            .map(|message| {
                let mut hit = crate::rest::public(message);
                hit["hit"] = json!(true);

                json!([hit])
            })
            .collect();

        json!({ "total_results": total, "messages": page, "analytics_id": null, "doing_deep_historical_index": false })
    }
}

fn named(body: &Value) -> Result<String, crate::rest::Refusal> {
    let name = text(body, "name").trim().to_owned();

    if name.is_empty() {
        Err(invalid(
            "name",
            "BASE_TYPE_REQUIRED",
            "This field is required",
        ))
    } else {
        Ok(name)
    }
}

fn overlay(target: &mut Value, changes: &Value) {
    for (name, value) in changes.as_object().into_iter().flatten() {
        target[name] = value.clone();
    }
}
