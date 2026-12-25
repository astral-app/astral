use serde_json::{Value, json};

use crate::ids;
use crate::permissions::{CREATE_INVITES, MANAGE_CHANNELS, MANAGE_GUILD};
use crate::rest::{Answer, Call, Refusal, unknown};
use crate::state::{World, text};

/// The invite the simulated Discord's own server always has.
const STANDING: &str = "studio";
const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: u32 = 8;
const USUAL_AGE_SECONDS: i64 = 86_400;

fn unknown_invite() -> Refusal {
    unknown(10006, "Invite")
}

fn code_of(id: &str) -> String {
    let base = LETTERS.len() as u64;
    let mixed = ids::number(id).wrapping_mul(0x9e37_79b9_7f4a_7c15);

    (0..CODE_LENGTH)
        .map(|place| char::from(LETTERS[(mixed / base.pow(place) % base) as usize]))
        .collect()
}

impl World {
    fn expired(&self, invite: &Value) -> bool {
        let used_up = invite["max_uses"]
            .as_u64()
            .is_some_and(|most| most > 0 && invite["uses"].as_u64().unwrap_or(0) >= most);

        used_up
            || invite["expires_at"]
                .as_str()
                .is_some_and(|end| ids::moment(end) <= self.now_ms)
    }

    fn standing_invite(&self) -> Option<Value> {
        let channel = self.order.iter().find(|id| {
            self.channels
                .get(*id)
                .is_some_and(|channel| channel["type"] == 0)
        })?;

        Some(self.described_invite(STANDING, channel, 0, 0, None))
    }

    fn found_invite(&self, code: &str) -> Result<Value, Refusal> {
        self.invites
            .get(code)
            .filter(|invite| {
                !self.expired(invite) && self.channels.contains_key(text(invite, "channel_id"))
            })
            .cloned()
            .or_else(|| (code == STANDING).then(|| self.standing_invite()).flatten())
            .ok_or_else(unknown_invite)
    }

    fn described_invite(
        &self,
        code: &str,
        channel: &str,
        max_age: i64,
        max_uses: u64,
        expires: Option<i64>,
    ) -> Value {
        let found = &self.channels[channel];
        let guild = text(found, "guild_id");

        json!({
            "code": code, "type": 0, "channel_id": channel, "guild_id": guild,
            "expires_at": expires.map(ids::timestamp), "max_age": max_age, "max_uses": max_uses, "uses": 0, "temporary": false,
            "created_at": ids::timestamp(self.now_ms),
            "inviter": self.users.get(&self.me),
            "channel": { "id": channel, "name": found["name"], "type": found["type"] },
            "guild": self.guilds.get(guild).map(|found| found.properties.clone()),
        })
    }

    pub(crate) fn create_invite(&mut self, channel: &str, body: &Value) -> Answer {
        self.require(channel, CREATE_INVITES)?;
        let max_age = body["max_age"].as_i64().unwrap_or(USUAL_AGE_SECONDS);
        let max_uses = body["max_uses"].as_u64().unwrap_or(0);
        let me = self.me.clone();

        if body["unique"] != true
            && let Some(known) = self.invites.values().find(|invite| {
                invite["channel_id"] == channel
                    && invite["max_age"] == max_age
                    && invite["max_uses"] == max_uses
                    && invite["inviter"]["id"] == me.as_str()
                    && !self.expired(invite)
            })
        {
            return Ok(known.clone());
        }

        let code = code_of(&self.fresh_id());
        let expires = (max_age > 0).then(|| self.now_ms + max_age * 1000);
        let invite = self.described_invite(&code, channel, max_age, max_uses, expires);
        self.invites.insert(code, invite.clone());
        self.emit("INVITE_CREATE", invite.clone());

        Ok(invite)
    }

    pub(crate) fn invite_route(&mut self, call: &Call<'_>, code: &str) -> Option<Answer> {
        match call.method {
            "GET" => Some(self.found_invite(code).map(|mut invite| {
                if call.query("with_counts") == Some("true")
                    && let Some(guild) = self.guilds.get(text(&invite, "guild_id"))
                {
                    invite["approximate_member_count"] = json!(guild.member_count);
                    invite["approximate_presence_count"] = json!(guild.online);
                }

                invite
            })),
            "POST" => Some(self.found_invite(code).map(|mut invite| {
                invite["new_member"] = json!(false);
                invite
            })),
            "DELETE" => Some(self.revoke_invite(code)),
            _ => None,
        }
    }

    fn revoke_invite(&mut self, code: &str) -> Answer {
        let invite = self.found_invite(code)?;
        let channel = text(&invite, "channel_id").to_owned();
        let guild = text(&invite, "guild_id").to_owned();

        self.require(&channel, MANAGE_CHANNELS)
            .or_else(|_| self.allowed_in(&guild, MANAGE_GUILD))?;
        self.invites.remove(code);
        self.emit(
            "INVITE_DELETE",
            json!({ "code": code, "channel_id": channel, "guild_id": guild }),
        );

        Ok(invite)
    }

    pub fn invites_to(&self, field: &str, id: &str) -> Vec<Value> {
        self.invites
            .values()
            .filter(|invite| invite[field] == id && !self.expired(invite))
            .cloned()
            .collect()
    }

    pub(crate) fn channel_invites(&self, channel: &str) -> Answer {
        self.require(channel, MANAGE_CHANNELS)?;

        Ok(Value::Array(self.invites_to("channel_id", channel)))
    }

    pub(crate) fn server_invites(&self, guild: &str) -> Answer {
        self.allowed_in(guild, MANAGE_GUILD)?;

        Ok(Value::Array(self.invites_to("guild_id", guild)))
    }
}
