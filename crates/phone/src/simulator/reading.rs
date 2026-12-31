use astral_core::app::visible_messages;
use astral_mirror::{HeldRows, InView, NEW_LINE};
use serde_json::json;

use super::{FORUM, Simulator};

/// Which messages of the open channel are new, and where its list is scrolled to.
#[derive(Clone, Default)]
pub struct Reading {
    pub read_to: Option<String>,
    pub is_away: bool,
    pub is_past_new: bool,
    pub in_view: InView,
    /// The rows of the chat as it was last drawn.
    pub rows: Option<HeldRows>,
    is_kept_unread: bool,
    asked: Option<String>,
}

impl Reading {
    pub fn leave_unread(&mut self, read_to: String) {
        self.read_to = Some(read_to);
        self.is_kept_unread = true;
    }

    /// Goes back to the newest messages, and returns whether other rows were held.
    pub fn show_newest(&mut self) -> bool {
        let is_elsewhere = matches!(self.in_view, InView::Between(..));

        if is_elsewhere {
            self.in_view = InView::Newest;
        }

        is_elsewhere
    }
}

impl Simulator {
    pub(super) fn begin_reading(&mut self) {
        let is_unread = self.client.unread(&self.channel);

        self.reading.read_to = self.last_read().filter(|_| is_unread);
        self.reading.is_kept_unread = false;
        self.reading.asked = None;
        self.reading.in_view = InView::Newest;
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

    /// Tells addons which messages lie between the first and the last row in view.
    fn tell_visible(&self, top: &str, bottom: &str, is_at_end: bool) {
        let (Ok(first), Ok(last)) = (top.parse::<u64>(), bottom.parse::<u64>()) else {
            return;
        };

        let messages = self
            .client
            .messages
            .get(&self.channel)
            .into_iter()
            .flat_map(|messages| messages.values())
            .filter_map(|message| message["id"].as_str()?.parse().ok())
            .filter(|id| (first..=last).contains(id))
            .collect();
        visible_messages::shown(&self.channel, messages, is_at_end);
    }

    pub fn scrolled(&mut self, is_away: bool, is_past_new: bool, rows: Option<(String, String)>) {
        if let Some((top, bottom)) = &rows {
            self.tell_visible(top, bottom, !is_away);
        }

        let in_view = match rows {
            Some((top, bottom)) if is_away => InView::Between(top, bottom),
            Some(_) => InView::Newest,
            None => InView::Unknown,
        };

        self.stale |= self.reading.is_away != is_away
            || self.reading.is_past_new != is_past_new
            || self.reading.in_view != in_view && !self.holds(&in_view);
        self.reading.in_view = in_view;
        self.reading.is_away = is_away;
        self.reading.is_past_new = is_past_new;
        self.load_older();
    }

    /// Whether the drawn chat already has every row it should have with these in view.
    fn holds(&self, in_view: &InView) -> bool {
        self.reading
            .rows
            .as_ref()
            .is_some_and(|rows| rows.suit(in_view))
    }

    pub(super) fn reveal_first_new(&mut self) {
        self.reveal(NEW_LINE);
    }

    /// Scrolls the chat to a message, after bringing its row back if the list had let go of it.
    pub(super) fn reveal(&mut self, message: &str) {
        let around = InView::Between(message.to_owned(), message.to_owned());
        let is_drawn = matches!(self.reading.in_view, InView::Unknown);

        if !is_drawn && self.reading.in_view != around {
            self.reading.in_view = around;
            self.draw();
            self.keep_frame();
        }

        self.effects
            .push(json!({ "kind": "reveal", "message": message }));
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
