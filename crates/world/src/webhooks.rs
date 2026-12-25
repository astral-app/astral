use serde_json::{Value, json};

use crate::permissions::MANAGE_WEBHOOKS;
use crate::rest::{Answer, Call, Refusal, invalid, public, refuse, unknown};
use crate::state::{World, text};

const MOST_IN_CHANNEL: usize = 15;
const NAME: usize = 80;
const INCOMING: u64 = 1;
const EPHEMERAL_PARTS: [&str; 4] = ["allowed_mentions", "username", "avatar_url", "thread_name"];
const FORBIDDEN_NAMES: [&str; 2] = ["clyde", "discord"];
const EMPTY_MESSAGE: u64 = 50006;

fn unknown_webhook() -> Refusal {
    unknown(10015, "Webhook")
}

fn check_name(body: &Value) -> Result<(), Refusal> {
    let Some(name) = body["name"].as_str() else {
        return Ok(());
    };

    if name.trim().is_empty() || name.chars().count() > NAME {
        return Err(invalid(
            "name",
            "BASE_TYPE_BAD_LENGTH",
            &format!("Must be between 1 and {NAME} in length."),
        ));
    }

    let name = name.to_lowercase();

    if let Some(word) = FORBIDDEN_NAMES.iter().find(|word| name.contains(**word)) {
        return Err(invalid(
            "name",
            "USERNAME_INVALID_CONTAINS",
            &format!("Username cannot contain \"{word}\""),
        ));
    }

    Ok(())
}

fn without_token(webhook: &Value) -> Value {
    let mut webhook = webhook.clone();

    if let Some(fields) = webhook.as_object_mut() {
        fields.remove("token");
        fields.remove("url");
        fields.remove("user");
    }

    webhook
}

impl World {
    pub(crate) fn webhook(&self, id: &str) -> Result<(String, Value), Refusal> {
        self.guilds
            .iter()
            .find_map(|(guild, found)| Some((guild.clone(), found.webhooks.get(id)?.clone())))
            .ok_or_else(unknown_webhook)
    }

