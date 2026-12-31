use astral_base::interactions::EPHEMERAL;
use serde_json::{Map, Value, json};

use crate::bots::command_index;
use crate::contents;
use crate::ids;
use crate::limits;
use crate::mirrored::{PIN_NOTICE, THREAD_NOTICE, THREAD_STARTER};
use crate::people::Act;

use crate::permissions::{
    ADD_REACTIONS, ATTACH_FILES, BAN_MEMBERS, BYPASS_SLOWMODE, CHANGE_NICKNAME,
    CREATE_PUBLIC_THREADS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES, MANAGE_NICKNAMES,
    MANAGE_ROLES, MANAGE_THREADS, MODERATE_MEMBERS, PIN_MESSAGES, READ_HISTORY, SEND_IN_THREADS,
    SEND_MESSAGES,
};

use crate::polls;
use crate::previews::without_suppressed;
use crate::settings;

use crate::state::{
    BLOCKED, DM, FORUM, FRIEND, GROUP_DM, PUBLIC_THREAD, World, is_private, is_thread, same_emoji,
    text,
};

/// The flag of a message a thread was started from.
const HAS_THREAD: u64 = 1 << 5;

/// Where the simulated Discord has files uploaded to.
pub const UPLOADS: &str = "https://discord-attachments-uploads-prd.storage.googleapis.com/";

const MAXIMUM_PAGE: usize = 100;
const DEFAULT_PAGE: usize = 50;
const GLOBAL: &str = "global";
const FORWARD: u64 = 1;
const MAXIMUM_PINS: usize = 250;
const CREATED: u16 = 201;
const LOCALE: &str = "en-US";
const NONCE_KEPT_MS: i64 = 180_000;
const BOT_PARTS: [&str; 2] = ["embeds", "components"];

#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    pub headers: Map<String, Value>,
    pub body: Value,
}

pub(crate) type Refusal = Box<Response>;
pub(crate) type Answer = Result<Value, Refusal>;

pub(crate) struct Call<'a> {
    pub method: &'a str,
    pub path: Vec<&'a str>,
    query: Vec<(String, String)>,
    pub body: &'a Value,
}

impl Call<'_> {
    fn creates(&self) -> bool {
        self.method == "POST"
            && matches!(
                self.path.as_slice(),
                ["channels", _, "threads"]
                    | ["channels", _, "messages", _, "threads"]
                    | [
                        "guilds",
                        _,
                        "channels" | "emojis" | "soundboard-sounds" | "stickers"
                    ]
            )
    }

    pub fn query(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// What a search asks for in its address, as the body of a search by tabs names it.
    pub fn filters(&self) -> Value {
        let mut filters = json!({});

        for (name, value) in &self.query {
            match name.as_str() {
                "channel_id" | "author_id" | "has" => {
                    if let Some(known) = filters[name].as_array_mut() {
                        known.push(json!(value));
                    } else {
                        filters[name] = json!([value]);
                    }
                }
                "content" => filters[name] = json!(value),
                "offset" => filters[name] = json!(value.parse::<u64>().unwrap_or_default()),
                "pinned" => filters[name] = json!(value == "true"),
                _ => {}
            }
        }

        filters
    }

    fn limit(&self) -> usize {
        self.query("limit")
            .and_then(|limit| limit.parse().ok())
            .unwrap_or(DEFAULT_PAGE)
            .clamp(1, MAXIMUM_PAGE)
    }
}

fn respond(status: u16, body: Value) -> Response {
    let mut headers = Map::new();
    headers.insert("content-type".into(), json!("application/json"));

    Response {
        status,
        headers,
        body,
    }
}

pub(crate) fn refuse(status: u16, code: u64, message: &str) -> Refusal {
    Box::new(respond(status, json!({ "message": message, "code": code })))
}

pub(crate) fn unknown(code: u64, what: &str) -> Refusal {
    refuse(404, code, &format!("Unknown {what}"))
}

fn missing_access() -> Refusal {
    refuse(403, 50001, "Missing Access")
}

pub(crate) fn missing_permissions() -> Refusal {
    refuse(403, 50013, "Missing Permissions")
}

pub(crate) fn invalid(field: &str, code: &str, message: &str) -> Refusal {
    let mut errors = Map::new();
    errors.insert(
        field.to_owned(),
        json!({ "_errors": [{ "code": code, "message": message }] }),
    );

    Box::new(respond(
        400,
        json!({ "message": "Invalid Form Body", "code": 50035, "errors": errors }),
    ))
}

fn limited(retry_ms: i64, scope: &str) -> Response {
    let is_global = scope == GLOBAL;
    let mut response = respond(
        429,
        json!({
            "message": "You are being rate limited.",
            "retry_after": retry_ms as f64 / 1000.0,
            "global": is_global,
        }),
    );
    retry_after(&mut response, retry_ms);
    response
        .headers
        .insert("x-ratelimit-scope".into(), json!(scope));

    if is_global {
        response
            .headers
            .insert("x-ratelimit-global".into(), json!("true"));
    }

    response
}

fn retry_after(response: &mut Response, retry_ms: i64) {
    let seconds = (retry_ms as f64 / 1000.0).ceil();
    response
        .headers
        .insert("retry-after".into(), json!(seconds.to_string()));
}

