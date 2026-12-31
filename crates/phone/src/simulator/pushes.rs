use astral_core::app;
use astral_core::lua::host::events::PushRewrite;
use astral_mirror::{avatar_uri, notification_text};
use serde_json::{Value, json};

use super::Simulator;

const BACKGROUND: &str = "app.background";
const FOREGROUND: &str = "app.foreground";
const NAMED: &str = "message:";
const CALLED: &str = "call:";
const INCOMING_CALL: &str = "Incoming Call\u{2026}";

impl Simulator {
    /// Follows whether Discord is on the screen, since only then it needs no notifications.
    pub(super) fn follow_app(&mut self, event: &str) {
        match event {
            BACKGROUND => self.in_background = true,
            FOREGROUND => self.in_background = false,
            _ => {}
        }
    }

    fn clear_pushes(&mut self, channel: &str) {
        self.effects.push(json!({
            "kind": "dismissNotifications", "spec": { "prefix": NAMED, "group": channel },
        }));
    }

    /// Shows Discord's own notification for a message that arrives while the app is away, and takes
    /// those of a channel back once it was read elsewhere. A phone that Discord cannot push to gets neither.
    pub(super) fn hear_push(&mut self, event: &Value) {
        if !self.push {
            return;
        }

        let data = &event["d"];

        match event["t"].as_str() {
            Some("MESSAGE_ACK") => {
                self.clear_pushes(data["channel_id"].as_str().unwrap_or_default());
            }
            Some("MESSAGE_CREATE") if self.in_background && self.client.notifies(data) => {
                self.push(data);
            }
            Some("CALL_CREATE" | "CALL_UPDATE" | "CALL_DELETE") => {
                self.push_call(data["channel_id"].as_str().unwrap_or_default());
            }
            _ => {}
        }
    }

    fn push(&mut self, message: &Value) {
        let field = |name: &str| message[name].as_str().unwrap_or_default();
        let (id, channel) = (field("id"), field("channel_id"));
        let author = message["author"]["id"].as_str().unwrap_or_default();
        let sender = self.client.person(author);
        let shown = self.client.shown_message(message);
        let me = self.client.person(&self.client.me);
        let title = self.push_title(&sender.name, channel);
        let body = notification_text(&shown, &self.client.snapshot(), &me);

        let (title, body) = match app::rewrite_push(&title, &body, channel) {
            PushRewrite::Keep => (title, body),
            PushRewrite::Change { title, body } => (title, body),
            PushRewrite::Drop => return,
        };

        let guild = self
            .client
            .guild_of(channel)
            .unwrap_or_else(|| "@me".to_owned());
        self.effects.push(json!({
            "kind": "notification",
            "delay": 0,
            "title": title,
            "payload": {
                "id": format!("{NAMED}{id}"),
                "group": channel,
                "body": body,
                "link": format!("discord://-/channels/{guild}/{channel}/{id}"),
                "sender": avatar_uri(&sender),
            },
        }));
    }

    /// Says who calls while the app is away, for as long as it rings.
    fn push_call(&mut self, channel: &str) {
        let caller = self
            .client
            .calls
            .get(channel)
            .filter(|call| self.in_background && call.ringing.contains(&self.client.me))
            .and_then(|call| self.client.message(channel, &call.message))
            .and_then(|message| message["author"]["id"].as_str());

        let Some(caller) = caller else {
            self.effects.push(json!({
                "kind": "dismissNotifications", "spec": { "prefix": CALLED, "group": channel },
            }));
            return;
        };

        let caller = self.client.person(caller);
        self.effects.push(json!({
            "kind": "notification",
            "delay": 0,
            "title": caller.name,
            "payload": {
                "id": format!("{CALLED}{channel}"),
                "group": channel,
                "body": INCOMING_CALL,
                "link": format!("discord://-/channels/@me/{channel}"),
                "sender": avatar_uri(&caller),
            },
        }));
    }

    fn push_title(&self, sender: &str, channel: &str) -> String {
        let place = self
            .client
            .channels
            .get(channel)
            .and_then(|channel| channel["name"].as_str())
            .unwrap_or_default();
        let guild = self.client.guild_of(channel);
        let server = guild
            .and_then(|guild| self.client.guilds.get(&guild))
            .and_then(|guild| guild.properties["name"].as_str());

        match server {
            Some(server) => format!("{sender} (#{place}, {server})"),
            None if place.is_empty() => sender.to_owned(),
            None => format!("{sender} ({place})"),
        }
    }
}
