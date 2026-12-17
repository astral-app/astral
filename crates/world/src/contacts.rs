use astral_mirror::Person;
use serde::Deserialize;
use serde_json::json;

use crate::mirrored::user_json;
use crate::state::{FRIEND, World};

const MINUTE_MS: i64 = 60_000;

#[derive(Deserialize, Default)]
struct Known {
    acquaintances: Vec<Contact>,
}

#[derive(Deserialize)]
struct Contact {
    id: String,
    person: Person,
    status: String,
    #[serde(default)]
    bot: bool,
    messages: Vec<Said>,
}

#[derive(Deserialize)]
struct Said {
    minutes: i64,
    #[serde(default)]
    mine: bool,
    content: String,
}

impl World {
    pub(crate) fn befriend(&mut self) {
        let Known { acquaintances } =
            serde_json::from_str(include_str!("lounge.json")).unwrap_or_default();
        let now = self.now_ms;

        for contact in acquaintances {
            let id = &contact.id;

            if !self.users.contains_key(id) {
                self.users
                    .insert(id.clone(), user_json(id, &contact.person));
                self.faces.insert(id.clone(), contact.person);
            }

            self.set_presence(id, &contact.status, &json!([]));

            self.now_ms = now
                - MINUTE_MS
                    * contact
                        .messages
                        .iter()
                        .map(|said| said.minutes + 1)
                        .max()
                        .unwrap_or_default();

            if !contact.bot {
                self.set_relationship(id, Some(FRIEND));
            }

            let channel = self.private_channel(std::slice::from_ref(id));
            let channel = channel["id"].as_str().unwrap_or_default().to_owned();

            for said in contact.messages {
                self.now_ms = now - MINUTE_MS * said.minutes;
                let author = if said.mine {
                    self.me.clone()
                } else {
                    id.clone()
                };
                let message = self.compose(&channel, &author, &said.content);
                self.insert(message);
            }

            self.complete.insert(channel);
            self.now_ms = now;
        }

        let me = self.me.clone();
        self.set_presence(&me, "idle", &json!([]));
        self.take_events();
    }
}
