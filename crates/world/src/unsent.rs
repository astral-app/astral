use serde_json::{Value, json};

use crate::ids;
use crate::state::{World, text};

const REPLY: u64 = 19;

impl World {
    /// Shows an own message that Discord has not taken yet, under its nonce.
    pub fn show_unsent(&mut self, channel: &str, body: &Value) {
        let me = self.me.clone();
        let mut message = self.compose(channel, &me, text(body, "content"));
        message["id"] = body["nonce"].clone();
        message["unsent"] = json!({ "body": body, "failed": false });

        if body["message_reference"].is_object() {
            message["type"] = json!(REPLY);
            message["message_reference"] = body["message_reference"].clone();
        }

        self.messages
            .entry(channel.to_owned())
            .or_default()
            .insert(ids::number(text(body, "nonce")), message);
    }

    /// What an own message that Discord has not taken asks for, and whether it failed.
    pub fn unsent(&self, channel: &str, nonce: &str) -> Option<(&Value, bool)> {
        let unsent = &self.message(channel, nonce)?["unsent"];

        unsent
            .is_object()
            .then(|| (&unsent["body"], unsent["failed"] == true))
    }

    pub fn mark_unsent(&mut self, channel: &str, nonce: &str, failed: bool) {
        if self.unsent(channel, nonce).is_none() {
            return;
        }

        if let Some(message) = self
            .messages
            .get_mut(channel)
            .and_then(|messages| messages.get_mut(&ids::number(nonce)))
        {
            message["unsent"]["failed"] = json!(failed);
        }
    }

    pub fn drop_unsent(&mut self, channel: &str, nonce: &str) {
        if self.unsent(channel, nonce).is_none() {
            return;
        }

        if let Some(messages) = self.messages.get_mut(channel) {
            messages.remove(&ids::number(nonce));
        }
    }
}
