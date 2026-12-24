use serde_json::{Map, Value, json};

use crate::ids;
use crate::limits::{at_most, at_most_items};
use crate::permissions::{SEND_POLLS, SEND_VOICE_MESSAGES};
use crate::rest::{Refusal, invalid, refuse};
use crate::state::{World, mentioned, text};

pub(crate) const VOICE_MESSAGE: u64 = 1 << 13;
const HOUR_MS: i64 = 3_600_000;
const DAY_HOURS: i64 = 24;
const LONGEST_POLL_HOURS: i64 = 32 * DAY_HOURS;
const QUESTION: usize = 300;
const ANSWER: usize = 55;
const ANSWERS: usize = 10;
const ATTACHMENT_EXTRAS: [&str; 7] = [
    "title",
    "duration_secs",
    "waveform",
    "placeholder",
    "placeholder_version",
    "is_spoiler",
    "is_remix",
];

pub(crate) fn is_voice(message: &Value) -> bool {
    message["flags"].as_u64().unwrap_or_default() & VOICE_MESSAGE != 0
}

pub(crate) fn attachment_extras(attachment: &Value) -> Map<String, Value> {
    ATTACHMENT_EXTRAS
        .iter()
        .filter_map(|name| {
            attachment
                .get(*name)
                .filter(|value| !value.is_null())
                .map(|value| ((*name).to_owned(), value.clone()))
        })
        .collect()
}

pub(crate) fn poll(asked: &Value, now_ms: i64) -> Value {
    let hours = asked["duration"].as_i64().unwrap_or(DAY_HOURS);
    let answers: Vec<Value> = asked["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .zip(1..)
        .map(|(answer, id)| json!({ "answer_id": id, "poll_media": answer["poll_media"] }))
        .collect();

    json!({
        "question": asked["question"],
        "answers": answers,
        "expiry": ids::timestamp(now_ms + hours * HOUR_MS),
        "allow_multiselect": asked["allow_multiselect"] == true,
        "layout_type": asked["layout_type"].as_u64().unwrap_or(1),
        "results": { "is_finalized": false, "answer_counts": [] },
    })
}

fn fits_poll(poll: &Value) -> Result<(), Refusal> {
    let answers = poll["answers"].as_array().map_or(0, Vec::len);
    let hours = poll["duration"].as_i64().unwrap_or(DAY_HOURS);

    if text(&poll["question"], "text").trim().is_empty() || answers == 0 {
        return Err(invalid(
            "poll",
            "BASE_TYPE_REQUIRED",
            "This field is required",
        ));
    }

    if !(1..=LONGEST_POLL_HOURS).contains(&hours) {
        return Err(invalid(
            "duration",
            "NUMBER_TYPE_RANGE",
            &format!("int value should be between 1 and {LONGEST_POLL_HOURS}."),
        ));
    }

    at_most(&poll["question"], "text", QUESTION)?;
    at_most_items(poll, "answers", ANSWERS)?;

    poll["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .try_for_each(|answer| at_most(&answer["poll_media"], "text", ANSWER))
}

fn fits_voice(body: &Value) -> Result<(), Refusal> {
    let attachments = body["attachments"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let has_more = !text(body, "content").trim().is_empty()
        || body["poll"].is_object()
        || body["sticker_ids"]
            .as_array()
            .is_some_and(|stickers| !stickers.is_empty());

    if has_more {
        return Err(refuse(
            400,
            50159,
            "Voice messages do not support additional content.",
        ));
    }

    let [recording] = attachments else {
        return Err(refuse(
            400,
            50160,
            "Voice messages must have a single audio attachment.",
        ));
    };

    if recording["duration_secs"].is_number() && recording["waveform"].is_string() {
        Ok(())
    } else {
        Err(refuse(
            400,
            50161,
            "Voice messages must have supporting metadata.",
        ))
    }
}

impl World {
    pub(crate) fn fits_parts(&self, channel: &str, body: &Value) -> Result<(), Refusal> {
        if body["poll"].is_object() {
            self.require(channel, SEND_POLLS)?;
            fits_poll(&body["poll"])?;
        }

        if is_voice(body) {
            self.require(channel, SEND_VOICE_MESSAGES)?;
            fits_voice(body)?;
        }

        Ok(())
    }

    pub(crate) fn is_bot(&self, user: &str) -> bool {
        self.users.get(user).is_some_and(|user| user["bot"] == true)
    }

    pub(crate) fn mentions_in(&self, content: &str) -> Vec<Value> {
        mentioned(content)
            .iter()
            .filter_map(|id| self.users.get(id))
            .cloned()
            .collect()
    }

    pub(crate) fn mentions_after_edit(&self, message: &Value, content: &str) -> Vec<Value> {
        let mut mentions = self.mentions_in(content);
        let answered = &message["referenced_message"]["author"];
        let was_pinged = message["mentions"]
            .as_array()
            .is_some_and(|before| before.iter().any(|person| person["id"] == answered["id"]));

        if answered.is_object() && was_pinged && !mentions.contains(answered) {
            mentions.push(answered.clone());
        }

        mentions
    }
}
