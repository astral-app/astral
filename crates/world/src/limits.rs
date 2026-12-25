use serde_json::Value;

use crate::ids;
use crate::permissions::{ADMINISTRATOR, READ_HISTORY, VIEW_CHANNEL};
use crate::rest::{Refusal, invalid, refuse};
use crate::state::{FORUM, MEDIA, World, text};

const CONTENT: usize = 2000;
const NITRO_CONTENT: usize = 4000;
const NITRO_CLASSIC: u64 = 1;
const NITRO: u64 = 2;
const NITRO_BASIC: u64 = 3;
const MEBIBYTE: u64 = 1024 * 1024;
const UPLOAD: u64 = 20 * MEBIBYTE;
const BOOSTED_UPLOAD: u64 = 50 * MEBIBYTE;
const TOP_BOOSTED_UPLOAD: u64 = 100 * MEBIBYTE;
const NITRO_UPLOAD: u64 = 500 * MEBIBYTE;
const ATTACHMENTS: usize = 10;
const STICKERS: usize = 3;
const NAME: usize = 100;
const NICKNAME: usize = 32;
const NOTE: usize = 256;
const BIO: usize = 190;
const TOPIC: usize = 1024;
const POST_GUIDELINES: usize = 4096;
const SLOWEST_SECONDS: i64 = 21_600;
const FEWEST_DELETED: usize = 2;
const MOST_DELETED: usize = 100;
const DAY_MS: i64 = 86_400_000;
const DELETABLE_MS: i64 = 14 * DAY_MS;
const LONGEST_TIMEOUT_MS: i64 = 28 * DAY_MS;
const LEFT_IN_TIMEOUT: u64 = VIEW_CHANNEL | READ_HISTORY;

fn is_for_bots(method: &str, path: &[&str]) -> bool {
    match (method, path) {
        ("GET", ["channels", _, "messages", id]) => !["pins", "search"].contains(id),
        (
            "GET",
            ["channels" | "guilds", _, "threads", "active"]
            | ["channels", _, "thread-members"]
            | ["channels", _, "thread-members", _]
            | ["guilds", _, "members"]
            | ["guilds", _, "members", "search"],
        )
        | ("POST", ["channels", _, "messages", "bulk-delete"]) => true,
        ("PUT", ["guilds", _, "members", user]) => *user != "@me",
        _ => false,
    }
}

pub(crate) fn at_most(body: &Value, field: &str, most: usize) -> Result<(), Refusal> {
    if text(body, field).chars().count() <= most {
        return Ok(());
    }

    Err(invalid(
        field,
        "BASE_TYPE_MAX_LENGTH",
        &format!("Must be {most} or fewer in length."),
    ))
}

fn between(body: &Value, field: &str, least: usize, most: usize) -> Result<(), Refusal> {
    let Some(value) = body[field].as_str() else {
        return Ok(());
    };

    if (least..=most).contains(&value.trim().chars().count()) {
        return Ok(());
    }

    Err(invalid(
        field,
        "BASE_TYPE_BAD_LENGTH",
        &format!("Must be between {least} and {most} in length."),
    ))
}

pub(crate) fn at_most_items(body: &Value, field: &str, most: usize) -> Result<(), Refusal> {
    if body[field].as_array().map_or(0, Vec::len) <= most {
        return Ok(());
    }

    Err(invalid(
        field,
        "BASE_TYPE_MAX_LENGTH",
        &format!("Must be {most} or fewer in length."),
    ))
}

pub(crate) fn server(body: &Value) -> Result<(), Refusal> {
    between(body, "name", 2, NAME)
}

pub(crate) fn channel(body: &Value, kind: &Value) -> Result<(), Refusal> {
    between(body, "name", 1, NAME)?;
    let has_guidelines = [FORUM, MEDIA].contains(&kind.as_u64().unwrap_or_default());
    at_most(
        body,
        "topic",
        if has_guidelines {
            POST_GUIDELINES
        } else {
            TOPIC
        },
    )?;

    if body["rate_limit_per_user"].as_i64().unwrap_or_default() > SLOWEST_SECONDS {
        return Err(invalid(
            "rate_limit_per_user",
            "NUMBER_TYPE_MAX",
            &format!("int value should be less than or equal to {SLOWEST_SECONDS}."),
        ));
    }

    Ok(())
}

pub(crate) fn role(body: &Value) -> Result<(), Refusal> {
    at_most(body, "name", NAME)
}

pub(crate) fn nickname(body: &Value) -> Result<(), Refusal> {
    at_most(body, "nick", NICKNAME)
}

