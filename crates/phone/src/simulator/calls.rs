use std::collections::BTreeMap;

use astral_core::lua::host::outgoing::process_outgoing_gateway;
use astral_mirror::{Calling, tile_place};
use astral_world::Dice;
use serde_json::{Value, json};

use super::{DIRECT, Simulator};
use crate::routes::CallPress;

const VOICE: &str = "voice";
const VOICE_STATE: u64 = 4;
const TALK_SEED: u64 = 0xCA11;
const SHORTEST_TURN_MS: u64 = 1_200;
const TURN_RANGE_MS: u64 = 3_600;
const SHORTEST_PAUSE_MS: u64 = 300;
const PAUSE_RANGE_MS: u64 = 2_200;

/// The call I am in or look at, and who speaks in it.
pub struct Calls {
    page: String,
    is_muted: bool,
    is_deafened: bool,
    speaking: BTreeMap<String, i64>,
    next_turn_ms: i64,
    dice: Dice,
    told: Value,
}

impl Default for Calls {
    fn default() -> Self {
        Self {
            page: String::new(),
            is_muted: false,
            is_deafened: false,
            speaking: BTreeMap::new(),
            next_turn_ms: 0,
            dice: Dice::new(TALK_SEED),
            told: Value::Null,
        }
    }
}

impl Simulator {
    fn my_call(&self) -> Option<String> {
        self.client.voice_of(&self.client.me).map(str::to_owned)
    }

    fn is_on_call_page(&self) -> bool {
        self.route() == Some(VOICE)
    }

    /// The call that is on the screen, as a page or in the small floating window.
    pub(super) fn calling(&self) -> Option<Calling> {
        let mine = self.my_call();
        let is_page = self.is_on_call_page();

        let channel = if is_page && !self.calls.page.is_empty() {
            self.calls.page.clone()
        } else {
            mine.clone()?
        };

        let is_joined = mine.as_ref() == Some(&channel);

        let shown = |people: Vec<String>| -> Vec<String> {
            people
                .iter()
                .map(|person| self.client.shown_as(person))
                .collect()
        };

        Some(Calling {
            is_page,
            is_joined,
            is_muted: self.calls.is_muted,
            is_deafened: self.calls.is_deafened,
            speaking: if is_joined {
                shown(self.calls.speaking.keys().cloned().collect())
            } else {
                Vec::new()
            },
            ringing: shown(
                self.client
                    .calls
                    .get(&channel)
                    .map(|call| call.ringing.clone())
                    .unwrap_or_default(),
            ),
            channel,
        })
    }

    fn incoming_call(&self) -> Option<(String, String)> {
        let me = &self.client.me;

        self.client
            .calls
            .iter()
            .find(|(_, call)| call.ringing.contains(me))
            .and_then(|(channel, _)| {
                let caller = self.client.callers_in(channel).into_iter().next()?;

                Some((channel.clone(), caller))
            })
    }

    pub(super) fn incoming(&self) -> Option<String> {
        self.incoming_call().map(|(_, caller)| caller)
    }

    pub(super) fn open_call_page(&mut self, channel: &str) {
        channel.clone_into(&mut self.calls.page);
        self.open(VOICE);
        self.stale = true;
    }

    /// Asks the gateway for a seat as Discord does, so addons may change the frame or hold it back.
    fn sit(&mut self, channel: Option<&str>) {
        let frame = json!({
            "op": VOICE_STATE,
            "d": {
                "guild_id": channel.or(self.my_call().as_deref()).and_then(|place| self.server.guild_of(place)),
                "channel_id": channel,
                "self_mute": self.calls.is_muted,
                "self_deaf": self.calls.is_deafened,
                "self_video": false,
                "flags": 0,
            },
        });
        let sent = match process_outgoing_gateway(frame.to_string().as_bytes()) {
            None => frame,
            Some(changed) if changed.is_empty() => return,
            Some(changed) => serde_json::from_str::<Value>(&changed).unwrap_or(frame),
        };

        self.take_seat(&sent["d"]);
    }

    /// Does what a voice state frame asks for: joining, moving, leaving, muting or deafening.
    pub(super) fn take_seat(&mut self, asked: &Value) {
        let before = self.my_call();

        if !self.server.ask_voice(asked) {
            return;
        }

        self.calls.is_muted = asked["self_mute"] == true;
        self.calls.is_deafened = asked["self_deaf"] == true;
        self.sync();
        self.stale = true;
        let now = self.my_call();

        if now == before {
            return;
        }

        if let Some(channel) = now {
            self.voice_frames(
                &json!({ "kind": "voice", "voice": channel }),
                &self.server.me.clone(),
            );
            self.call_sound("user_join");
        } else {
            self.calls.speaking.clear();
            self.call_sound("disconnect");
        }
    }

    fn call_sound(&mut self, name: &str) {
        self.effects
            .push(json!({ "kind": "callSound", "name": name }));
    }

    fn leave_call(&mut self) {
        self.sit(None);

        if self.is_on_call_page() {
            self.back();
        }
    }

    fn call_friend(&mut self) {
        let channel = self.channel.clone();

        if self.route() != Some(DIRECT) {
            return;
        }

        self.discord_request(
            "POST",
            &format!("/channels/{channel}/call/ring"),
            &json!({ "recipients": null }),
        );
        self.sit(Some(&channel));
        self.open_call_page(&channel);
    }

