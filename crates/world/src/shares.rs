use serde::Deserialize;
use serde_json::{Value, json};

use crate::contents::{self, VOICE_MESSAGE};
use crate::mirrored::{BOOSTED, JOINED, PIN_NOTICE};
use crate::rest::public;
use crate::state::{World, text};

const SAMPLES: &str = include_str!("shares.toml");

/// What someone else sends besides plain text.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Picture,
    Album,
    Spoiler,
    Video,
    Voice,
    Sticker,
    Poll,
    File,
    Link,
    Forward,
    Joined,
    Boosted,
    Pinned,
}

impl Part {
    pub const MEDIA: [Part; 8] = [
        Part::Picture,
        Part::Video,
        Part::Voice,
        Part::Sticker,
        Part::Poll,
        Part::File,
        Part::Link,
        Part::Forward,
    ];

    fn samples(self) -> &'static [&'static str] {
        match self {
            Part::Picture | Part::Spoiler => &["picture"],
            Part::Album => &["picture", "picture", "video", "picture"],
            Part::Video => &["video"],
            Part::Voice => &["voice"],
            Part::File => &["file"],
            _ => &[],
        }
    }

    pub(crate) fn attaches(self) -> bool {
        !self.samples().is_empty()
    }

    pub(crate) fn takes_words(self) -> bool {
        matches!(
            self,
            Part::Picture | Part::Album | Part::Spoiler | Part::Video | Part::File | Part::Link
        )
    }
}

fn samples() -> Value {
    toml::from_str(SAMPLES).unwrap_or_default()
}

impl World {
    pub(crate) fn share(
        &mut self,
        user: &str,
        channel: &str,
        part: Part,
        content: &str,
        reply: &str,
    ) -> Result<Value, String> {
        let words = if part.takes_words() { content } else { "" };

        match part {
            Part::Link => return Ok(self.share_link(user, channel, words, reply)),
            Part::Pinned => return self.pin_newest(user, channel),
            _ => {}
        }

        let mut message = self.compose_as(user, channel, words, reply);

        match part {
            Part::Sticker => message["sticker_items"] = json!([self.next_sticker()?]),
            Part::Poll => {
                let mut poll = samples()["poll"].clone();

                if !content.trim().is_empty() {
                    poll["question"]["text"] = json!(content);
                }

                message["poll"] = contents::poll(&poll, self.now_ms);
            }
            Part::Forward => self.forward_into(&mut message, channel)?,
            Part::Joined => message["type"] = json!(JOINED),
            Part::Boosted => message["type"] = json!(BOOSTED),
            Part::Voice => message["flags"] = json!(VOICE_MESSAGE),
            _ => {}
        }

        if part.attaches() {
            message["attachments"] = self.sample_attachments(channel, part);
        }

        Ok(public(&self.post(message)))
    }

    fn sample_attachments(&self, channel: &str, part: Part) -> Value {
        let files = &samples()["files"];

        part.samples()
            .iter()
            .enumerate()
            .map(|(place, sample)| {
                let mut stored = self.stored_attachment(channel, place, &files[*sample]);

                if part == Part::Spoiler {
                    stored["is_spoiler"] = json!(true);
                }

                stored
            })
            .collect()
    }

    fn share_link(&mut self, user: &str, channel: &str, content: &str, reply: &str) -> Value {
        let link = samples()["link"].clone();
        let url = text(&link, "url");

        let words = if content.contains(url) || content.trim().is_empty() {
            url.to_owned()
        } else {
            format!("{content} {url}")
        };

        let message = self.compose_as(user, channel, &words, reply);
        let sent = self.post(message);

        self.edit_message(channel, text(&sent, "id"), &json!({ "embeds": [link] }))
            .unwrap_or(sent)
    }

    fn next_sticker(&self) -> Result<Value, String> {
        let sent = self
            .messages
            .values()
            .flat_map(|messages| messages.values())
            .filter(|message| message["sticker_items"][0].is_object())
            .count();
        let known: Vec<&Value> = self
            .guilds
            .values()
            .flat_map(|guild| &guild.stickers)
            .chain(&self.standard_stickers)
            .collect();
        let sticker = known
            .get(sent % known.len().max(1))
            .ok_or("This Discord has no stickers")?;

        Ok(json!({
            "id": sticker["id"], "name": sticker["name"], "format_type": sticker["format_type"],
        }))
    }

    fn forward_into(&self, message: &mut Value, channel: &str) -> Result<(), String> {
        let is_own_words = |candidate: &&Value| {
            candidate["message_snapshots"].is_null()
                && (!text(candidate, "content").is_empty()
                    || candidate["attachments"][0].is_object())
        };

        let guild = self.guild_of(channel);
        let elsewhere = self
            .messages
            .iter()
            .filter(|(id, _)| id.as_str() != channel && self.guild_of(id) == guild)
            .find_map(|(_, messages)| messages.values().rev().find(is_own_words));
        let original = elsewhere
            .or_else(|| {
                self.messages
                    .get(channel)?
                    .values()
                    .rev()
                    .find(is_own_words)
            })
            .map(public)
            .ok_or("There is no message to forward")?;

        message["message_reference"] = json!({
            "type": 1,
            "channel_id": original["channel_id"],
            "message_id": original["id"],
            "guild_id": guild,
        });
        message["message_snapshots"] = json!([{ "message": original }]);

        Ok(())
    }

    fn pin_newest(&mut self, user: &str, channel: &str) -> Result<Value, String> {
        let newest = self
            .messages
            .get(channel)
            .and_then(|messages| {
                messages
                    .values()
                    .rev()
                    .find(|message| message["pinned"] != true && message["type"] != PIN_NOTICE)
            })
            .map(|message| text(message, "id").to_owned())
            .ok_or("There is no message to pin")?;

        self.pin_as(user, channel, &newest, true)
            .map(|notice| public(&notice))
            .ok_or_else(|| "There is no message to pin".to_owned())
    }
}