pub(crate) fn note(body: &Value) -> Result<(), Refusal> {
    if text(body, "note").chars().count() > NOTE {
        return Err(refuse(400, 50015, "Note was too long"));
    }

    Ok(())
}

pub(crate) fn profile(body: &Value) -> Result<(), Refusal> {
    at_most(body, "global_name", NICKNAME)?;
    at_most(body, "bio", BIO)
}

impl World {
    fn premium(&self) -> u64 {
        self.users[&self.me]["premium_type"]
            .as_u64()
            .unwrap_or_default()
    }

    pub(crate) fn fits_message(&self, body: &Value) -> Result<(), Refusal> {
        let longest = if self.premium() == NITRO {
            NITRO_CONTENT
        } else {
            CONTENT
        };

        at_most(body, "content", longest)?;
        at_most_items(body, "attachments", ATTACHMENTS)?;
        at_most_items(body, "sticker_ids", STICKERS)
    }

    fn largest_upload(&self, channel: &str) -> u64 {
        let own = match self.premium() {
            NITRO => NITRO_UPLOAD,
            NITRO_CLASSIC | NITRO_BASIC => BOOSTED_UPLOAD,
            _ => UPLOAD,
        };

        let boosts = self
            .guild_of(channel)
            .and_then(|guild| self.guilds.get(&guild)?.properties["premium_tier"].as_u64());

        let shared = match boosts {
            Some(2) => BOOSTED_UPLOAD,
            Some(3) => TOP_BOOSTED_UPLOAD,
            _ => UPLOAD,
        };

        own.max(shared)
    }

    pub(crate) fn fits_uploads(&self, channel: &str, files: &Value) -> Result<(), Refusal> {
        let largest = self.largest_upload(channel);
        let is_too_large = files
            .as_array()
            .into_iter()
            .flatten()
            .any(|file| file["file_size"].as_u64().unwrap_or_default() > largest);

        if is_too_large {
            Err(refuse(413, 40005, "Request entity too large"))
        } else {
            Ok(())
        }
    }

    pub(crate) fn may_use(&self, method: &str, path: &[&str]) -> Result<(), Refusal> {
        if is_for_bots(method, path) && self.users[&self.me]["bot"] != true {
            Err(refuse(403, 20002, "Only bots can use this endpoint"))
        } else {
            Ok(())
        }
    }

    pub(crate) fn may_delete_together(&self, chosen: &[String]) -> Result<(), Refusal> {
        if !(FEWEST_DELETED..=MOST_DELETED).contains(&chosen.len()) {
            return Err(refuse(
                400,
                50016,
                "Provided too few or too many messages to delete. Must provide at least 2 and fewer than 100 messages to delete",
            ));
        }

        let is_repeated = chosen
            .iter()
            .enumerate()
            .any(|(index, id)| chosen[..index].contains(id));

        if is_repeated {
            return Err(invalid(
                "messages",
                "SET_TYPE_ALREADY_CONTAINS_VALUE",
                "The set already contains this value",
            ));
        }

        if chosen
            .iter()
            .any(|id| self.now_ms - ids::created_at(id) > DELETABLE_MS)
        {
            return Err(refuse(
                400,
                50034,
                "A message provided was too old to bulk delete",
            ));
        }

        Ok(())
    }

    pub(crate) fn fits_timeout(&self, until: &Value) -> Result<(), Refusal> {
        let is_too_long = until
            .as_str()
            .is_some_and(|until| ids::moment(until) - self.now_ms > LONGEST_TIMEOUT_MS);

        if is_too_long {
            return Err(invalid(
                "communication_disabled_until",
                "DATE_TIME_TYPE_MAX",
                &format!(
                    "Must be before {}.",
                    ids::timestamp(self.now_ms + LONGEST_TIMEOUT_MS)
                ),
            ));
        }

        Ok(())
    }

    fn is_timed_out(&self, guild: &str, user: &str) -> bool {
        self.guilds
            .get(guild)
            .and_then(|found| {
                found.members.get(user)?["communication_disabled_until"]
                    .as_str()
                    .map(ids::moment)
            })
            .is_some_and(|until| until > self.now_ms)
    }

    pub(crate) fn within_timeout(&self, guild: &str, user: &str, base: u64, granted: u64) -> u64 {
        if base & ADMINISTRATOR == 0 && self.is_timed_out(guild, user) {
            granted & LEFT_IN_TIMEOUT
        } else {
            granted
        }
    }
}
