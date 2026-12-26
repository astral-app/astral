use serde_json::{Value, json};

use crate::rest::{Answer, unknown};
use crate::state::{FRIEND, World, is_private, text};

const CALL_MESSAGE: u64 = 3;
const REGION: &str = "rotterdam";
const RINGING_MS: i64 = 30_000;
const ANSWERING_MS: i64 = 4_000;

/// A call in a direct message: who it still rings for and since when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    pub message: String,
    pub ringing: Vec<String>,
    pub since_ms: i64,
}

impl World {
    /// Who sits in a voice channel or in a direct message's call.
    pub fn callers_in(&self, channel: &str) -> Vec<String> {
        self.voices
            .iter()
            .filter(|(_, state)| text(state, "channel_id") == channel)
            .map(|(user, _)| user.clone())
            .collect()
    }

    /// The voice channel someone sits in.
    pub fn voice_of(&self, user: &str) -> Option<&str> {
        self.voices
            .get(user)
            .map(|state| text(state, "channel_id"))
            .filter(|channel| !channel.is_empty())
    }

    /// Whether a channel is a direct message or a group.
    pub fn is_direct_place(&self, channel: &str) -> bool {
        self.channels.get(channel).is_some_and(is_private)
    }

    fn told(&self, channel: &str, call: &Call) -> Value {
        let states: Vec<&Value> = self
            .voices
            .values()
            .filter(|state| text(state, "channel_id") == channel)
            .collect();

        json!({
            "channel_id": channel,
            "message_id": call.message,
            "region": REGION,
            "ringing": call.ringing,
            "ongoing_rings": [],
            "voice_states": states,
        })
    }

    /// Starts a call in a direct message and rings everyone else in it.
    pub fn ring(&mut self, channel: &str, caller: &str) -> bool {
        if !self.is_direct_place(channel) || self.calls.contains_key(channel) {
            return false;
        }

        let me = self.me.clone();
        let ringing: Vec<String> = self.channels[channel]["recipient_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .chain([me.as_str()])
            .filter(|person| *person != caller)
            .map(str::to_owned)
            .collect();
        let mut message = self.compose(channel, caller, "");
        message["type"] = json!(CALL_MESSAGE);
        message["call"] = json!({ "participants": [caller], "ended_timestamp": null });
        let message = self.post(message);

        let call = Call {
            message: text(&message, "id").to_owned(),
            ringing,
            since_ms: self.now_ms,
        };

        let event = self.told(channel, &call);
        self.calls.insert(channel.to_owned(), call);
        self.emit("CALL_CREATE", event);

        true
    }

    fn call_changed(&mut self, channel: &str) {
        if let Some(call) = self.calls.get(channel) {
            let mut event = self.told(channel, call);

            if let Some(fields) = event.as_object_mut() {
                fields.remove("voice_states");
            }

            self.emit("CALL_UPDATE", event);
        }
    }

    /// Stops ringing for someone, who did not pick up.
    pub fn stop_ringing(&mut self, channel: &str, person: &str) {
        let Some(call) = self.calls.get_mut(channel) else {
            return;
        };

        let before = call.ringing.len();
        call.ringing.retain(|known| known != person);

        if call.ringing.len() != before {
            self.call_changed(channel);
        }
    }

    /// Tells about a direct message's call again, which Discord does when the gateway is asked for it.
    pub fn ask_call(&mut self, channel: &str) {
        if self.is_direct_place(channel)
            && let Some(call) = self.calls.get(channel)
        {
            let event = self.told(channel, call);
            self.emit("CALL_CREATE", event);
        }
    }

    pub(crate) fn picked_up(&mut self, channel: &str, user: &str) {
        let Some(message) = self.calls.get(channel).map(|call| call.message.clone()) else {
            return;
        };

        if let Some(people) = self
            .message_mut(channel, &message)
            .and_then(|message| message["call"]["participants"].as_array_mut())
            && !people.iter().any(|known| known == user)
        {
            people.push(json!(user));
        }

        self.stop_ringing(channel, user);
    }

    pub(crate) fn hung_up(&mut self, channel: &str) {
        if !self.callers_in(channel).is_empty() {
            return;
        }

        let Some(call) = self.calls.remove(channel) else {
            return;
        };

        let participants = self
            .message(channel, &call.message)
            .map(|message| message["call"]["participants"].clone())
            .unwrap_or_default();
        let ended = crate::ids::timestamp(self.now_ms);

        if let Some(message) = self.message_mut(channel, &call.message) {
            message["call"] = json!({ "participants": participants, "ended_timestamp": ended });
            let event = message.clone();
            self.emit("MESSAGE_UPDATE", event);
        }

        self.emit("CALL_DELETE", json!({ "channel_id": channel }));
    }

    fn answers(&self, person: &str) -> bool {
        self.relationship(person) == FRIEND && self.users[person]["bot"] != true
    }

    /// Lets friends pick up, gives up on calls nobody answers and ends those I left.
    pub(crate) fn keep_calls(&mut self) {
        let channels: Vec<String> = self.calls.keys().cloned().collect();
        let me = self.me.clone();

        for channel in channels {
            let Some(call) = self.calls.get(&channel).cloned() else {
                continue;
            };

            let waited = self.now_ms - call.since_ms;
            let am_in = self.voice_of(&me) == Some(channel.as_str());

            if waited >= RINGING_MS {
                for person in &call.ringing {
                    self.stop_ringing(&channel, person);
                }
            } else if waited >= ANSWERING_MS
                && am_in
                && let Some(person) = call.ringing.iter().find(|person| self.answers(person))
            {
                self.pick_up(&channel, person);
                return;
            }

            let rings_me = self
                .calls
                .get(&channel)
                .is_some_and(|call| call.ringing.contains(&me));

            if !am_in && !rings_me {
                for person in self.callers_in(&channel) {
                    self.hang_up(&person);
                }

                self.hung_up(&channel);
            }
        }
    }

    pub(crate) fn next_call_ms(&self) -> Option<i64> {
        self.calls
            .values()
            .filter(|call| !call.ringing.is_empty())
            .flat_map(|call| [call.since_ms + ANSWERING_MS, call.since_ms + RINGING_MS])
            .filter(|due| *due > self.now_ms)
            .min()
    }

    pub(crate) fn call_route(&mut self, channel: &str, method: &str, rest: &[&str]) -> Answer {
        if !self.is_direct_place(channel) {
            return Err(unknown(10003, "Channel"));
        }

        let me = self.me.clone();

        match (method, rest) {
            ("GET", []) => Ok(json!({ "ringable": true })),
            ("POST", ["ring"]) => {
                self.ring(channel, &me);
                Ok(Value::Null)
            }
            ("POST", ["stop-ringing"]) => {
                self.stop_ringing(channel, &me);
                Ok(Value::Null)
            }
            _ => Err(unknown(0, "Route")),
        }
    }
}
