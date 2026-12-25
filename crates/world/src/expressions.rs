use serde_json::{Value, json};

use crate::permissions::{CREATE_EXPRESSIONS, MANAGE_EXPRESSIONS};
use crate::rest::{Answer, Call, Refusal, invalid, missing_permissions, refuse, unknown};
use crate::state::{Guild, World, text};

const EMOJI_BYTES: usize = 256 * 1024;
const STICKER_BYTES: usize = 512 * 1024;
const SOUND_BYTES: usize = 512 * 1024;
const LARGEST_VOLUME: f64 = 1.0;
const STICKER_OF_SERVER: u64 = 2;
const PNG: u64 = 1;
const APNG: u64 = 2;
const GIF: u64 = 4;

/// What members add to a server: emoji, stickers and sounds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shelf {
    Emoji,
    Sticker,
    Sound,
}

impl Shelf {
    pub fn of(path: &str) -> Option<Shelf> {
        match path {
            "emojis" => Some(Shelf::Emoji),
            "stickers" => Some(Shelf::Sticker),
            "soundboard-sounds" => Some(Shelf::Sound),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        if self == Shelf::Sound {
            "sound_id"
        } else {
            "id"
        }
    }

    fn unknown(self) -> Refusal {
        match self {
            Shelf::Emoji => unknown(10014, "Emoji"),
            Shelf::Sticker => unknown(10060, "Sticker"),
            Shelf::Sound => unknown(10097, "Soundboard Sound"),
        }
    }

    fn full(self) -> Refusal {
        match self {
            Shelf::Emoji => refuse(400, 30008, "Maximum number of emojis reached (50)"),
            Shelf::Sticker => refuse(400, 30039, "Maximum number of stickers reached (5)"),
            Shelf::Sound => refuse(
                400,
                30045,
                "Maximum number of soundboard sounds reached (8)",
            ),
        }
    }

    fn slots(self, boosts: u64) -> usize {
        let level = match boosts {
            0..=1 => 0,
            2..=6 => 1,
            7..=13 => 2,
            _ => 3,
        };

        match self {
            Shelf::Emoji => [50, 100, 150, 250][level],
            Shelf::Sticker => [5, 15, 30, 60][level],
            Shelf::Sound => [8, 24, 36, 48][level],
        }
    }

    fn file(self) -> (&'static str, usize) {
        match self {
            Shelf::Emoji => ("image", EMOJI_BYTES),
            Shelf::Sticker => ("file", STICKER_BYTES),
            Shelf::Sound => ("sound", SOUND_BYTES),
        }
    }

    fn names(self) -> std::ops::RangeInclusive<usize> {
        if self == Shelf::Sticker {
            2..=30
        } else {
            2..=32
        }
    }

    pub fn held(self, guild: &Guild) -> &Vec<Value> {
        match self {
            Shelf::Emoji => &guild.emojis,
            Shelf::Sticker => &guild.stickers,
            Shelf::Sound => &guild.sounds,
        }
    }

    fn held_mut(self, guild: &mut Guild) -> &mut Vec<Value> {
        match self {
            Shelf::Emoji => &mut guild.emojis,
            Shelf::Sticker => &mut guild.stickers,
            Shelf::Sound => &mut guild.sounds,
        }
    }
}

fn kind_of(uri: &str) -> &str {
    uri.strip_prefix("data:")
        .and_then(|rest| rest.split_once(';'))
        .map_or("", |(kind, _)| kind)
}

fn decoded_length(uri: &str) -> usize {
    uri.split_once(',')
        .map_or(0, |(_, data)| data.trim_end_matches('=').len() * 3 / 4)
}

impl World {
    fn check_name(shelf: Shelf, body: &Value) -> Result<(), Refusal> {
        let name = text(body, "name");
        let fits = shelf.names().contains(&name.chars().count());
        let is_word = shelf != Shelf::Emoji
            || name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_');

        if fits && is_word {
            return Ok(());
        }

        if fits {
            return Err(invalid(
                "name",
                "STRING_TYPE_REGEX",
                "String value did not match validation regex.",
            ));
        }

        Err(invalid(
            "name",
            "BASE_TYPE_BAD_LENGTH",
            &format!(
                "Must be between {} and {} in length.",
                shelf.names().start(),
                shelf.names().end()
            ),
        ))
    }

    fn check_file(shelf: Shelf, body: &Value) -> Result<String, Refusal> {
        let (field, most) = shelf.file();
        let uri = text(body, field);
        let is_sound = shelf == Shelf::Sound;
        let wanted = if is_sound { "audio/" } else { "image/" };

        if !kind_of(uri).starts_with(wanted) {
            return Err(invalid(
                field,
                "IMAGE_INVALID",
                if is_sound {
                    "Invalid audio"
                } else {
                    "Invalid image"
                },
            ));
        }

        if decoded_length(uri) > most {
            return Err(invalid(
                field,
                "BINARY_TYPE_MAX_LENGTH",
                &format!("File cannot be larger than {}.0 kb.", most / 1024),
            ));
        }

        Ok(uri.to_owned())
    }

    fn may_change(&self, guild: &str, shelf: Shelf, id: &str) -> Result<Value, Refusal> {
        let found = shelf
            .held(&self.guilds[guild])
            .iter()
            .find(|entry| entry[shelf.id()] == id)
            .cloned()
            .ok_or_else(|| shelf.unknown())?;
        let held = self.guild_permissions(&self.me, guild);
        let is_own = found["user"]["id"] == self.me.as_str();

        if held & MANAGE_EXPRESSIONS != 0 || (is_own && held & CREATE_EXPRESSIONS != 0) {
            Ok(found)
        } else {
            Err(missing_permissions())
        }
    }