pub fn unescaped(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();

    while let [first, tail @ ..] = rest {
        let escaped = (*first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());

        if let Some(byte) = escaped {
            bytes.push(byte);
            rest = &tail[2..];
        } else {
            bytes.push(*first);
            rest = tail;
        }
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

fn parse_emoji(segment: &str) -> Value {
    let segment = unescaped(segment);

    match segment.rsplit_once(':') {
        Some((name, id)) if id.bytes().all(|byte| byte.is_ascii_digit()) => {
            json!({ "name": name.trim_start_matches("a:"), "id": id, "animated": segment.starts_with("a:") })
        }
        _ => json!({ "name": segment, "id": null }),
    }
}

pub fn public(message: &Value) -> Value {
    let mut message = message.clone();

    let reactions = message
        .get_mut("reactions")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten();

    for reaction in reactions {
        if let Some(fields) = reaction.as_object_mut() {
            fields.remove("by");
        }
    }

    polls::without_voters(&mut message);
    without_suppressed(&mut message);

    message
}

impl World {
    pub fn request(&mut self, method: &str, path: &str, body: &Value) -> Response {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let route = route
            .trim_start_matches("https://discord.com")
            .trim_start_matches("/api")
            .trim_start_matches("/v9")
            .trim_start_matches("/v10");

        let call = Call {
            method,
            path: route.split('/').filter(|part| !part.is_empty()).collect(),
            query: query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(name, value)| (unescaped(name), unescaped(value)))
                .collect(),
            body,
        };

        if !self.unhurried
            && let Some(wait) = self.too_many_requests()
        {
            return limited(wait, GLOBAL);
        }

        let allowance = (!self.unhurried)
            .then(|| self.spend(method, &call.path))
            .flatten();

        let mut response = match &allowance {
            Some(allowance) if allowance.refused => limited(allowance.wait_ms, "user"),
            _ => self.logged(&call, route),
        };

        if let Some(allowance) = allowance {
            allowance.write(&mut response.headers);
        }

        response
    }

    fn logged(&mut self, call: &Call<'_>, route: &str) -> Response {
        let planned = self.planned(call);
        let response = self.answer(call, route);

        if let Some(deed) = planned.filter(|_| response.status < 300) {
            self.log_deed(deed, call, &response.body);
        }

        self.reason = None;
        response
    }

    fn answer(&mut self, call: &Call<'_>, route: &str) -> Response {
        match self.route(call) {
            Some(Ok(Value::Null)) => respond(204, Value::Null),
            Some(Ok(answer)) => respond(if call.creates() { CREATED } else { 200 }, answer),
            Some(Err(refusal)) => *refusal,
            None => {
                let missing = format!("{} {route}", call.method);

                if !self.unsimulated.contains(&missing) {
                    self.unsimulated.push(missing);
                }

                respond(404, json!({ "message": "404: Not Found", "code": 0 }))
            }
        }
    }

    fn route(&mut self, call: &Call<'_>) -> Option<Answer> {
        if let Err(refusal) = self.may_use(call.method, &call.path) {
            return Some(Err(refusal));
        }

        match call.path.as_slice() {
            ["channels", "preload-messages"] if call.method == "POST" => {
                Some(Ok(self.preloaded(call.body)))
            }
            ["channels", channel, rest @ ..] => self.channel_route(call, channel, rest),
            ["users", "@me", rest @ ..] => self.own_route(call, rest),
            ["users", user, rest @ ..] => self.user_route(call, user, rest),
            ["guilds", guild, rest @ ..] => self.guild_route(call, guild, rest),
            ["read-states", "ack-bulk"] if call.method == "POST" => {
                Some(self.acknowledge_all(call))
            }
            ["stickers", sticker] if call.method == "GET" => Some(self.sticker(sticker)),
            ["emojis", emoji, "source"] if call.method == "GET" => Some(self.emoji_source(emoji)),
            ["interactions"] if call.method == "POST" => Some(self.interact(call.body)),
            ["invites", code] => self.invite_route(call, code),
            ["webhooks", rest @ ..] => self.webhook_route(call, rest),
            ["stage-instances", rest @ ..] => self.stage_route(call, rest),
            ["soundboard-default-sounds"] if call.method == "GET" => {
                Some(Ok(crate::stages::standard_sounds()))
            }
            ["applications", _, "external-assets"]
            | ["oauth2", "applications", _, "assets"]
            | ["gateway"] => Self::fixed_route(call),
            _ => None,
        }
    }

    fn fixed_route(call: &Call<'_>) -> Option<Answer> {
        match (call.method, call.path.as_slice()) {
            ("GET", ["gateway"]) => Some(Ok(json!({ "url": "wss://gateway.discord.gg" }))),
            ("GET", ["oauth2", "applications", _, "assets"]) => Some(Ok(json!([]))),
            ("POST", ["applications", _, "external-assets"]) => Some(Ok(Value::Array(
                call.body["urls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|url| {
                        json!({ "url": url, "external_asset_path": format!("external/studio/{}", url.trim_start_matches("https://")) })
                    })
                    .collect(),
            ))),
            _ => None,
        }
    }

    pub(crate) fn readable(&self, channel: &str) -> Result<Value, Refusal> {
        let Some(found) = self.channels.get(channel) else {
            return Err(unknown(10003, "Channel"));
        };

        if !self.sees(found) {
            return Err(missing_access());
        }

        Ok(found.clone())
    }

    pub(crate) fn require(&self, channel: &str, needed: u64) -> Result<(), Refusal> {
        if self.permissions(&self.me, channel) & needed == needed {
            Ok(())
        } else {
            Err(missing_permissions())
        }
    }

    fn channel_route(&mut self, call: &Call<'_>, channel: &str, rest: &[&str]) -> Option<Answer> {
        let found = match self.readable(channel) {
            Ok(found) => found,
            Err(refusal) => return Some(Err(refusal)),
        };

        match (call.method, rest) {
            ("GET", []) => Some(Ok(found)),
            ("PATCH", []) => Some(self.edit_channel(channel, &found, call.body)),
            ("DELETE", []) => Some(self.delete_channel(channel, &found)),
            ("GET", ["messages"]) => Some(self.history(channel, call)),
            ("GET", ["application-command-index"]) => Some(Ok(command_index())),
            ("POST", ["messages"]) => Some(self.send(channel, &found, call.body)),
            ("GET", ["messages", "pins"]) => Some(self.pins(channel)),
            ("GET", ["pins"]) => Some(self.pinned(channel)),
            ("PUT" | "DELETE", ["pins", id] | ["messages", "pins", id]) => {
                Some(self.pin(channel, id, call.method == "PUT"))
            }
            ("GET", ["messages", id]) if *id != "search" => Some(
                self.message(channel, id)
                    .map(public)
                    .ok_or_else(|| unknown(10008, "Message")),
            ),
            ("PATCH", ["messages", id]) => Some(self.edit(channel, id, call.body)),
            ("DELETE", ["messages", id]) => Some(self.delete(channel, id)),
            ("POST", ["messages", "bulk-delete"]) => Some(self.delete_many(channel, call.body)),
            ("POST", ["messages", id, "ack"]) => {
                self.acknowledge(channel, id);
                Some(Ok(json!({ "token": null })))
            }
            ("POST", ["messages", id, "threads"]) => {
                Some(self.open_thread(channel, &found, Some(id), call.body))
            }
            ("POST", ["threads"]) => Some(self.open_thread(channel, &found, None, call.body)),
            ("GET", ["messages", id, "reactions", emoji]) => {
                Some(self.reactors(channel, id, emoji, call))
            }
            ("PUT" | "DELETE", ["messages", id, "reactions", emoji, rest @ ..]) => {
                Some(self.reaction(channel, id, emoji, rest, call.method == "PUT"))
            }
            ("DELETE", ["messages", id, "reactions"]) => Some(self.clear_reactions(channel, id)),
            ("PUT", ["polls", id, "answers", "@me"]) => {
                Some(self.vote_mine(channel, id, call.body))
            }
            ("GET", ["polls", id, "answers", answer]) => Some(self.poll_voters(
                channel,
                id,
                answer,
                call.query("after").unwrap_or_default(),
                call.limit(),
            )),
            ("POST", ["polls", id, "expire"]) => Some(self.end_poll(channel, id)),
            (method, ["call", rest @ ..]) => Some(self.call_route(channel, method, rest)),
            ("POST", ["typing"]) => Some(self.type_in(channel, &found)),
            ("POST", ["invites"]) => Some(self.create_invite(channel, call.body)),
            ("GET", ["invites"]) => Some(self.channel_invites(channel)),
            ("GET", ["webhooks"]) => {
                Some(self.webhooks_of(text(&found, "guild_id"), Some(channel)))
            }
            ("POST", ["webhooks"]) => Some(self.create_webhook(channel, call.body)),
            ("POST", ["send-soundboard-sound"]) => {
                let me = self.me.clone();
                Some(self.play_sound(channel, &me, call.body))
            }
            ("GET", ["messages", "search"]) => {
                Some(Ok(self.search(call, &|_, known| known == channel)))
            }
            ("POST", ["messages", "search", "tabs"]) => {
                Some(Ok(self.search_tabs(call.body, &|_, known| known == channel)))
            }
            ("POST", ["post-data"]) => Some(
                self.require(channel, READ_HISTORY)
                    .map(|()| self.post_data(call.body)),
            ),
            ("GET", ["threads", "search"]) => Some(
                self.require(channel, READ_HISTORY)
                    .map(|()| self.thread_search(call, channel)),
            ),
            ("GET", ["threads", "archived", ..]) => Some(Ok(self.archived_threads(channel))),
            ("POST", ["attachments"]) => Some(self.upload_slots(channel, call.body)),
            ("PUT" | "DELETE", ["thread-members", "@me"]) => {
                Some(self.follow(channel, &found, call.method == "PUT"))
            }
            _ => None,
        }
    }

    fn history(&self, channel: &str, call: &Call<'_>) -> Answer {
        self.require(channel, READ_HISTORY)?;
        let limit = call.limit();
        let messages: Vec<&Value> = self
            .messages
            .get(channel)
            .into_iter()
            .flat_map(|messages| messages.values())
            .filter(|message| message["flags"].as_u64().unwrap_or_default() & EPHEMERAL == 0)
            .collect();
        let key = |message: &Value| ids::number(text(message, "id"));

        let chosen: Vec<&Value> = if let Some(around) = call.query("around") {
            let around = ids::number(around);
            let at = messages.partition_point(|message| key(message) < around);
            let start = at.saturating_sub(limit / 2);

            messages.iter().skip(start).take(limit).copied().collect()
        } else if let Some(after) = call.query("after") {
            let after = ids::number(after);

            messages
                .iter()
                .filter(|message| key(message) > after)
                .take(limit)
                .copied()
                .collect()
        } else {
            let before = call.query("before").map_or(u64::MAX, ids::number);
            let end = messages.partition_point(|message| key(message) < before);

            messages[end.saturating_sub(limit)..end].to_vec()
        };

        Ok(chosen.into_iter().rev().map(public).collect())
    }

    fn sending(&self, found: &Value) -> u64 {
        if is_thread(found) {
            SEND_IN_THREADS
        } else {
            SEND_MESSAGES
        }
    }

    fn sent_before(&self, body: &Value) -> Option<&Value> {
        let nonce = body
            .get("nonce")
            .filter(|_| body["enforce_nonce"] == true)?;
        let since = ids::number(&ids::snowflake(self.now_ms - NONCE_KEPT_MS, 0));

        self.messages
            .values()
            .flat_map(|messages| messages.range(since..))
            .map(|(_, message)| message)
            .find(|message| {
                message["nonce"] == *nonce && message["author"]["id"] == self.me.as_str()
            })
    }

    fn send(&mut self, channel: &str, found: &Value, body: &Value) -> Answer {
        self.require(channel, self.sending(found))?;

        if let Some(sent) = self.sent_before(body) {
            return Ok(public(sent));
        }

        self.reopen(channel, found)?;

        if found["type"] == DM
            && found["recipient_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(|person| self.relationship(person) == BLOCKED)
        {
            return Err(refuse(403, 50007, "Cannot send messages to this user"));
        }

        let content = text(body, "content").trim().to_owned();
        let attachments = body["attachments"].as_array().cloned().unwrap_or_default();
        let me = self.me.clone();
        let own_parts: &[&str] = if self.is_bot(&me) { &BOT_PARTS } else { &[] };
        let has_extras = !attachments.is_empty()
            || own_parts
                .iter()
                .chain(&["sticker_ids"])
                .any(|name| body[*name].as_array().is_some_and(|list| !list.is_empty()))
            || body["poll"].is_object()
            || body["message_reference"]["type"] == FORWARD;

        if content.is_empty() && !has_extras {
            return Err(refuse(400, 50006, "Cannot send an empty message"));
        }

        self.fits_message(body)?;
        self.fits_parts(channel, body)?;

        if !attachments.is_empty() {
            self.require(channel, ATTACH_FILES)?;
        }

        self.hold_back(channel, found)?;
        let mut message = self.compose(channel, &me, &content);
        self.address(&mut message, &body["allowed_mentions"]);

        if self.starts_post(channel, found) {
            message["id"] = json!(channel);
        }

        if let Some(nonce) = body.get("nonce") {
            message["nonce"] = nonce.clone();
        }

        if let Some(flags) = body["flags"].as_u64() {
            message["flags"] = json!(flags);
        }

        for part in own_parts {
            if body[*part].is_array() {
                message[*part] = body[*part].clone();
            }
        }

        if body["poll"].is_object() {
            message["poll"] = contents::poll(&body["poll"], self.now_ms);
        }

        if let Some(answered) = body["message_reference"]["message_id"].as_str() {
            let source = body["message_reference"]["channel_id"]
                .as_str()
                .unwrap_or(channel);

            let Some(original) = self.message(source, answered).map(public) else {
                return Err(invalid(
                    "message_reference",
                    "REPLIES_UNKNOWN_MESSAGE",
                    "Unknown message",
                ));
            };

            let forwarded = body["message_reference"]["type"] == FORWARD;
            message["message_reference"] = json!({
                "type": u8::from(forwarded), "channel_id": source, "message_id": answered, "guild_id": self.guild_of(source),
            });

            if forwarded {
                message["message_snapshots"] = json!([{ "message": original }]);
            } else {
                let author = original["author"].clone();
                message["type"] = json!(19);
                message["referenced_message"] = original;

                if body["allowed_mentions"]["replied_user"] != false
                    && let Some(mentions) = message["mentions"].as_array_mut()
                    && !mentions.contains(&author)
                {
                    mentions.push(author);
                }
            }
        }

        message["attachments"] = attachments
            .iter()
            .enumerate()
            .map(|(index, attachment)| self.stored_attachment(channel, index, attachment))
            .collect();
        message["sticker_items"] = body["sticker_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|id| {
                self.sticker(id).map_or_else(
                    |_| json!({ "id": id, "name": "sticker", "format_type": 1 }),
                    |sticker| json!({ "id": id, "name": sticker["name"], "format_type": sticker["format_type"] }),
                )
            })
            .collect();

        Ok(public(&self.post(message)))
    }

    fn type_in(&mut self, channel: &str, found: &Value) -> Answer {
        self.require(channel, self.sending(found))?;
        let me = self.me.clone();
        self.start_typing(channel, &me);

        Ok(Value::Null)
    }

    fn starts_post(&self, channel: &str, found: &Value) -> bool {
        let in_forum = self
            .channels
            .get(text(found, "parent_id"))
            .is_some_and(|parent| parent["type"] == FORUM);

        is_thread(found)
            && in_forum
            && self
                .messages
                .get(channel)
                .is_none_or(std::collections::BTreeMap::is_empty)
    }

    fn reopen(&mut self, channel: &str, found: &Value) -> Result<(), Refusal> {
        let state = &found["thread_metadata"];

        if state["locked"] == true && self.permissions(&self.me, channel) & MANAGE_THREADS == 0 {
            return Err(refuse(400, 160_005, "Thread is locked"));
        }

        if state["archived"] == true {
            let mut opened = found.clone();
            opened["thread_metadata"]["archived"] = json!(false);
            self.channels.insert(channel.to_owned(), opened.clone());
            self.emit("THREAD_UPDATE", opened);
        }

        Ok(())
    }

    fn follow(&mut self, channel: &str, found: &Value, on: bool) -> Answer {
        if !is_thread(found) {
            return Err(unknown(10003, "Channel"));
        }

        let mut changed = found.clone();

        changed["member"] = if on {
            json!({ "flags": 1, "join_timestamp": ids::timestamp(self.now_ms), "muted": false })
        } else {
            Value::Null
        };

        self.channels.insert(channel.to_owned(), changed.clone());
        self.emit("THREAD_UPDATE", changed);

        Ok(Value::Null)
    }

    pub(crate) fn stored_attachment(
        &self,
        channel: &str,
        index: usize,
        attachment: &Value,
    ) -> Value {
        let name = attachment["filename"].as_str().unwrap_or("file");
        let id = ids::snowflake(self.now_ms, index as u64);
        let uploaded = attachment["uploaded_filename"].as_str().unwrap_or(name);

        let mut stored = json!({
            "id": id,
            "filename": name,
            "size": attachment["file_size"].as_u64().or_else(|| attachment["size"].as_u64()).unwrap_or(0),
            "url": attachment["url"].as_str().map_or_else(|| format!("https://cdn.discordapp.com/attachments/{channel}/{id}/{name}"), str::to_owned),
            "proxy_url": format!("https://media.discordapp.net/attachments/{channel}/{id}/{name}"),
            "uploaded_filename": uploaded,
            "description": attachment["description"],
            "content_type": attachment["content_type"],
            "width": attachment["width"],
            "height": attachment["height"],
        });

        if let Some(fields) = stored.as_object_mut() {
            fields.append(&mut contents::attachment_extras(attachment));
        }

        stored
    }

    fn hold_back(&mut self, channel: &str, found: &Value) -> Result<(), Refusal> {
        let slow_ms = found["rate_limit_per_user"].as_i64().unwrap_or(0) * 1000;
        let exempt = self.permissions(&self.me, channel) & BYPASS_SLOWMODE != 0;
        let wait = self
            .sent_at
            .get(channel)
            .filter(|_| !exempt)
            .map(|last| last + slow_ms - self.now_ms)
            .filter(|wait| *wait > 0);

        let Some(wait) = wait else {
            self.sent_at.insert(channel.to_owned(), self.now_ms);

            return Ok(());
        };

        let mut slowed = refuse(
            429,
            20016,
            "This action cannot be performed due to slowmode rate limit.",
        );
        slowed.body["retry_after"] = json!(wait as f64 / 1000.0);
        slowed.body["global"] = json!(false);
        retry_after(&mut slowed, wait);

        Err(slowed)
    }

    fn edit(&mut self, channel: &str, id: &str, body: &Value) -> Answer {
        let Some(message) = self.message(channel, id) else {
            return Err(unknown(10008, "Message"));
        };

        let mine = message["author"]["id"] == self.me.as_str();

        if !mine && (body.get("content").is_some() || body.get("embeds").is_some()) {
            return Err(refuse(
                403,
                50005,
                "Cannot edit a message authored by another user",
            ));
        }

        if !mine {
            self.require(channel, MANAGE_MESSAGES)?;
        }

        if contents::is_voice(message) && body.get("content").is_some() {
            return Err(refuse(400, 50162, "Voice messages cannot be edited."));
        }

        self.fits_message(body)?;

        if body["content"].as_str().is_some_and(|content| {
            content.trim().is_empty()
                && message["attachments"]
                    .as_array()
                    .is_none_or(std::vec::Vec::is_empty)
        }) {
            return Err(refuse(400, 50006, "Cannot send an empty message"));
        }

        let mut changes = Map::new();

        for name in [
            "content",
            "embeds",
            "flags",
            "attachments",
            "components",
            "allowed_mentions",
        ] {
            if let Some(value) = body.get(name) {
                changes.insert(name.to_owned(), value.clone());
            }
        }

        self.edit_message(channel, id, &Value::Object(changes))
            .map(|message| public(&message))
            .ok_or_else(|| unknown(10008, "Message"))
    }

    fn delete(&mut self, channel: &str, id: &str) -> Answer {
        let Some(message) = self.message(channel, id) else {
            return Err(unknown(10008, "Message"));
        };

        if message["author"]["id"] != self.me.as_str() {
            if self.channels.get(channel).is_some_and(is_private) {
                return Err(refuse(403, 50003, "Cannot execute action on a DM channel"));
            }

            self.require(channel, MANAGE_MESSAGES)?;
        }

        self.remove_message(channel, id);

        Ok(Value::Null)
    }

    fn delete_many(&mut self, channel: &str, body: &Value) -> Answer {
        self.require(channel, MANAGE_MESSAGES)?;
        let chosen: Vec<String> = body["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect();

        self.may_delete_together(&chosen)?;
        self.remove_messages(channel, &chosen);

        Ok(Value::Null)
    }

    fn pinned(&self, channel: &str) -> Answer {
        self.require(channel, READ_HISTORY)?;

        Ok(self
            .messages
            .get(channel)
            .into_iter()
            .flat_map(|messages| messages.values().rev())
            .filter(|message| message["pinned"] == true)
            .map(public)
            .collect())
    }

    fn pins(&self, channel: &str) -> Answer {
        let pinned = self.pinned(channel)?;
        let items: Vec<Value> = pinned
            .as_array()
            .into_iter()
            .flatten()
            .map(|message| json!({ "pinned_at": message["timestamp"], "message": message }))
            .collect();

        Ok(json!({ "items": items, "has_more": false }))
    }

    fn pin(&mut self, channel: &str, id: &str, on: bool) -> Answer {
        let allowed = self.permissions(&self.me, channel);

        if allowed & (PIN_MESSAGES | MANAGE_MESSAGES) == 0
            && !self.channels.get(channel).is_some_and(is_private)
        {
            return Err(missing_permissions());
        }

        let held = self
            .messages
            .get(channel)
            .into_iter()
            .flat_map(|messages| messages.values())
            .filter(|message| message["pinned"] == true)
            .count();

        if on && held >= MAXIMUM_PINS {
            return Err(refuse(
                400,
                30003,
                "Maximum number of pins reached for the channel (250)",
            ));
        }

        let me = self.me.clone();

        self.pin_as(&me, channel, id, on)
            .map(|_| Value::Null)
            .ok_or_else(|| unknown(10008, "Message"))
    }

    pub(crate) fn pins_changed(&mut self, channel: &str) {
        let mut event =
            json!({ "channel_id": channel, "last_pin_timestamp": ids::timestamp(self.now_ms) });

        if let Some(guild) = self.guild_of(channel) {
            event["guild_id"] = json!(guild);
        }

        self.emit("CHANNEL_PINS_UPDATE", event);
    }

    pub(crate) fn pin_as(
        &mut self,
        user: &str,
        channel: &str,
        id: &str,
        on: bool,
    ) -> Option<Value> {
        self.edit_message(channel, id, &json!({ "pinned": on }))?;

        self.pins_changed(channel);

        if !on {
            return Some(Value::Null);
        }

        let mut notice = self.compose(channel, user, "");
        notice["type"] = json!(PIN_NOTICE);
        notice["message_reference"] =
            json!({ "channel_id": channel, "message_id": id, "guild_id": self.guild_of(channel) });

        Some(self.post(notice))
    }

    fn reactors(&self, channel: &str, id: &str, emoji: &str, call: &Call<'_>) -> Answer {
        let Some(message) = self.message(channel, id) else {
            return Err(unknown(10008, "Message"));
        };

        let emoji = parse_emoji(emoji);

        Ok(message["reactions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|reaction| same_emoji(&reaction["emoji"], &emoji))
            .flat_map(|reaction| reaction["by"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .filter_map(|user| self.users.get(user))
            .take(call.limit())
            .cloned()
            .collect())
    }

    fn reaction(
        &mut self,
        channel: &str,
        id: &str,
        emoji: &str,
        rest: &[&str],
        on: bool,
    ) -> Answer {
        let emoji = parse_emoji(emoji);
        let owner = rest
            .iter()
            .find(|part| {
                **part == "@me" || part.bytes().all(|byte| byte.is_ascii_digit()) && part.len() > 2
            })
            .copied()
            .unwrap_or("@me");

        let user = if owner == "@me" {
            self.me.clone()
        } else {
            self.require(channel, MANAGE_MESSAGES)?;
            owner.to_owned()
        };

        let Some(message) = self.message(channel, id) else {
            return Err(unknown(10008, "Message"));
        };

        let present = message["reactions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|reaction| same_emoji(&reaction["emoji"], &emoji));

        if on {
            self.require(
                channel,
                if present {
                    READ_HISTORY
                } else {
                    ADD_REACTIONS | READ_HISTORY
                },
            )?;
        }

        self.react(channel, id, &emoji, &user, on);

        Ok(Value::Null)
    }

    fn clear_reactions(&mut self, channel: &str, id: &str) -> Answer {
        self.require(channel, MANAGE_MESSAGES)?;

        let Some(message) = self.message_mut(channel, id) else {
            return Err(unknown(10008, "Message"));
        };

        message["reactions"] = json!([]);
        let guild = self.guild_of(channel);
        self.emit(
            "MESSAGE_REACTION_REMOVE_ALL",
            json!({ "channel_id": channel, "message_id": id, "guild_id": guild }),
        );

        Ok(Value::Null)
    }

    fn upload_slots(&self, channel: &str, body: &Value) -> Answer {
        self.require(channel, ATTACH_FILES)?;
        self.fits_uploads(channel, &body["files"])?;

        Ok(json!({
            "attachments": body["files"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, file)| {
                    let stored = format!("studio/{index}/{}", text(file, "filename"));

                    json!({
                        "id": file["id"],
                        "upload_url": format!("{UPLOADS}{stored}"),
                        "upload_filename": stored,
                    })
                })
                .collect::<Vec<_>>(),
        }))
    }

    fn announce_thread(&mut self, channel: &str, thread: &str, name: &str, from: Option<&str>) {
        let me = self.me.clone();
        let guild = self.guild_of(channel);

        if let Some(original) = from
            .and_then(|message| self.message(channel, message))
            .map(public)
        {
            let mut starter = self.compose(thread, &me, "");
            starter["type"] = json!(THREAD_STARTER);
            starter["message_reference"] = json!({ "type": 0, "channel_id": channel, "message_id": original["id"], "guild_id": guild });
            starter["referenced_message"] = original;
            self.post(starter);
        }

        let mut notice = self.compose(channel, &me, name);
        notice["type"] = json!(THREAD_NOTICE);
        notice["message_reference"] = json!({ "type": 0, "channel_id": thread, "guild_id": guild });
        self.post(notice);
    }

    fn open_thread(
        &mut self,
        channel: &str,
        found: &Value,
        from: Option<&str>,
        body: &Value,
    ) -> Answer {
        let in_forum = found["type"] == FORUM;
        self.require(
            channel,
            if in_forum {
                SEND_MESSAGES
            } else {
                CREATE_PUBLIC_THREADS
            },
        )?;
        let name = text(body, "name").trim().to_owned();

        if name.is_empty() {
            return Err(invalid(
                "name",
                "BASE_TYPE_REQUIRED",
                "This field is required",
            ));
        }

        limits::channel(body, &found["type"])?;
        let opening = &body["message"];

        if in_forum
            && text(opening, "content").trim().is_empty()
            && opening["attachments"].as_array().is_none_or(Vec::is_empty)
        {
            return Err(invalid(
                "message",
                "BASE_TYPE_REQUIRED",
                "This field is required",
            ));
        }

        let id = match from {
            Some(message) if self.message(channel, message).is_none() => {
                return Err(unknown(10008, "Message"));
            }
            Some(message) => message.to_owned(),
            None => self.fresh_id(),
        };

        if self.channels.contains_key(&id) {
            return Err(refuse(
                400,
                160_004,
                "A thread has already been created for this message",
            ));
        }

        let thread = json!({
            "applied_tags": body["applied_tags"].as_array().cloned().unwrap_or_default(),
            "id": id,
            "type": PUBLIC_THREAD,
            "guild_id": found["guild_id"],
            "parent_id": channel,
            "owner_id": self.me,
            "name": name,
            "last_message_id": null,
            "message_count": 0,
            "total_message_sent": 0,
            "member_count": 1,
            "rate_limit_per_user": 0,
            "flags": 0,
            "thread_metadata": { "archived": false, "auto_archive_duration": body["auto_archive_duration"].as_u64().unwrap_or(4320), "locked": false, "archive_timestamp": ids::timestamp(self.now_ms) },
            "member": { "id": id, "user_id": self.me, "flags": 1, "join_timestamp": ids::timestamp(self.now_ms), "muted": false },
        });
        self.channels.insert(id.clone(), thread.clone());

        let mut event = thread.clone();
        event["newly_created"] = json!(true);
        self.emit("THREAD_CREATE", event);

        if let Some(message) = from.and_then(|message| self.message_mut(channel, message)) {
            message["flags"] = json!(message["flags"].as_u64().unwrap_or_default() | HAS_THREAD);
            message["thread"] = thread.clone();
            let update = public(message);
            self.emit("MESSAGE_UPDATE", update);
        }

        if !in_forum {
            self.announce_thread(channel, &id, &name, from);
        }

        if in_forum {
            let message = self.send(&id, &thread, opening)?;
            let mut opened = self.channels.get(&id).cloned().unwrap_or(thread);
            opened["message"] = message;

            return Ok(opened);
        }

        Ok(thread)
    }

    fn edit_channel(&mut self, channel: &str, found: &Value, body: &Value) -> Answer {
        let needed = if is_thread(found) {
            MANAGE_THREADS
        } else {
            MANAGE_CHANNELS
        };

        if !is_private(found) && found["owner_id"] != self.me.as_str() {
            self.require(channel, needed)?;
        }

        limits::channel(body, &found["type"])?;

        Ok(self.change_channel(channel, found, body))
    }

    pub fn change_channel(&mut self, channel: &str, found: &Value, fields: &Value) -> Value {
        let mut changed = found.clone();

        for (name, value) in fields.as_object().into_iter().flatten() {
            if is_thread(found)
                && ["archived", "locked", "auto_archive_duration"].contains(&name.as_str())
            {
                changed["thread_metadata"][name] = value.clone();
            } else {
                changed[name] = value.clone();
            }
        }

        self.keep_channel(channel, changed)
    }

    pub(crate) fn keep_channel(&mut self, channel: &str, changed: Value) -> Value {
        self.channels.insert(channel.to_owned(), changed.clone());

        let event = if is_thread(&changed) {
            "THREAD_UPDATE"
        } else {
            "CHANNEL_UPDATE"
        };

        self.emit(event, changed.clone());

        changed
    }

    fn delete_channel(&mut self, channel: &str, found: &Value) -> Answer {
        if !is_private(found) {
            self.require(
                channel,
                if is_thread(found) {
                    MANAGE_THREADS
                } else {
                    MANAGE_CHANNELS
                },
            )?;
            self.messages.remove(channel);
        }

        self.channels.remove(channel);
        self.order.retain(|known| known != channel);
        self.emit(
            if is_thread(found) {
                "THREAD_DELETE"
            } else {
                "CHANNEL_DELETE"
            },
            found.clone(),
        );

        Ok(found.clone())
    }

    fn own_route(&mut self, call: &Call<'_>, rest: &[&str]) -> Option<Answer> {
        match (call.method, rest) {
            ("GET", []) => {
                let mut own = self.users[&self.me].clone();
                own["locale"] = json!(LOCALE);
                own["mfa_enabled"] = json!(false);

                Some(Ok(own))
            }
            ("PATCH", []) => Some(self.edit_self(call.body)),
            ("GET", ["guilds"]) => Some(Ok(self.own_guilds())),
            ("GET", ["scheduled-events"]) => Some(Ok(self.my_events())),
            ("DELETE", ["guilds", guild]) => Some(self.leave(guild)),
            ("PATCH", ["guilds", guild, "settings"]) => {
                Some(Ok(self.edit_guild_settings(guild, call.body)))
            }
            ("PATCH", ["guilds", "settings"]) => {
                for (guild, changes) in call.body["guilds"].as_object().into_iter().flatten() {
                    self.edit_guild_settings(guild, changes);
                }

                Some(Ok(json!([])))
            }
            ("GET", ["settings-proto", kind]) => {
                let stored = self.settings.get(&ids::number(kind))?;

                Some(Ok(json!({ "settings": stored })))
            }
            ("PATCH", ["settings-proto", kind]) => Some(self.edit_settings(kind, call.body)),
            ("GET", ["channels"]) => {
                Some(Ok(self.private_channels().into_iter().cloned().collect()))
            }
            ("POST", ["channels"]) => Some(self.open_private(call.body)),
            ("GET", ["relationships"]) => Some(Ok(self.own_relationships())),
            ("POST", ["relationships"]) => Some(self.request_friend(call.body)),
            ("PUT", ["relationships", user]) => Some(self.relate(user, call.body)),
            ("DELETE", ["relationships", user]) => {
                self.set_relationship(user, None);
                Some(Ok(Value::Null))
            }
            ("PUT" | "DELETE", ["relationships", user, "ignore"]) => {
                Some(self.ignore(user, call.method == "PUT"))
            }
            ("GET", ["notes", user]) => Some(self.note(user)),
            ("PUT", ["notes", user]) => Some(self.write_note(user, call.body)),
            ("GET", ["mentions"]) => Some(Ok(self.own_mentions(call.limit()))),
            ("GET", ["connections"]) => Some(Ok(json!([]))),
            ("PATCH", ["profile"]) => Some(Ok(call.body.clone())),
            _ => None,
        }
    }

    fn edit_self(&mut self, body: &Value) -> Answer {
        limits::profile(body)?;
        let me = self.me.clone();

        if let Some(user) = self.users.get_mut(&me) {
            for name in ["global_name", "bio", "accent_color", "banner", "avatar"] {
                if let Some(value) = body.get(name) {
                    user[name] = value.clone();
                }
            }
        }

        let user = self.users[&me].clone();
        self.emit("USER_UPDATE", user.clone());

        Ok(user)
    }

    fn own_guilds(&self) -> Value {
        self.guilds
            .iter()
            .map(|(id, guild)| {
                json!({
                    "id": id,
                    "name": guild.properties["name"],
                    "icon": guild.properties["icon"],
                    "banner": guild.properties["banner"],
                    "owner": guild.properties["owner_id"] == self.me.as_str(),
                    "permissions": self.guild_permissions(&self.me, id).to_string(),
                    "features": guild.properties["features"],
                })
            })
            .collect()
    }

    fn leave(&mut self, guild: &str) -> Answer {
        if self.forget_guild(guild) {
            Ok(Value::Null)
        } else {
            Err(unknown(10004, "Guild"))
        }
    }

    pub(crate) fn forget_guild(&mut self, guild: &str) -> bool {
        if self.guilds.remove(guild).is_none() {
            return false;
        }

        let gone: Vec<String> = self
            .channels
            .iter()
            .filter(|(_, channel)| channel["guild_id"] == guild)
            .map(|(id, _)| id.clone())
            .collect();

        for channel in gone {
            self.channels.remove(&channel);
            self.messages.remove(&channel);
            self.order.retain(|known| *known != channel);
        }

        self.emit("GUILD_DELETE", json!({ "id": guild }));

        true
    }

    fn edit_guild_settings(&mut self, guild: &str, changes: &Value) -> Value {
        let own = (guild != "@me").then_some(guild);
        let settings = self
            .guild_settings
            .entry(guild.to_owned())
            .or_insert_with(|| {
                json!({
                    "guild_id": own,
                    "muted": false,
                    "mute_config": null,
                    "suppress_everyone": false,
                    "suppress_roles": false,
                    "message_notifications": 3,
                    "mobile_push": true,
                    "hide_muted_channels": false,
                    "channel_overrides": [],
                    "flags": 0,
                    "version": 1,
                })
            });

        for (name, value) in changes.as_object().into_iter().flatten() {
            match (name.as_str(), value.as_object()) {
                ("channel_overrides", Some(overrides)) => {
                    let mut known: Vec<Value> = settings["channel_overrides"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();

                    for (channel, change) in overrides {
                        known.retain(|entry| entry["channel_id"] != channel.as_str());
                        let mut entry = change.clone();
                        entry["channel_id"] = json!(channel);
                        known.push(entry);
                    }

                    settings["channel_overrides"] = json!(known);
                }
                _ => settings[name] = value.clone(),
            }
        }

        let settings = settings.clone();
        self.emit("USER_GUILD_SETTINGS_UPDATE", settings.clone());

        settings
    }

    fn edit_settings(&mut self, kind: &str, body: &Value) -> Answer {
        let kind = ids::number(kind);
        let patch = text(body, "settings");
        let stored = self.settings.get(&kind).cloned().unwrap_or_default();

        let Some(merged) = settings::merged(&stored, patch) else {
            return Err(invalid(
                "settings",
                "INVALID_PROTO",
                "Invalid settings protobuf",
            ));
        };

        self.settings.insert(kind, merged.clone());
        self.emit(
            "USER_SETTINGS_PROTO_UPDATE",
            json!({ "settings": { "type": kind, "proto": patch }, "partial": true }),
        );

        Ok(json!({ "settings": merged }))
    }

    pub fn direct_with(&self, person: &str) -> Option<&str> {
        self.private_channels()
            .into_iter()
            .find(|channel| {
                channel["recipient_ids"]
                    .as_array()
                    .is_some_and(|own| own.len() == 1 && own[0] == person)
            })
            .map(|channel| text(channel, "id"))
    }

    pub fn private_channel(&mut self, people: &[String]) -> Value {
        if let [person] = people
            && let Some(known) = self.direct_with(person)
        {
            return self.channels[known].clone();
        }

        let id = self.fresh_id();
        let recipients: Vec<&Value> = people
            .iter()
            .filter_map(|person| self.users.get(person))
            .collect();
        let channel = json!({
            "id": id,
            "type": if people.len() > 1 { GROUP_DM } else { DM },
            "recipient_ids": people,
            "recipients": recipients,
            "last_message_id": null,
            "name": null,
            "icon": null,
            "flags": 0,
            "is_spam": false,
        });
        self.channels.insert(id, channel.clone());
        self.emit("CHANNEL_CREATE", channel.clone());

        channel
    }

    fn open_private(&mut self, body: &Value) -> Answer {
        let people: Vec<String> = body["recipients"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(body.get("recipient_id"))
            .filter_map(|person| person.as_str().map(str::to_owned))
            .collect();

        if people.iter().any(|person| !self.users.contains_key(person)) {
            return Err(unknown(10013, "User"));
        }

        Ok(self.private_channel(&people))
    }

    fn own_relationships(&self) -> Value {
        self.relationships
            .iter()
            .map(|(user, relationship)| {
                let mut entry = relationship.clone();
                entry["user"] = self.users.get(user).cloned().unwrap_or(Value::Null);

                entry
            })
            .collect()
    }

    fn request_friend(&mut self, body: &Value) -> Answer {
        let wanted = body["username"].as_str().unwrap_or_default();
        let found = self
            .users
            .iter()
            .find(|(id, user)| {
                **id != self.me && text(user, "username").eq_ignore_ascii_case(wanted)
            })
            .map(|(id, _)| id.clone());

        match found {
            Some(user) => self.relate(&user, body),
            None => Err(refuse(400, 80004, "No users with DiscordTag exist")),
        }
    }

    fn relate(&mut self, user: &str, body: &Value) -> Answer {
        if !self.users.contains_key(user) {
            return Err(unknown(10013, "User"));
        }

        let kind = match body["type"].as_i64() {
            Some(BLOCKED) => BLOCKED,
            _ if self.relationship(user) == 3 => FRIEND,
            _ => 4,
        };

        self.set_relationship(user, Some(kind));

        Ok(Value::Null)
    }

    fn ignore(&mut self, user: &str, on: bool) -> Answer {
        if !self.users.contains_key(user) {
            return Err(unknown(10013, "User"));
        }

        self.set_ignored(user, on);

        Ok(Value::Null)
    }

    fn note(&self, user: &str) -> Answer {
        self.notes
            .get(user)
            .map(|note| json!({ "user_id": self.me, "note_user_id": user, "note": note }))
            .ok_or_else(|| unknown(10013, "User"))
    }

    fn write_note(&mut self, user: &str, body: &Value) -> Answer {
        limits::note(body)?;
        let note = text(body, "note").to_owned();
        self.notes.insert(user.to_owned(), note.clone());
        self.emit("USER_NOTE_UPDATE", json!({ "id": user, "note": note }));

        Ok(Value::Null)
    }

    fn own_mentions(&self, limit: usize) -> Value {
        let mut found: Vec<&Value> = self
            .messages
            .values()
            .flat_map(|messages| messages.values())
            .filter(|message| self.mentions_me(message))
            .collect();
        found.sort_by_key(|message| std::cmp::Reverse(ids::number(text(message, "id"))));

        found.into_iter().take(limit).map(public).collect()
    }

    fn user_route(&self, call: &Call<'_>, user: &str, rest: &[&str]) -> Option<Answer> {
        let Some(found) = self.users.get(user) else {
            return Some(Err(unknown(10013, "User")));
        };

        match (call.method, rest) {
            ("GET", []) => Some(Ok(found.clone())),
            ("GET", ["profile"]) => Some(Ok(self.profile(found, user, call.query("guild_id")))),
            _ => None,
        }
    }

    fn profile(&self, found: &Value, user: &str, guild: Option<&str>) -> Value {
        let mutual: Vec<Value> = self
            .guilds
            .iter()
            .filter(|(_, guild)| guild.members.contains_key(user))
            .map(|(id, guild)| json!({ "id": id, "nick": guild.members[user]["nick"] }))
            .collect();
        let mut full = found.clone();
        full["bio"] = json!(text(found, "bio"));
        let mut profile = json!({
            "user": full,
            "connected_accounts": [],
            "premium_type": found["premium_type"],
            "premium_since": null,
            "premium_guild_since": null,
            "profile_themes_experiment_bucket": -1,
            "user_profile": {
                "bio": text(found, "bio"),
                "accent_color": found["accent_color"],
                "pronouns": text(found, "pronouns"),
                "theme_colors": null,
            },
            "badges": [],
            "guild_badges": [],
            "mutual_guilds": mutual,
            "mutual_friends": [],
            "mutual_friends_count": 0,
            "legacy_username": null,
        });

        if let Some(guild) = guild
            && self
                .guilds
                .get(guild)
                .is_some_and(|guild| guild.members.contains_key(user))
        {
            profile["guild_member"] = self.member(guild, user);
            profile["guild_member_profile"] =
                json!({ "guild_id": guild, "pronouns": "", "bio": "" });
        }

        profile
    }

    fn guild_route(&mut self, call: &Call<'_>, guild: &str, rest: &[&str]) -> Option<Answer> {
        if !self.guilds.contains_key(guild) {
            return Some(Err(unknown(10004, "Guild")));
        }

        let found = &self.guilds[guild];

        match (call.method, rest) {
            ("GET", []) => {
                let mut answer = found.described();
                answer["approximate_member_count"] = json!(found.member_count);
                answer["approximate_presence_count"] = json!(found.online);

                Some(Ok(answer))
            }
            ("GET", ["channels"]) => Some(Ok(self
                .channels
                .values()
                .filter(|channel| {
                    channel["guild_id"] == guild && !is_thread(channel) && self.sees(channel)
                })
                .cloned()
                .collect())),
            ("GET", ["roles"]) => Some(Ok(found.roles.values().cloned().collect())),
            ("GET", ["members", "search"]) => {
                let wanted = call.query("query").unwrap_or_default().to_lowercase();

                Some(Ok(found
                    .members
                    .keys()
                    .map(|user| self.member(guild, user))
                    .filter(|member| {
                        ["username", "global_name"].iter().any(|name| {
                            text(&member["user"], name)
                                .to_lowercase()
                                .starts_with(&wanted)
                        }) || text(member, "nick").to_lowercase().starts_with(&wanted)
                    })
                    .take(call.limit())
                    .collect()))
            }
            ("GET", ["members", "@me"]) => Some(Ok(self.member(guild, &self.me))),
            ("GET", ["members", user]) => Some(self.known_member(guild, user)),
            ("PATCH", ["members", user]) => Some(self.edit_member(guild, user, call.body)),
            ("DELETE", ["members", user]) => Some(self.remove_member(guild, user)),
            ("PUT", ["bans", user]) => Some(self.ban(guild, user)),
            ("PUT" | "DELETE", ["members", user, "roles", role]) => {
                Some(self.give_role(guild, user, role, call.method == "PUT"))
            }
            _ => self.server_route(call, guild, rest),
        }
    }

    fn known_member(&self, guild: &str, user: &str) -> Answer {
        match self.member(guild, user) {
            Value::Null => Err(unknown(10007, "Member")),
            member => Ok(member),
        }
    }

    pub(crate) fn allowed_in(&self, guild: &str, needed: u64) -> Result<(), Refusal> {
        if self.guild_permissions(&self.me, guild) & needed == needed {
            Ok(())
        } else {
            Err(missing_permissions())
        }
    }

    fn edit_member(&mut self, guild: &str, user: &str, body: &Value) -> Answer {
        let own = user == "@me" || user == self.me;

        let user = if own {
            self.me.clone()
        } else {
            user.to_owned()
        };

        self.known_member(guild, &user)?;

        for name in body.as_object().into_iter().flatten().map(|(name, _)| name) {
            self.allowed_in(
                guild,
                match name.as_str() {
                    "nick" if own => CHANGE_NICKNAME,
                    "nick" => MANAGE_NICKNAMES,
                    "roles" => MANAGE_ROLES,
                    "communication_disabled_until" => MODERATE_MEMBERS,
                    _ => 0,
                },
            )?;
        }

        self.may_change_member(guild, &user, own, body)?;

        if let Some(member) = self
            .guilds
            .get_mut(guild)
            .and_then(|guild| guild.members.get_mut(&user))
        {
            for (name, value) in body.as_object().into_iter().flatten() {
                member[name] = value.clone();
            }
        }

        Ok(self.member_changed(guild, &user))
    }

    fn may_change_member(
        &self,
        guild: &str,
        user: &str,
        own: bool,
        body: &Value,
    ) -> Result<(), Refusal> {
        if let Some(until) = body.get("communication_disabled_until") {
            self.may_time_out(guild, user)?;
            self.fits_timeout(until)?;
        }

        if let Some(roles) = body.get("roles") {
            self.may_wear(guild, user, roles)?;
        }

        if body.get("nick").is_some() && !own {
            self.outranks(guild, user)?;
        }

        limits::nickname(body)
    }

    pub(crate) fn member_changed(&mut self, guild: &str, user: &str) -> Value {
        let mut member = self.member(guild, user);
        let answer = member.clone();
        member["guild_id"] = json!(guild);
        self.emit("GUILD_MEMBER_UPDATE", member);

        answer
    }

    fn give_role(&mut self, guild: &str, user: &str, role: &str, on: bool) -> Answer {
        self.allowed_in(guild, MANAGE_ROLES)?;
        self.known_member(guild, user)?;

        self.may_hand_out(guild, role)?;

        if let Some(roles) = self
            .guilds
            .get_mut(guild)
            .and_then(|guild| guild.members.get_mut(user))
            .and_then(|member| member["roles"].as_array_mut())
        {
            roles.retain(|known| known != role);

            if on {
                roles.push(json!(role));
            }
        }

        self.member_changed(guild, user);

        Ok(Value::Null)
    }

    fn remove_member(&mut self, guild: &str, user: &str) -> Answer {
        self.allowed_in(guild, KICK_MEMBERS)?;
        self.known_member(guild, user)?;
        self.outranks(guild, user)?;
        self.part(guild, user);

        Ok(Value::Null)
    }

    fn ban(&mut self, guild: &str, user: &str) -> Answer {
        self.allowed_in(guild, BAN_MEMBERS)?;

        if self.guilds[guild].members.contains_key(user) {
            self.outranks(guild, user)?;
        }

        self.act(user, guild, "", Act::Ban)
            .map_err(|_| unknown(10013, "User"))?;

        Ok(Value::Null)
    }

    pub fn find_sticker(&self, id: &str) -> Option<&Value> {
        self.guilds
            .values()
            .flat_map(|guild| &guild.stickers)
            .chain(&self.standard_stickers)
            .find(|sticker| sticker["id"] == id)
    }

    fn sticker(&self, id: &str) -> Answer {
        self.find_sticker(id)
            .cloned()
            .ok_or_else(|| unknown(10060, "Sticker"))
    }

    fn emoji_source(&self, id: &str) -> Answer {
        self.guilds
            .iter()
            .find(|(_, guild)| guild.emojis.iter().any(|emoji| emoji["id"] == id))
            .map(|(guild_id, guild)| {
                json!({ "type": "GUILD", "guild": { "id": guild_id, "name": guild.properties["name"], "icon": guild.properties["icon"] } })
            })
            .ok_or_else(|| unknown(10014, "Emoji"))
    }

    fn acknowledge_all(&mut self, call: &Call<'_>) -> Answer {
        for state in call.body["read_states"].as_array().into_iter().flatten() {
            let channel = text(state, "channel_id").to_owned();
            let message = text(state, "message_id").to_owned();

            if self.channels.contains_key(&channel) {
                self.acknowledge(&channel, &message);
            }
        }

        Ok(Value::Null)
    }
}
