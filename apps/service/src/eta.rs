use serde_json::{Value, json};
use worker::{Method, Result, console_error};

use crate::linked_roles::{DISCORD_API, bearer, send_json};
use crate::support_scan::GUILD;

/// astral's own server, the only one the bot answers in.
pub const SERVER: &str = GUILD;
const ANSWER: &str = "no";
const WORDS: [&str; 2] = ["eta", "etas"];
const PERSON_MESSAGES: [u64; 2] = [0, 19];

fn asks(content: &str) -> bool {
    content
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .flat_map(|word| word.split(|character: char| !character.is_alphanumeric()))
        .any(|word| WORDS.contains(&word.to_lowercase().as_str()))
}

/// The channel and the answer when a gateway event is a person asking for an ETA in astral's server.
pub fn answer(event: &Value) -> Option<(String, Value)> {
    let message = &event["d"];
    let is_new = event["t"] == "MESSAGE_CREATE" && message["guild_id"] == SERVER;
    let by_person = message["author"]["bot"] != true
        && message["webhook_id"].is_null()
        && PERSON_MESSAGES.contains(&message["type"].as_u64()?);

    if !is_new || !by_person || !asks(message["content"].as_str()?) {
        return None;
    }

    let channel = message["channel_id"].as_str()?;
    let reply = json!({
        "content": ANSWER,
        "message_reference": { "message_id": message["id"], "fail_if_not_exists": true },
        "allowed_mentions": { "parse": [] },
    });

    Some((channel.to_owned(), reply))
}

async fn post(token: &str, channel: &str, reply: &Value) -> Result<Value> {
    send_json(
        &format!("{DISCORD_API}/channels/{channel}/messages"),
        Method::Post,
        bearer(token, "Bot")?,
        Some(reply.to_string()),
    )
    .await
}

/// Answers a message that asks for an ETA.
pub async fn respond(token: String, channel: String, reply: Value) {
    if let Err(error) = post(&token, &channel, &reply).await {
        console_error!("Failed to answer the ETA question in {channel}: {error}");
    }
}