    pub(crate) fn webhook_route(&mut self, call: &Call<'_>, rest: &[&str]) -> Option<Answer> {
        match (call.method, rest) {
            ("GET", [id]) => Some(self.managed_webhook(id).map(|(_, webhook)| webhook)),
            ("PATCH", [id]) => Some(self.edit_webhook(id, call.body)),
            ("DELETE", [id]) => Some(
                self.managed_webhook(id)
                    .and_then(|(guild, webhook)| self.delete_webhook(&guild, &webhook)),
            ),
            (method, [id, token, rest @ ..]) => {
                let (guild, webhook) = match self.webhook(id) {
                    Ok((_, webhook)) if webhook["token"] != *token => {
                        return Some(Err(refuse(401, 50027, "Invalid Webhook Token")));
                    }
                    Ok(found) => found,
                    Err(refusal) => return Some(Err(refusal)),
                };

                match (method, rest) {
                    ("GET", []) => Some(Ok(without_token(&webhook))),
                    ("DELETE", []) => Some(self.delete_webhook(&guild, &webhook)),
                    ("POST", []) => Some(self.run_webhook(&webhook, call)),
                    ("GET", ["messages", message]) => Some(
                        self.webhook_message(&webhook, message)
                            .map(|message| public(&message)),
                    ),
                    ("PATCH", ["messages", message]) => {
                        Some(self.edit_webhook_message(&webhook, message, call.body))
                    }
                    ("DELETE", ["messages", message]) => {
                        Some(self.webhook_message(&webhook, message).map(|_| {
                            self.remove_message(text(&webhook, "channel_id"), message);
                            Value::Null
                        }))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn managed_webhook(&self, id: &str) -> Result<(String, Value), Refusal> {
        let (guild, webhook) = self.webhook(id)?;
        self.require(text(&webhook, "channel_id"), MANAGE_WEBHOOKS)?;

        Ok((guild, webhook))
    }

    pub(crate) fn webhooks_of(&self, guild: &str, channel: Option<&str>) -> Answer {
        match channel {
            Some(channel) => self.require(channel, MANAGE_WEBHOOKS)?,
            None => self.allowed_in(guild, MANAGE_WEBHOOKS)?,
        }

        Ok(self.guilds[guild]
            .webhooks
            .values()
            .filter(|webhook| channel.is_none_or(|channel| webhook["channel_id"] == channel))
            .cloned()
            .collect())
    }

    fn webhooks_changed(&mut self, guild: &str, channel: &str) {
        self.emit(
            "WEBHOOKS_UPDATE",
            json!({ "guild_id": guild, "channel_id": channel }),
        );
    }

    pub(crate) fn create_webhook(&mut self, channel: &str, body: &Value) -> Answer {
        self.require(channel, MANAGE_WEBHOOKS)?;
        check_name(body)?;

        if !body["name"].is_string() {
            return Err(invalid(
                "name",
                "BASE_TYPE_REQUIRED",
                "This field is required",
            ));
        }

        let guild = self.guild_of(channel).ok_or_else(unknown_webhook)?;
        let in_channel = self.guilds[&guild]
            .webhooks
            .values()
            .filter(|webhook| webhook["channel_id"] == channel)
            .count();

        if in_channel >= MOST_IN_CHANNEL {
            return Err(refuse(
                400,
                30007,
                "Maximum number of webhooks reached (15)",
            ));
        }

        let id = self.fresh_id();
        let token = format!("studio-{id}");
        let webhook = json!({
            "id": id, "type": INCOMING, "guild_id": guild, "channel_id": channel, "name": body["name"], "avatar": null,
            "application_id": null, "token": token, "url": format!("https://discord.com/api/webhooks/{id}/{token}"),
            "user": self.users.get(&self.me),
        });
        self.keep_webhook(&guild, webhook.clone());
        self.webhooks_changed(&guild, channel);

        Ok(webhook)
    }

    fn keep_webhook(&mut self, guild: &str, webhook: Value) {
        if let Some(found) = self.guilds.get_mut(guild) {
            found
                .webhooks
                .insert(text(&webhook, "id").to_owned(), webhook);
        }
    }

    fn edit_webhook(&mut self, id: &str, body: &Value) -> Answer {
        let (guild, mut webhook) = self.managed_webhook(id)?;
        check_name(body)?;
        let before = text(&webhook, "channel_id").to_owned();

        for field in ["name", "channel_id"] {
            if body[field].is_string() {
                webhook[field] = body[field].clone();
            }
        }

        let after = text(&webhook, "channel_id").to_owned();
        self.require(&after, MANAGE_WEBHOOKS)?;
        self.keep_webhook(&guild, webhook.clone());
        self.webhooks_changed(&guild, &before);

        if after != before {
            self.webhooks_changed(&guild, &after);
        }

        Ok(webhook)
    }

    fn delete_webhook(&mut self, guild: &str, webhook: &Value) -> Answer {
        if let Some(found) = self.guilds.get_mut(guild) {
            found.webhooks.remove(text(webhook, "id"));
        }

        self.webhooks_changed(guild, text(webhook, "channel_id"));

        Ok(Value::Null)
    }

    fn run_webhook(&mut self, webhook: &Value, call: &Call<'_>) -> Answer {
        let body = call.body;
        let is_empty = text(body, "content").trim().is_empty()
            && ["embeds", "components", "poll", "attachments"]
                .iter()
                .all(|part| match &body[*part] {
                    Value::Array(entries) => entries.is_empty(),
                    part => part.is_null(),
                });

        if is_empty {
            return Err(refuse(400, EMPTY_MESSAGE, "Cannot send an empty message"));
        }

        crate::limits::at_most(body, "content", 2000)?;
        let channel = call
            .query("thread_id")
            .unwrap_or_else(|| text(webhook, "channel_id"))
            .to_owned();
        let id = text(webhook, "id").to_owned();
        let mut message = self.compose(&channel, &id, text(body, "content"));

        for (part, value) in body
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(part, _)| !EPHEMERAL_PARTS.contains(&part.as_str()))
        {
            message[part] = value.clone();
        }

        let name = body["username"].as_str().unwrap_or(text(webhook, "name"));
        let mut author = World::user(&id, name);
        author["username"] = json!(name);
        author["global_name"] = Value::Null;
        author["discriminator"] = json!("0000");
        author["bot"] = json!(true);
        message["author"] = author;
        message["webhook_id"] = json!(id);
        self.address(&mut message, &body["allowed_mentions"]);
        let message = self.post(message);

        Ok(if call.query("wait") == Some("true") {
            public(&message)
        } else {
            Value::Null
        })
    }

    fn webhook_message(&self, webhook: &Value, id: &str) -> Answer {
        self.message(text(webhook, "channel_id"), id)
            .filter(|message| message["webhook_id"] == webhook["id"])
            .cloned()
            .ok_or_else(|| unknown(10008, "Message"))
    }

    fn edit_webhook_message(&mut self, webhook: &Value, id: &str, body: &Value) -> Answer {
        self.webhook_message(webhook, id)?;

        self.edit_message(text(webhook, "channel_id"), id, body)
            .map(|message| public(&message))
            .ok_or_else(|| unknown(10008, "Message"))
    }
}
