use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::permissions::VIEW_CHANNEL;
use crate::previews::without_suppressed;
use crate::state::{World, is_thread, text};

const CATEGORY: u64 = 4;
const HIDDEN_NAME: &str = "___hidden___";
const HIDDEN_FLAG: u64 = 1 << 17;
const CHANNEL_CHANGES: &[&str] = &["CHANNEL_CREATE", "CHANNEL_UPDATE"];

const RIGHTS_CHANGES: &[&str] = &[
    "CHANNEL_CREATE",
    "CHANNEL_DELETE",
    "CHANNEL_UPDATE",
    "GUILD_CREATE",
    "GUILD_MEMBER_UPDATE",
    "GUILD_ROLE_DELETE",
    "GUILD_ROLE_UPDATE",
    "GUILD_UPDATE",
    "VOICE_STATE_UPDATE",
];

const KEPT_INSIDE: &[&str] = &[
    "CHANNEL_PINS_UPDATE",
    "MESSAGE_CREATE",
    "MESSAGE_DELETE",
    "MESSAGE_DELETE_BULK",
    "MESSAGE_POLL_VOTE_ADD",
    "MESSAGE_POLL_VOTE_REMOVE",
    "MESSAGE_REACTION_ADD",
    "MESSAGE_REACTION_REMOVE",
    "MESSAGE_REACTION_REMOVE_ALL",
    "MESSAGE_REACTION_REMOVE_EMOJI",
    "MESSAGE_UPDATE",
    "STAGE_INSTANCE_CREATE",
    "STAGE_INSTANCE_DELETE",
    "STAGE_INSTANCE_UPDATE",
    "THREAD_CREATE",
    "THREAD_DELETE",
    "THREAD_UPDATE",
    "TYPING_START",
];

fn hidden(channel: &Value) -> Value {
    json!({
        "id": channel["id"],
        "type": channel["type"],
        "guild_id": channel["guild_id"],
        "name": HIDDEN_NAME,
        "position": channel["position"],
        "parent_id": channel["parent_id"],
        "topic": null,
        "last_message_id": null,
        "flags": HIDDEN_FLAG,
        "permission_overwrites": [{
            "id": channel["guild_id"], "type": 0, "allow": "0", "deny": VIEW_CHANNEL.to_string(),
        }],
    })
}

pub(crate) fn is_hidden(channel: &Value) -> bool {
    channel["flags"].as_u64().unwrap_or_default() & HIDDEN_FLAG != 0
}

impl World {
    pub(crate) fn sees(&self, channel: &Value) -> bool {
        if is_thread(channel) {
            return self
                .channels
                .get(text(channel, "parent_id"))
                .is_none_or(|parent| self.sees(parent));
        }

        let id = text(channel, "id");

        channel["guild_id"].is_null()
            || self.granted_in(&self.me, channel) & VIEW_CHANNEL != 0
            || self
                .voices
                .get(&self.me)
                .is_some_and(|state| state["channel_id"] == id)
            || (channel["type"] == CATEGORY
                && self
                    .channels
                    .values()
                    .any(|child| child["parent_id"] == id && self.sees(child)))
    }

    pub fn shown_channel_data(&self, channel: &Value) -> Value {
        if self.sees(channel) {
            channel.clone()
        } else {
            hidden(channel)
        }
    }

    pub(crate) fn keeps_quiet(&self, kind: &str, data: &Value) -> bool {
        if !KEPT_INSIDE.contains(&kind) {
            return false;
        }

        if kind.starts_with("THREAD_") {
            return !self.sees(data);
        }

        self.channels
            .get(text(data, "channel_id"))
            .is_some_and(|channel| !self.sees(channel))
    }

    pub(crate) fn told_of_channel(&mut self, kind: &str, data: Value) -> Value {
        if kind == "CHANNEL_DELETE" {
            return if self.hidden.remove(text(&data, "id")) {
                hidden(&data)
            } else {
                data
            };
        }

        if !CHANNEL_CHANGES.contains(&kind) {
            return data;
        }

        let id = text(&data, "id").to_owned();

        if self.sees(&data) {
            self.hidden.remove(&id);
            data
        } else {
            self.hidden.insert(id);
            hidden(&data)
        }
    }

    fn hidden_now(&self) -> BTreeSet<String> {
        self.channels
            .iter()
            .filter(|(_, channel)| !is_thread(channel) && !self.sees(channel))
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(crate) fn note_hidden(&mut self) {
        self.hidden = self.hidden_now();
        self.rights_changed = false;
    }

    pub(crate) fn note_rights(&mut self, kind: &str) {
        self.rights_changed |= RIGHTS_CHANGES.contains(&kind);
    }

    pub(crate) fn tell_visibility(&mut self) {
        if !std::mem::take(&mut self.rights_changed) {
            return;
        }

        let changed: Vec<String> = self
            .hidden_now()
            .symmetric_difference(&self.hidden)
            .cloned()
            .collect();

        for id in changed {
            match self.channels.get(&id).cloned() {
                Some(channel) => self.emit("CHANNEL_UPDATE", channel),
                None => {
                    self.hidden.remove(&id);
                }
            }

            self.rights_changed = false;
        }
    }

    pub fn view_as(&mut self, roles: Option<Vec<String>>) {
        self.viewing_as = roles;
        self.rights_changed = true;
    }

    pub fn as_told(&self) -> World {
        let mut told = self.clone();
        let hidden_ids = self.hidden_now();

        for id in &hidden_ids {
            if let Some(channel) = told.channels.get_mut(id) {
                *channel = hidden(channel);
            }
        }

        let inside: BTreeSet<String> = self
            .channels
            .iter()
            .filter(|(id, channel)| {
                hidden_ids.contains(*id)
                    || (is_thread(channel) && hidden_ids.contains(text(channel, "parent_id")))
            })
            .map(|(id, _)| id.clone())
            .collect();

        told.channels
            .retain(|id, channel| !is_thread(channel) || !inside.contains(id));
        told.order.retain(|id| told.channels.contains_key(id));
        told.messages.retain(|channel, _| !inside.contains(channel));
        told.complete.retain(|channel| !inside.contains(channel));
        told.typing.retain(|channel, _| !inside.contains(channel));

        for message in told
            .messages
            .values_mut()
            .flat_map(|messages| messages.values_mut())
        {
            without_suppressed(message);
        }

        for guild in told.guilds.values_mut() {
            guild
                .stages
                .retain(|_, stage| !inside.contains(text(stage, "channel_id")));
        }

        told
    }
}
