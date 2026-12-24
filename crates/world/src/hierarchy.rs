use std::cmp::Reverse;

use serde_json::Value;

use crate::ids;
use crate::permissions::{ADMINISTRATOR, bits};
use crate::rest::{Refusal, missing_permissions, refuse, unknown};
use crate::state::{World, text};

type Rank = (i64, Reverse<u64>);

const OWNER_RANK: Rank = (i64::MAX, Reverse(0));
const NO_RANK: Rank = (0, Reverse(u64::MAX));

fn rank_of(role: &Value) -> Rank {
    (
        role["position"].as_i64().unwrap_or_default(),
        Reverse(ids::number(text(role, "id"))),
    )
}

fn invalid_role() -> Refusal {
    refuse(400, 50028, "Invalid Role")
}

fn allowed(is_allowed: bool) -> Result<(), Refusal> {
    if is_allowed {
        Ok(())
    } else {
        Err(missing_permissions())
    }
}

impl World {
    pub(crate) fn owns(&self, guild: &str, user: &str) -> bool {
        let previewing = self.viewing_as.is_some() && user == self.me;

        !previewing
            && self
                .guilds
                .get(guild)
                .is_some_and(|found| found.properties["owner_id"] == user)
    }

    pub(crate) fn rank(&self, guild: &str, user: &str) -> Rank {
        if self.owns(guild, user) {
            return OWNER_RANK;
        }

        let Some(found) = self.guilds.get(guild) else {
            return NO_RANK;
        };

        self.worn_roles(guild, user)
            .iter()
            .filter_map(|role| found.roles.get(role))
            .chain(found.roles.get(guild))
            .map(rank_of)
            .max()
            .unwrap_or(NO_RANK)
    }

    pub(crate) fn outranks(&self, guild: &str, user: &str) -> Result<(), Refusal> {
        allowed(self.rank(guild, &self.me) > self.rank(guild, user))
    }

    pub(crate) fn above_role(&self, guild: &str, role: &str) -> Result<(), Refusal> {
        let Some(found) = self.guilds.get(guild).and_then(|own| own.roles.get(role)) else {
            return Err(unknown(10011, "Role"));
        };

        allowed(self.rank(guild, &self.me) > rank_of(found))
    }

    pub(crate) fn may_hand_out(&self, guild: &str, role: &str) -> Result<(), Refusal> {
        self.above_role(guild, role)?;
        self.is_own_role(guild, role)
    }

    pub(crate) fn is_own_role(&self, guild: &str, role: &str) -> Result<(), Refusal> {
        let is_managed = self.guilds[guild].roles[role]["managed"] == true;

        if role == guild || is_managed {
            Err(invalid_role())
        } else {
            Ok(())
        }
    }

    pub(crate) fn may_wear(&self, guild: &str, user: &str, roles: &Value) -> Result<(), Refusal> {
        let wanted: Vec<&str> = roles
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let worn = self.worn_roles(guild, user);
        let added = wanted
            .iter()
            .copied()
            .filter(|role| !worn.iter().any(|known| known == role));
        let removed = worn
            .iter()
            .map(String::as_str)
            .filter(|role| !wanted.contains(role));

        for role in added.chain(removed) {
            self.may_hand_out(guild, role)?;
        }

        Ok(())
    }

    pub(crate) fn may_grant(
        &self,
        guild: &str,
        before: &Value,
        after: &Value,
    ) -> Result<(), Refusal> {
        if after.is_null() {
            return Ok(());
        }

        let changed = bits(before) ^ bits(after);

        allowed(changed & !self.guild_permissions(&self.me, guild) == 0)
    }

    pub(crate) fn may_time_out(&self, guild: &str, user: &str) -> Result<(), Refusal> {
        self.outranks(guild, user)?;

        allowed(self.guild_permissions(user, guild) & ADMINISTRATOR == 0)
    }
}
