use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::mirrored::{CHANNEL_MENU, MENTION_MENU, PERSON_MENU, ROLE_MENU};
use crate::rest::{Answer, public, unknown};
use crate::state::{World, text};

const BOTS: &str = include_str!("bots.toml");
const COMMAND: u64 = 2;
const CONTROL: u64 = 3;
const FORM: u64 = 5;
const REPLY_TYPE: u64 = 19;
const COMMAND_TYPE: u64 = 20;
pub(crate) const EPHEMERAL: u64 = 1 << 6;
pub(crate) const THINKING: u64 = 1 << 7;
const FAILS_AFTER_MS: i64 = 3000;
const NO_ANSWER: u64 = 1;
const BUILT: u64 = 1 << 15;
const ROW: u64 = 1;

#[derive(Deserialize)]
struct Cast {
    bots: Vec<Bot>,
}

#[derive(Deserialize)]
struct Bot {
    id: String,
    name: String,
    description: String,
    commands: Vec<Command>,
    #[serde(default)]
    controls: BTreeMap<String, Reply>,
    #[serde(default)]
    forms: BTreeMap<String, Form>,
}

#[derive(Deserialize)]
struct Command {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    options: Vec<Value>,
    reply: Reply,
}

#[derive(Deserialize)]
struct Form {
    title: String,
    components: Vec<Value>,
}

/// How a bot answers a command, a pressed control or a sent form.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Reply {
    content: String,
    embeds: Vec<Value>,
    components: Vec<Value>,
    ephemeral: bool,
    thinking_ms: i64,
    update: bool,
    form: String,
    silent: bool,
    allowed_mentions: Value,
}

/// What a bot still has to do.
#[derive(Clone, Debug)]
pub(crate) struct Promise {
    due_ms: i64,
    deed: Late,
}

#[derive(Clone, Debug)]
enum Late {
    Answer {
        channel: String,
        message: String,
        parts: Value,
    },
    Failure(Value),
}

static CAST: LazyLock<Vec<Bot>> =
    LazyLock::new(|| toml::from_str::<Cast>(BOTS).map_or_else(|_| Vec::new(), |cast| cast.bots));

fn account(bot: &Bot) -> Value {
    let mut user = World::user(&bot.id, &bot.name);
    user["bot"] = json!(true);

    user
}

pub(crate) fn command_index() -> Value {
    let applications: Vec<Value> = CAST
        .iter()
        .map(|bot| {
            json!({
                "id": bot.id, "name": bot.name, "description": bot.description, "icon": null,
                "bot_id": bot.id, "bot": account(bot), "flags": 0,
            })
        })
        .collect();
    let commands: Vec<Value> = CAST
        .iter()
        .flat_map(|bot| bot.commands.iter().map(move |command| (bot, command)))
        .map(|(bot, command)| {
            json!({
                "id": command.id, "application_id": bot.id, "version": command.id, "type": 1,
                "name": command.name, "description": command.description, "options": command.options,
                "integration_types": [0], "dm_permission": true, "nsfw": false,
            })
        })
        .collect();

    json!({ "applications": applications, "application_commands": commands, "version": "1" })
}

fn picked(data: &Value, value: &str) -> String {
    let is_role = data["resolved"]["roles"][value].is_object();

    match data["component_type"].as_u64() {
        Some(ROLE_MENU) => format!("<@&{value}>"),
        Some(MENTION_MENU) if is_role => format!("<@&{value}>"),
        Some(PERSON_MENU | MENTION_MENU) => format!("<@{value}>"),
        Some(CHANNEL_MENU) => format!("<#{value}>"),
        _ => value.to_owned(),
    }
}

fn is_built(components: &[Value]) -> bool {
    components.iter().any(|part| part["type"] != ROW)
}

fn given(body: &Value) -> BTreeMap<String, String> {
    let shown = |value: &Value| {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    };

    let options = body["data"]["options"].as_array().into_iter().flatten();
    let fields = body["data"]["components"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|row| row["components"].as_array().into_iter().flatten());
    let mut given: BTreeMap<String, String> = options
        .map(|option| (text(option, "name").to_owned(), shown(&option["value"])))
        .chain(fields.map(|field| (text(field, "custom_id").to_owned(), shown(&field["value"]))))
        .collect();

    if let Some(values) = body["data"]["values"].as_array() {
        let values: Vec<String> = values
            .iter()
            .map(|value| picked(&body["data"], &shown(value)))
            .collect();
        given.insert("values".to_owned(), values.join(", "));
    }

    given
}

fn filled(content: &str, given: &BTreeMap<String, String>) -> String {
    given
        .iter()
        .fold(content.to_owned(), |content, (name, value)| {
            content.replace(&format!("{{{name}}}"), value)
        })
}

