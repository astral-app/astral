use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::state::{World, is_private};

/// What belongs to one login: its friends, direct messages, notes, settings and what it has read. Servers, their
/// members and messages are the same for everyone.
#[derive(Clone, Debug, Default)]
pub struct Account {
    me: String,
    private_channels: BTreeMap<String, Value>,
    private_messages: BTreeMap<String, BTreeMap<u64, Value>>,
    relationships: BTreeMap<String, Value>,
    read_states: BTreeMap<String, Value>,
    guild_settings: BTreeMap<String, Value>,
    acquaintances: BTreeSet<String>,
    notes: BTreeMap<String, String>,
    settings: BTreeMap<u64, String>,
}

impl Account {
    pub fn me(&self) -> &str {
        &self.me
    }
}

impl World {
    /// Creates another login, a member of the same servers who has no friends or direct messages yet.
    pub fn sign_up(&mut self, id: &str, name: &str) -> Account {
        let mut user = World::user(id, name);
        user["premium_type"] = 0.into();
        self.users.insert(id.to_owned(), user);

        for guild in self.guilds.keys().cloned().collect::<Vec<_>>() {
            let _ = self.arrive(&guild, id, name);
        }

        Account {
            me: id.to_owned(),
            settings: [(1, String::new()), (2, String::new())].into(),
            ..Account::default()
        }
    }

    /// Signs in as another account and gives back the one before. The gateway still has to connect again.
    pub fn sign_in(&mut self, mut account: Account) -> Account {
        let before = self.me.clone();
        self.hang_up(&before);
        let private = |channels: &BTreeMap<String, Value>| -> BTreeSet<String> {
            channels
                .iter()
                .filter(|(_, channel)| is_private(channel))
                .map(|(id, _)| id.clone())
                .collect()
        };
        let left = private(&self.channels);
        let is_new = account.read_states.is_empty();

        let mut channels = std::mem::take(&mut account.private_channels);
        let mut messages = std::mem::take(&mut account.private_messages);

        for id in &left {
            if let Some(channel) = self.channels.remove(id) {
                account.private_channels.insert(id.clone(), channel);
            }

            if let Some(said) = self.messages.remove(id) {
                account.private_messages.insert(id.clone(), said);
            }

            self.calls.remove(id);
        }

        self.channels.append(&mut channels);
        self.messages.append(&mut messages);
        std::mem::swap(&mut self.me, &mut account.me);
        std::mem::swap(&mut self.relationships, &mut account.relationships);
        std::mem::swap(&mut self.read_states, &mut account.read_states);
        std::mem::swap(&mut self.guild_settings, &mut account.guild_settings);
        std::mem::swap(&mut self.acquaintances, &mut account.acquaintances);
        std::mem::swap(&mut self.notes, &mut account.notes);
        std::mem::swap(&mut self.settings, &mut account.settings);
        self.viewing_as = None;

        if is_new {
            self.read_everything();
        }

        self.take_events();
        self.touch();

        account
    }
}
