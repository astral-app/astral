//! Where an attempt was made, so it can be made again on a phone that has another channel open.

use serde::{Deserialize, Serialize};

use super::Attempt;
use crate::simulator::Simulator;

/// The ids an attempt's events name: the open channel, its server, its last message and the user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    channel: String,
    guild: Option<String>,
    last_message: Option<String>,
    user: String,
}

impl Place {
    /// Where the phone is now.
    pub fn of(simulator: &Simulator) -> Self {
        let world = simulator.server();
        let channel = simulator.channel();

        Self {
            channel: channel.to_owned(),
            guild: world.guild_of(channel),
            last_message: world
                .messages
                .get(channel)
                .and_then(|messages| messages.keys().next_back())
                .map(u64::to_string),
            user: world.me.clone(),
        }
    }

    fn ids(&self) -> [Option<&str>; 4] {
        [
            Some(self.channel.as_str()),
            self.guild.as_deref(),
            self.last_message.as_deref(),
            Some(self.user.as_str()),
        ]
        .map(|id| id.filter(|id| !id.is_empty()))
    }
}

/// The attempt with the ids of one place exchanged for those of another.
pub fn moved(attempt: &Attempt, from: &Place, to: &Place) -> Attempt {
    let Ok(mut text) = serde_json::to_string(attempt) else {
        return attempt.clone();
    };

    for (old, new) in from.ids().into_iter().zip(to.ids()) {
        if let (Some(old), Some(new)) = (old, new) {
            text = text.replace(old, new);
        }
    }

    serde_json::from_str(&text).unwrap_or_else(|_| attempt.clone())
}