impl World {
    pub(crate) fn interact(&mut self, body: &Value) -> Answer {
        let channel = text(body, "channel_id");
        self.readable(channel)?;
        let bot = CAST
            .iter()
            .find(|bot| body["application_id"] == bot.id.as_str())
            .ok_or_else(|| unknown(10002, "Application"))?;
        let mut body = body.clone();
        self.resolve_roles(&mut body);
        let body = &body;
        let asked = &body["data"];
        let control = || bot.controls.get(text(asked, "custom_id"));
        let command = bot
            .commands
            .iter()
            .find(|command| asked["id"] == command.id.as_str());

        let reply = match body["type"].as_u64() {
            Some(COMMAND) => command.map(|command| &command.reply),
            Some(CONTROL | FORM) => control(),
            _ => None,
        };

        let ids = json!({ "id": self.fresh_id(), "nonce": body["nonce"] });
        self.emit("INTERACTION_CREATE", ids.clone());

        let Some(reply) = reply.filter(|reply| !reply.silent) else {
            let mut failure = ids;
            failure["reason_code"] = json!(NO_ANSWER);
            self.promise(FAILS_AFTER_MS, Late::Failure(failure));

            return Ok(Value::Null);
        };

        if let Some(form) = bot.forms.get(&reply.form) {
            self.emit(
                "INTERACTION_MODAL_CREATE",
                json!({
                    "id": ids["id"], "nonce": ids["nonce"], "channel_id": channel,
                    "application": { "id": bot.id, "name": bot.name, "icon": null, "bot": account(bot) },
                    "custom_id": reply.form, "title": form.title, "components": form.components,
                }),
            );

            return Ok(Value::Null);
        }

        self.emit("INTERACTION_SUCCESS", ids.clone());
        self.reply_as(bot, reply, body, text(&ids, "id"), command);

        Ok(Value::Null)
    }

    fn resolve_roles(&self, body: &mut Value) {
        let guild = self.guild_of(text(body, "channel_id")).unwrap_or_default();
        let picked = body["data"]["values"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let roles: Map<String, Value> = self
            .guilds
            .get(&guild)
            .into_iter()
            .flat_map(|guild| &guild.roles)
            .filter(|(id, _)| picked.iter().any(|value| value == id.as_str()))
            .map(|(id, role)| (id.clone(), role.clone()))
            .collect();

        if !roles.is_empty() {
            body["data"]["resolved"] = json!({ "roles": roles });
        }
    }

    fn reply_as(
        &mut self,
        bot: &Bot,
        reply: &Reply,
        body: &Value,
        interaction: &str,
        command: Option<&Command>,
    ) {
        let channel = text(body, "channel_id");
        let mut given = given(body);
        given.insert("user".to_owned(), format!("<@{}>", self.me));
        let mut parts = json!({
            "content": filled(&reply.content, &given),
            "embeds": reply.embeds,
            "allowed_mentions": reply.allowed_mentions,
        });

        if reply.update {
            if !reply.components.is_empty() {
                parts["components"] = json!(reply.components);
            }

            self.edit_message(channel, text(body, "message_id"), &parts);
            return;
        }

        parts["components"] = json!(reply.components);
        self.users
            .entry(bot.id.clone())
            .or_insert_with(|| account(bot));

        let built = if is_built(&reply.components) {
            BUILT
        } else {
            0
        };

        let flags = built | if reply.ephemeral { EPHEMERAL } else { 0 };
        let is_thinking = reply.thinking_ms > 0;
        let mut message = self.compose(channel, &bot.id, "");
        let me = self.users.get(&self.me).cloned().unwrap_or_default();
        message["application_id"] = json!(bot.id);
        message["webhook_id"] = json!(bot.id);
        message["interaction_metadata"] = json!({
            "id": interaction, "type": body["type"], "user": me,
            "authorizing_integration_owners": {},
        });

        if let Some(command) = command {
            message["type"] = json!(COMMAND_TYPE);
            message["interaction"] =
                json!({ "id": interaction, "type": COMMAND, "name": command.name, "user": me });
        } else if let Some(original) = self.message(channel, text(body, "message_id")).map(public) {
            message["type"] = json!(REPLY_TYPE);
            message["message_reference"] = json!({
                "type": 0, "channel_id": channel, "message_id": original["id"], "guild_id": self.guild_of(channel),
            });
            message["referenced_message"] = original;
        }

        if is_thinking {
            message["flags"] = json!(flags | THINKING);
            let message = self.post(message);
            parts["flags"] = json!(flags);
            self.promise(
                reply.thinking_ms,
                Late::Answer {
                    channel: channel.to_owned(),
                    message: text(&message, "id").to_owned(),
                    parts,
                },
            );
            return;
        }

        message["flags"] = json!(flags);

        for (name, part) in parts
            .as_object()
            .into_iter()
            .flat_map(Map::iter)
            .filter(|(name, _)| *name != "allowed_mentions")
        {
            message[name] = part.clone();
        }

        self.address(&mut message, &reply.allowed_mentions);

        self.post(message);
    }

    fn promise(&mut self, delay_ms: i64, deed: Late) {
        self.promises.push(Promise {
            due_ms: self.now_ms + delay_ms,
            deed,
        });
    }

    /// Lets bots finish what they were slow with, shows link previews, and closes polls whose time is up.
    pub fn keep_promises(&mut self) {
        self.close_polls();
        self.keep_calls();
        self.keep_events();
        let now_ms = self.now_ms;
        let (due, later) = std::mem::take(&mut self.promises)
            .into_iter()
            .partition::<Vec<_>, _>(|promise| promise.due_ms <= now_ms);
        self.promises = later;
        self.keep_previews();

        for promise in due {
            match promise.deed {
                Late::Answer {
                    channel,
                    message,
                    parts,
                } => {
                    self.edit_message(&channel, &message, &parts);
                }
                Late::Failure(failure) => self.emit("INTERACTION_FAILURE", failure),
            }
        }
    }

    pub fn next_promise_ms(&self) -> Option<i64> {
        self.promises
            .iter()
            .map(|promise| promise.due_ms)
            .chain(self.next_poll_ms())
            .chain(self.next_call_ms())
            .chain(self.next_event_ms())
            .chain(self.next_preview_ms())
            .min()
    }
}
