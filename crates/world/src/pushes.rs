use serde_json::Value;

use crate::ids;
use crate::mirrored::has_flag;
use crate::state::{BLOCKED, World, is_private, is_thread, text};
use astral_base::interactions::EPHEMERAL;

const SILENT: u64 = 1 << 12;
const EVERY_MESSAGE: u64 = 0;
const ONLY_MENTIONS: u64 = 1;
const AS_ABOVE: u64 = 3;
const DO_NOT_DISTURB: &str = "dnd";

/// Messages people write: plain ones, replies and the answers to commands.
const WRITTEN: [u64; 4] = [0, 19, 20, 23];

fn chosen_level(settings: &Value) -> Option<u64> {
    settings["message_notifications"]
        .as_u64()
        .filter(|level| *level != AS_ABOVE)
}

fn is_written(message: &Value) -> bool {
    message["type"]
        .as_u64()
        .is_some_and(|kind| WRITTEN.contains(&kind))
}

impl World {
    pub(crate) fn is_muted_now(&self, settings: &Value) -> bool {
        settings["muted"] == true
            && settings["mute_config"]["end_time"]
                .as_str()
                .is_none_or(|end| end > ids::timestamp(self.now_ms).as_str())
    }

    /// The channel, then the category or the forum and its category it belongs to.
    fn places_above(&self, channel: &str) -> Vec<String> {
        std::iter::successors(Some(channel.to_owned()), |id| {
            self.channels.get(id)?["parent_id"]
                .as_str()
                .map(str::to_owned)
        })
        .collect()
    }

    fn notification_level(&self, channel: &str) -> u64 {
        let Some(guild) = self.guild_of(channel) else {
            return EVERY_MESSAGE;
        };

        self.places_above(channel)
            .iter()
            .filter_map(|place| self.channel_override(place))
            .chain(self.guild_settings.get(&guild))
            .find_map(chosen_level)
            .or_else(|| {
                self.guilds.get(&guild)?.properties["default_message_notifications"].as_u64()
            })
            .unwrap_or(ONLY_MENTIONS)
    }

    /// Whether Discord sends the phone a notification for this message, going by its mute and
    /// notification settings.
    pub fn notifies(&self, message: &Value) -> bool {
        let channel = text(message, "channel_id");
        let author = text(&message["author"], "id");
        let status = self.presences.get(&self.me).map(|own| text(own, "status"));

        let is_silent = has_flag(message, SILENT) || has_flag(message, EPHEMERAL);
        let is_unwanted = author == self.me || self.relationship(author) == BLOCKED;

        if is_silent || is_unwanted || !is_written(message) || status == Some(DO_NOT_DISTURB) {
            return false;
        }

        if self
            .places_above(channel)
            .iter()
            .any(|place| self.is_muted(place))
        {
            return false;
        }

        let Some(found) = self.channels.get(channel) else {
            return false;
        };

        if is_private(found) {
            return true;
        }

        let level = self.notification_level(channel);
        let guild = self
            .guild_of(channel)
            .and_then(|guild| self.guild_settings.get(&guild));

        if guild.is_some_and(|settings| settings["mobile_push"] == false) || level > ONLY_MENTIONS {
            return false;
        }

        let is_followed = !is_thread(found) || found["member"].is_object();
        let is_heard = level == EVERY_MESSAGE
            && is_followed
            && !guild.is_some_and(|settings| self.is_muted_now(settings));

        is_heard || self.pings_me(message)
    }
}
