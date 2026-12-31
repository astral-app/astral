use std::collections::BTreeMap;

use astral_base::interactions::EPHEMERAL;
use serde_json::{Value, json};

use crate::client::Row;
use crate::ids;
use crate::rest::public;
use crate::state::{World, text};

/// What only a person's opened profile tells the app.
const OF_THE_PROFILE: [&str; 4] = ["banner", "accent_color", "bio", "pronouns"];

/// Which part of a chat the app asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub channel: String,
    pub before: Option<String>,
    pub limit: usize,
}

impl Page {
    pub fn newest(channel: &str, limit: usize) -> Page {
        Page {
            channel: channel.to_owned(),
            before: None,
            limit,
        }
    }

    pub fn route(&self) -> String {
        let route = format!("/channels/{}/messages?limit={}", self.channel, self.limit);

        self.before
            .as_ref()
            .map_or(route.clone(), |before| format!("{route}&before={before}"))
    }
}

fn number_of(message: &Value) -> u64 {
    ids::number(text(message, "id"))
}

impl World {
    /// What the app knows once it is connected: everything but messages and what profiles tell.
    pub fn as_ready(&self) -> World {
        let mut ready = self.as_told();
        ready.messages.clear();
        ready.typing.clear();
        ready.loaded = Some(BTreeMap::new());
        let me = ready.me.clone();

        for (id, user) in ready.users.iter_mut().filter(|(id, _)| **id != me) {
            if let Some(face) = ready.faces.get_mut(id) {
                if user["banner"].is_string() {
                    face.banner = None;
                }

                if user["accent_color"].is_u64() {
                    face.accent = None;
                }
            }

            for name in OF_THE_PROFILE {
                if let Some(known) = user.get_mut(name) {
                    *known = Value::Null;
                }
            }
        }

        ready
    }

    /// The oldest message of a chat the app has loaded, or nothing before it loaded any. It is 0 when there are none before it.
    pub fn oldest_loaded(&self, channel: &str) -> Option<u64> {
        self.loaded
            .as_ref()
            .map_or(Some(0), |loaded| loaded.get(channel).copied())
    }

    /// Takes a page of a chat, and forgets the messages in its range that it no longer has.
    pub fn receive_page(&mut self, page: &Page, messages: &[Value]) -> Vec<Row> {
        let is_whole = messages.len() < page.limit;

        let oldest = if is_whole {
            0
        } else {
            messages.iter().map(number_of).min().unwrap_or_default()
        };

        let newest = page
            .before
            .as_ref()
            .map_or(u64::MAX, |before| ids::number(before).saturating_sub(1));
        let gone: Vec<String> = self
            .messages
            .get(&page.channel)
            .into_iter()
            .flat_map(|known| known.range(oldest..=newest.max(oldest)))
            .filter(|(id, message)| {
                message["unsent"].is_null()
                    && message["flags"].as_u64().unwrap_or_default() & EPHEMERAL == 0
                    && !messages.iter().any(|kept| number_of(kept) == **id)
            })
            .map(|(_, message)| text(message, "id").to_owned())
            .collect();

        if let Some(loaded) = &mut self.loaded {
            loaded.insert(page.channel.clone(), oldest);
        }

        let mut rows = self.receive_deletes(&page.channel, &gone);
        rows.extend(self.learn(messages));

        rows
    }

    /// Shows what the app knows of a chat whose messages it was refused.
    pub fn give_up_loading(&mut self, channel: &str) {
        self.touch();

        if let Some(loaded) = &mut self.loaded {
            loaded.entry(channel.to_owned()).or_insert(0);
        }
    }

    /// Takes messages the app was told of outside their chat, such as the pinned ones.
    pub fn learn(&mut self, messages: &[Value]) -> Vec<Row> {
        self.touch();

        messages
            .iter()
            .map(|message| {
                let channel = text(message, "channel_id");
                let mut told = message.clone();
                let chat = self.messages.entry(channel.to_owned()).or_default();

                if let Some(fields) = told.as_object_mut() {
                    fields.remove("hit");
                }

                if told["reactions"].is_null()
                    && let Some(known) = chat.get(&number_of(message))
                {
                    told["reactions"] = known["reactions"].clone();
                }

                chat.insert(number_of(message), told);

                self.message_row(channel, text(message, "id"))
            })
            .collect()
    }

    /// Takes what the profile of a person tells.
    pub fn receive_profile(&mut self, person: &str, profile: &Value) {
        self.touch();

        let Some(user) = self.users.get_mut(person) else {
            return;
        };

        for name in OF_THE_PROFILE {
            let told = profile["user_profile"]
                .get(name)
                .or_else(|| profile["user"].get(name));

            if let Some(told) = told {
                user[name] = told.clone();
            }
        }
    }

    /// The newest message of each of the given chats.
    pub(crate) fn preloaded(&self, body: &Value) -> Value {
        body["channel_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|channel| {
                self.require(channel, crate::permissions::READ_HISTORY)
                    .is_ok()
            })
            .filter_map(|channel| self.messages.get(channel)?.values().next_back())
            .map(|message| {
                let mut preloaded = public(message);

                if let Some(fields) = preloaded.as_object_mut() {
                    fields.remove("reactions");
                }

                preloaded
            })
            .collect()
    }

    /// The first message of each of the given posts of a forum.
    pub(crate) fn post_data(&self, body: &Value) -> Value {
        let posts: serde_json::Map<String, Value> = body["thread_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|post| {
                let thread = self.channels.get(post)?;
                let owner = self.member(text(thread, "guild_id"), text(thread, "owner_id"));
                let first = self.message(post, post).map(public);

                Some((
                    post.to_owned(),
                    json!({ "first_message": first, "owner": owner }),
                ))
            })
            .collect();

        json!({ "threads": posts })
    }
}