    pub(crate) fn expression_route(
        &mut self,
        call: &Call<'_>,
        guild: &str,
        shelf: Shelf,
        rest: &[&str],
    ) -> Option<Answer> {
        match (call.method, rest) {
            ("GET", []) if shelf == Shelf::Sound => {
                Some(Ok(json!({ "items": self.guilds[guild].sounds })))
            }
            ("GET", []) => Some(Ok(json!(shelf.held(&self.guilds[guild])))),
            ("GET", [id]) => Some(
                shelf
                    .held(&self.guilds[guild])
                    .iter()
                    .find(|entry| entry[shelf.id()] == *id)
                    .cloned()
                    .ok_or_else(|| shelf.unknown()),
            ),
            ("POST", []) => Some(self.add_expression(guild, shelf, call.body)),
            ("PATCH", [id]) => Some(self.edit_expression(guild, shelf, id, call.body)),
            ("DELETE", [id]) => Some(self.remove_expression(guild, shelf, id)),
            _ => None,
        }
    }

    fn add_expression(&mut self, guild: &str, shelf: Shelf, body: &Value) -> Answer {
        self.allowed_in(guild, CREATE_EXPRESSIONS)
            .or_else(|_| self.allowed_in(guild, MANAGE_EXPRESSIONS))?;
        Self::check_name(shelf, body)?;
        let file = Self::check_file(shelf, body)?;
        let found = &self.guilds[guild];
        let boosts = found.properties["premium_subscription_count"]
            .as_u64()
            .unwrap_or_default();

        if shelf.held(found).len() >= shelf.slots(boosts) {
            return Err(shelf.full());
        }

        let id = self.fresh_id();
        let user = self.users.get(&self.me).cloned().unwrap_or_default();
        let entry = match shelf {
            Shelf::Emoji => json!({
                "id": id, "name": body["name"], "roles": body["roles"].as_array().cloned().unwrap_or_default(),
                "require_colons": true, "managed": false, "animated": kind_of(&file) == "image/gif", "available": true, "user": user,
            }),
            Shelf::Sticker => json!({
                "id": id, "guild_id": guild, "name": body["name"], "description": body["description"], "tags": body["tags"],
                "type": STICKER_OF_SERVER, "available": true, "user": user,
                "format_type": match kind_of(&file) { "image/gif" => GIF, "image/apng" => APNG, _ => PNG },
            }),
            Shelf::Sound => json!({
                "sound_id": id, "guild_id": guild, "name": body["name"], "emoji_id": body["emoji_id"], "emoji_name": body["emoji_name"],
                "volume": body["volume"].as_f64().unwrap_or(LARGEST_VOLUME).clamp(0.0, LARGEST_VOLUME), "available": true,
                "user_id": self.me, "user": user,
            }),
        };
        self.uploads.insert(id, file);

        if let Some(found) = self.guilds.get_mut(guild) {
            shelf.held_mut(found).push(entry.clone());
        }

        self.shelf_changed(guild, shelf, "CREATE", &entry);

        Ok(entry)
    }

    fn shelf_changed(&mut self, guild: &str, shelf: Shelf, change: &str, entry: &Value) {
        let held = shelf.held(&self.guilds[guild]).clone();

        match shelf {
            Shelf::Emoji => self.emit(
                "GUILD_EMOJIS_UPDATE",
                json!({ "guild_id": guild, "emojis": held }),
            ),
            Shelf::Sticker => self.emit(
                "GUILD_STICKERS_UPDATE",
                json!({ "guild_id": guild, "stickers": held }),
            ),
            Shelf::Sound if change == "DELETE" => self.emit(
                "GUILD_SOUNDBOARD_SOUND_DELETE",
                json!({ "guild_id": guild, "sound_id": entry["sound_id"] }),
            ),
            Shelf::Sound => {
                self.emit(&format!("GUILD_SOUNDBOARD_SOUND_{change}"), entry.clone());
            }
        }
    }

    fn edit_expression(&mut self, guild: &str, shelf: Shelf, id: &str, body: &Value) -> Answer {
        let mut entry = self.may_change(guild, shelf, id)?;

        if body["name"].is_string() {
            Self::check_name(shelf, body)?;
        }

        for field in [
            "name",
            "description",
            "tags",
            "roles",
            "emoji_id",
            "emoji_name",
            "volume",
        ] {
            if entry.get(field).is_some()
                && let Some(value) = body.get(field)
            {
                entry[field] = value.clone();
            }
        }

        if let Some(found) = self.guilds.get_mut(guild)
            && let Some(kept) = shelf
                .held_mut(found)
                .iter_mut()
                .find(|kept| kept[shelf.id()] == id)
        {
            kept.clone_from(&entry);
        }

        self.shelf_changed(guild, shelf, "UPDATE", &entry);

        Ok(entry)
    }

    fn remove_expression(&mut self, guild: &str, shelf: Shelf, id: &str) -> Answer {
        let entry = self.may_change(guild, shelf, id)?;

        if let Some(found) = self.guilds.get_mut(guild) {
            shelf.held_mut(found).retain(|kept| kept[shelf.id()] != id);
        }

        self.uploads.remove(id);
        self.shelf_changed(guild, shelf, "DELETE", &entry);

        Ok(Value::Null)
    }
}
