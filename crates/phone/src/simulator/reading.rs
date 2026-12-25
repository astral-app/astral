use astral_mirror::NEW_LINE;
use serde_json::json;

use super::{FORUM, Simulator};

/// Which messages of the open channel are new, and where its list is scrolled to.
#[derive(Clone, Default)]
pub struct Reading {
    pub read_to: Option<String>,
    pub is_away: bool,
    pub is_past_new: bool,
    is_kept_unread: bool,
    asked: Option<String>,
}

impl Reading {
    pub fn leave_unread(&mut self, read_to: String) {
        self.read_to = Some(read_to);
        self.is_kept_unread = true;
    }
}

impl Simulator {
    pub(super) fn begin_reading(&mut self) {
        let is_unread = self.client.unread(&self.channel);

        self.reading.read_to = self.last_read().filter(|_| is_unread);
        self.reading.is_kept_unread = false;
        self.reading.asked = None;
        self.stale = true;
        self.acknowledge();
    }

    pub(super) fn read_along(&mut self) {
        let place = self.place();
        let is_reading = place != FORUM && self.route() == Some(place);

        if !is_reading || self.reading.is_kept_unread || !self.client.unread(&self.channel) {
            return;
        }

        if !self.reading.is_away && !self.in_background {
            self.acknowledge();
        } else if self.reading.read_to.is_none() {
            self.reading.read_to = self.last_read();
            self.stale |= self.reading.read_to.is_some();
        }
    }

    pub fn scrolled(&mut self, is_away: bool, is_past_new: bool) {
        self.stale |= self.reading.is_away != is_away || self.reading.is_past_new != is_past_new;
        self.reading.is_away = is_away;
        self.reading.is_past_new = is_past_new;
    }

    pub(super) fn reveal_first_new(&mut self) {
        self.effects
            .push(json!({ "kind": "reveal", "message": NEW_LINE }));
    }

    fn last_read(&self) -> Option<String> {
        self.client.read_to(&self.channel).map(str::to_owned)
    }

    fn acknowledge(&mut self) {
        if !self.client.unread(&self.channel) {
            return;
        }

        let newest = self
            .client
            .messages
            .get(&self.channel)
            .and_then(|messages| messages.values().next_back())
            .and_then(|message| message["id"].as_str())
            .map(str::to_owned);

        if self.reading.asked == newest {
            return;
        }

        self.reading.asked.clone_from(&newest);

        if let Some(newest) = newest {
            self.discord_request(
                "POST",
                &format!("/channels/{}/messages/{newest}/ack", self.channel),
                &json!({ "token": null }),
            );
        }
    }
}