    fn show_call_chat(&mut self) {
        let channel = self.my_call().unwrap_or_else(|| self.calls.page.clone());
        self.back();

        if self.client.is_direct_place(&channel) && self.channel != channel {
            self.open_channel(&channel, &Value::Null);
        }
    }

    pub(super) fn press_call(&mut self, press: CallPress) {
        match press {
            CallPress::Friend => self.call_friend(),
            CallPress::Join => {
                let page = self.calls.page.clone();
                self.sit(Some(&page));
            }
            CallPress::Leave => self.leave_call(),
            CallPress::Mute => {
                self.calls.is_muted = !self.calls.is_muted;
                self.calls.is_deafened &= self.calls.is_muted;
                self.keep_seat(if self.calls.is_muted {
                    "mute"
                } else {
                    "unmute"
                });
            }
            CallPress::Deafen => {
                self.calls.is_deafened = !self.calls.is_deafened;
                self.calls.is_muted = self.calls.is_deafened;
                self.keep_seat(if self.calls.is_deafened {
                    "deafen"
                } else {
                    "undeafen"
                });
            }
            CallPress::Minimize => {
                self.back();
            }
            CallPress::Chat => self.show_call_chat(),
            CallPress::Expand => {
                if let Some(channel) = self.my_call() {
                    self.open_call_page(&channel);
                }
            }
            CallPress::Accept => {
                if let Some((channel, _)) = self.incoming_call() {
                    self.sit(Some(&channel));
                    self.open_call_page(&channel);
                }
            }
            CallPress::Decline => {
                if let Some((channel, _)) = self.incoming_call() {
                    self.discord_request(
                        "POST",
                        &format!("/channels/{channel}/call/stop-ringing"),
                        &json!({}),
                    );
                }
            }
        }

        self.stale = true;
    }

    fn keep_seat(&mut self, sound: &str) {
        if let Some(channel) = self.my_call() {
            self.sit(Some(&channel));
        }

        self.call_sound(sound);
    }

    /// Whom I hear, or nobody outside a call.
    fn talkers(&self) -> Vec<String> {
        let Some(channel) = self.my_call() else {
            return Vec::new();
        };

        self.client
            .callers_in(&channel)
            .into_iter()
            .filter(|person| {
                *person != self.client.me && self.client.voices[person]["self_mute"] != true
            })
            .collect()
    }

    pub(crate) fn speak(&mut self, user: &str, is_speaking: bool) {
        let changed = if is_speaking {
            self.calls
                .speaking
                .insert(user.to_owned(), i64::MAX)
                .is_none()
        } else {
            self.calls.speaking.remove(user).is_some()
        };

        self.stale |= changed;
    }

    fn turn(&mut self, user: &str, until_ms: Option<i64>) {
        if let Some(until_ms) = until_ms {
            self.calls.speaking.insert(user.to_owned(), until_ms);
        } else {
            self.calls.speaking.remove(user);
        }

        self.receive_speaking(user, until_ms.is_some());
        self.stale = true;
    }

    /// Lets the people in my call take turns, and tells the page what there is to hear.
    pub(super) fn keep_talking(&mut self) {
        let now = self.server.now_ms;
        let talkers = self.talkers();
        let silent: Vec<String> = self
            .calls
            .speaking
            .iter()
            .filter(|(person, until)| **until <= now || !talkers.contains(person))
            .map(|(person, _)| person.clone())
            .collect();

        for person in silent {
            self.turn(&person, None);
            self.calls.next_turn_ms =
                now + (SHORTEST_PAUSE_MS + self.calls.dice.below(PAUSE_RANGE_MS)) as i64;
        }

        if self.calls.speaking.is_empty()
            && now >= self.calls.next_turn_ms
            && let Some(person) = self.calls.dice.pick(&talkers).cloned()
        {
            let lasts = SHORTEST_TURN_MS + self.calls.dice.below(TURN_RANGE_MS);
            self.turn(&person, Some(now + lasts as i64));
        }

        self.tell_call();
    }

    fn tell_call(&mut self) {
        let is_ringing_out = self
            .my_call()
            .and_then(|channel| self.client.calls.get(&channel))
            .is_some_and(|call| !call.ringing.is_empty());
        let seats = self
            .my_call()
            .map(|channel| self.client.callers_in(&channel))
            .unwrap_or_default();
        let speakers: Vec<Value> = seats
            .iter()
            .enumerate()
            .filter(|(_, person)| {
                !self.calls.is_deafened && self.calls.speaking.contains_key(*person)
            })
            .map(|(place, person)| json!({ "id": person, "place": tile_place(place, seats.len()) }))
            .collect();
        let told = json!({
            "kind": "call",
            "ringing": is_ringing_out || self.incoming_call().is_some(),
            "speakers": speakers,
        });

        if self.calls.told != told && !(self.calls.told.is_null() && is_quiet(&told)) {
            self.calls.told = told.clone();
            self.effects.push(told);
        }
    }

    pub(super) fn talking_due_in(&self) -> Option<f64> {
        let now = self.server.now_ms;
        let ends = self
            .calls
            .speaking
            .values()
            .copied()
            .filter(|until| *until != i64::MAX);
        let next = (self.calls.speaking.is_empty() && !self.talkers().is_empty())
            .then_some(self.calls.next_turn_ms);

        ends.chain(next).min().map(|due| (due - now).max(0) as f64)
    }
}

fn is_quiet(told: &Value) -> bool {
    told["ringing"] == false && told["speakers"].as_array().is_some_and(Vec::is_empty)
}
