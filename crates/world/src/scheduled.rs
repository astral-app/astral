use serde_json::{Value, json};

use crate::ids;
use crate::permissions::{CREATE_EVENTS, MANAGE_EVENTS};
use crate::rest::{Answer, Call, Refusal, invalid, missing_permissions, unknown};
use crate::state::{World, text};

const MEMBERS_ONLY: u64 = 2;
const NAME: usize = 100;
const DESCRIPTION: usize = 1000;
const PLACE: usize = 100;
const MOST: usize = 100;

const STAGE: u64 = 1;
const VOICE: u64 = 2;
const EXTERNAL: u64 = 3;

const SCHEDULED: u64 = 1;
const ACTIVE: u64 = 2;
const COMPLETED: u64 = 3;
const CANCELED: u64 = 4;

const KEPT: [&str; 10] = [
    "name",
    "description",
    "scheduled_start_time",
    "scheduled_end_time",
    "privacy_level",
    "entity_type",
    "channel_id",
    "entity_metadata",
    "image",
    "recurrence_rule",
];

fn required(field: &str) -> Refusal {
    invalid(field, "BASE_TYPE_REQUIRED", "This field is required")
}

fn unknown_event() -> Refusal {
    unknown(10070, "Guild Scheduled Event")
}

fn moment(event: &Value, field: &str) -> Option<i64> {
    event[field].as_str().map(ids::moment)
}

fn longest(event: &Value, field: &str, most: usize) -> Result<(), Refusal> {
    crate::limits::at_most(event, field, most)
}

impl World {
    pub(crate) fn event_route(
        &mut self,
        call: &Call<'_>,
        guild: &str,
        rest: &[&str],
    ) -> Option<Answer> {
        let me = self.me.clone();

        match (call.method, rest) {
            ("GET", []) => Some(Ok(self.scheduled_events(guild))),
            ("POST", []) => Some(self.schedule_event(guild, call.body)),
            ("GET", [event]) => Some(self.scheduled_event(guild, event)),
            ("PATCH", [event]) => Some(self.edit_event(guild, event, call.body)),
            ("DELETE", [event]) => Some(self.delete_event(guild, event)),
            ("GET", [event, "users"]) => Some(self.event_goers(guild, event)),
            ("PUT" | "DELETE", [event, "users", "@me"]) => {
                Some(self.attend(guild, event, &me, call.method == "PUT"))
            }
            _ => None,
        }
    }

    pub fn scheduled_events(&self, guild: &str) -> Value {
        self.guilds
            .get(guild)
            .into_iter()
            .flat_map(|found| found.events.keys())
            .map(|event| self.told_event(guild, event))
            .collect()
    }

    /// The events I am interested in, in every server.
    pub(crate) fn my_events(&self) -> Value {
        self.guilds
            .iter()
            .flat_map(|(guild, found)| {
                found
                    .goers
                    .iter()
                    .filter(|(_, goers)| goers.contains(&self.me))
                    .map(move |(event, _)| {
                        json!({ "guild_scheduled_event_id": event, "user_id": self.me, "guild_id": guild })
                    })
            })
            .collect()
    }

    fn told_event(&self, guild: &str, event: &str) -> Value {
        let found = &self.guilds[guild];
        let mut told = found.events.get(event).cloned().unwrap_or_default();
        told["user_count"] = json!(
            found
                .goers
                .get(event)
                .map_or(0, std::collections::BTreeSet::len)
        );
        told["creator"] = self
            .users
            .get(text(&told, "creator_id"))
            .cloned()
            .unwrap_or_default();

        told
    }

    fn scheduled_event(&self, guild: &str, event: &str) -> Answer {
        if self.guilds[guild].events.contains_key(event) {
            Ok(self.told_event(guild, event))
        } else {
            Err(unknown_event())
        }
    }

    fn may_change_event(&self, guild: &str, event: &str) -> Result<(), Refusal> {
        let found = self.guilds[guild]
            .events
            .get(event)
            .ok_or_else(unknown_event)?;
        let needed = if found["creator_id"] == self.me.as_str() {
            CREATE_EVENTS
        } else {
            MANAGE_EVENTS
        };
        let held = self.guild_permissions(&self.me, guild);

        if held & (needed | MANAGE_EVENTS) == 0 {
            return Err(missing_permissions());
        }

        Ok(())
    }

    fn check_event(&self, event: &Value, starts_anew: bool) -> Result<(), Refusal> {
        if text(event, "name").trim().is_empty() {
            return Err(required("name"));
        }

        longest(event, "name", NAME)?;
        longest(event, "description", DESCRIPTION)?;
        longest(&event["entity_metadata"], "location", PLACE)?;

        let start = moment(event, "scheduled_start_time")
            .ok_or_else(|| required("scheduled_start_time"))?;
        let end = moment(event, "scheduled_end_time");

        if starts_anew && start < self.now_ms {
            return Err(invalid(
                "scheduled_start_time",
                "GUILD_SCHEDULED_EVENT_SCHEDULE_PAST",
                "Cannot schedule event in the past.",
            ));
        }

        if end.is_some_and(|end| end <= start) {
            return Err(invalid(
                "scheduled_end_time",
                "GUILD_SCHEDULED_EVENT_END_TIME_BEFORE_START_TIME",
                "Cannot schedule event to end before it starts.",
            ));
        }

        match event["entity_type"].as_u64() {
            Some(EXTERNAL) if end.is_none() => Err(required("scheduled_end_time")),
            Some(EXTERNAL) if text(&event["entity_metadata"], "location").is_empty() => {
                Err(required("entity_metadata"))
            }
            Some(STAGE | VOICE) if !self.channels.contains_key(text(event, "channel_id")) => {
                Err(required("channel_id"))
            }
            Some(STAGE..=EXTERNAL) => Ok(()),
            _ => Err(required("entity_type")),
        }
    }

    fn schedule_event(&mut self, guild: &str, body: &Value) -> Answer {
        self.allowed_in(guild, CREATE_EVENTS)?;
        self.check_event(body, true)?;

        if self.guilds[guild].events.len() >= MOST {
            return Err(crate::rest::refuse(
                400,
                30038,
                "Maximum number of uncompleted guild scheduled events reached (100)",
            ));
        }

        let id = self.fresh_id();
        let mut event = json!({
            "id": id, "guild_id": guild, "creator_id": self.me, "status": SCHEDULED, "entity_id": null,
            "privacy_level": MEMBERS_ONLY, "sku_ids": [], "guild_scheduled_event_exceptions": [],
        });

        for field in KEPT {
            event[field] = body[field].clone();
        }

        event["privacy_level"] = json!(MEMBERS_ONLY);
        let me = self.me.clone();
        self.keep_event(guild, &id, event, "GUILD_SCHEDULED_EVENT_CREATE");
        self.attend(guild, &id, &me, true)?;

        Ok(self.told_event(guild, &id))
    }

    fn keep_event(&mut self, guild: &str, id: &str, event: Value, kind: &str) {
        if let Some(found) = self.guilds.get_mut(guild) {
            found.events.insert(id.to_owned(), event);
        }

        let told = self.told_event(guild, id);
        self.emit(kind, told);
    }

    fn edit_event(&mut self, guild: &str, id: &str, body: &Value) -> Answer {
        self.may_change_event(guild, id)?;
        let before = self.guilds[guild].events[id].clone();
        let mut event = before.clone();

        for field in KEPT {
            if !body[field].is_null() || (body.get(field).is_some() && field != "name") {
                event[field] = body[field].clone();
            }
        }

        let moved = event["scheduled_start_time"] != before["scheduled_start_time"];
        self.check_event(&event, moved)?;

        if let Some(status) = body["status"].as_u64() {
            let was = before["status"].as_u64().unwrap_or(SCHEDULED);

            if !matches!(
                (was, status),
                (SCHEDULED, SCHEDULED | ACTIVE | CANCELED) | (ACTIVE, ACTIVE | COMPLETED)
            ) {
                return Err(invalid(
                    "status",
                    "TRANSITION_INVALID",
                    "Invalid Guild Scheduled Event Status Transition",
                ));
            }

            event["status"] = json!(status);
        }

        self.keep_event(guild, id, event, "GUILD_SCHEDULED_EVENT_UPDATE");
        let told = self.told_event(guild, id);
        self.forget_finished(guild, id);

        Ok(told)
    }

    fn forget_finished(&mut self, guild: &str, id: &str) {
        let Some(found) = self.guilds.get_mut(guild) else {
            return;
        };

        if matches!(
            found
                .events
                .get(id)
                .and_then(|event| event["status"].as_u64()),
            Some(COMPLETED | CANCELED)
        ) {
            found.events.remove(id);
            found.goers.remove(id);
        }
    }

    fn delete_event(&mut self, guild: &str, id: &str) -> Answer {
        self.may_change_event(guild, id)?;
        let mut told = self.told_event(guild, id);
        told["status"] = json!(CANCELED);

        if let Some(found) = self.guilds.get_mut(guild) {
            found.events.remove(id);
            found.goers.remove(id);
        }

        self.emit("GUILD_SCHEDULED_EVENT_DELETE", told);

        Ok(Value::Null)
    }

    fn event_goers(&self, guild: &str, event: &str) -> Answer {
        self.scheduled_event(guild, event)?;

        Ok(self.guilds[guild]
            .goers
            .get(event)
            .into_iter()
            .flatten()
            .map(|user| {
                json!({ "guild_scheduled_event_id": event, "user_id": user, "user": self.users.get(user), "member": self.member(guild, user) })
            })
            .collect())
    }

    /// Marks someone as interested in an event, or no longer.
    pub(crate) fn attend(&mut self, guild: &str, event: &str, user: &str, goes: bool) -> Answer {
        let Some(found) = self
            .guilds
            .get_mut(guild)
            .filter(|found| found.events.contains_key(event))
        else {
            return Err(unknown_event());
        };

        let goers = found.goers.entry(event.to_owned()).or_default();
        let changed = if goes {
            goers.insert(user.to_owned())
        } else {
            goers.remove(user)
        };
        let told = json!({ "guild_scheduled_event_id": event, "user_id": user, "guild_id": guild });

        if changed {
            let kind = if goes {
                "GUILD_SCHEDULED_EVENT_USER_ADD"
            } else {
                "GUILD_SCHEDULED_EVENT_USER_REMOVE"
            };
            self.emit(kind, told.clone());
        }

        Ok(if goes { told } else { Value::Null })
    }

    /// What an event becomes by itself: those elsewhere start and end on time.
    fn due_status(event: &Value, now_ms: i64) -> Option<u64> {
        if event["entity_type"] != EXTERNAL {
            return None;
        }

        match event["status"].as_u64()? {
            SCHEDULED if moment(event, "scheduled_start_time")? <= now_ms => Some(ACTIVE),
            ACTIVE if moment(event, "scheduled_end_time")? <= now_ms => Some(COMPLETED),
            _ => None,
        }
    }

    pub(crate) fn keep_events(&mut self) {
        let due: Vec<(String, String, u64)> = self
            .guilds
            .iter()
            .flat_map(|(guild, found)| {
                found.events.iter().filter_map(|(id, event)| {
                    Some((
                        guild.clone(),
                        id.clone(),
                        Self::due_status(event, self.now_ms)?,
                    ))
                })
            })
            .collect();

        for (guild, id, status) in due {
            let mut event = self.guilds[&guild].events[&id].clone();
            event["status"] = json!(status);
            self.keep_event(&guild, &id, event, "GUILD_SCHEDULED_EVENT_UPDATE");
            self.forget_finished(&guild, &id);
        }
    }

    pub(crate) fn next_event_ms(&self) -> Option<i64> {
        self.guilds
            .values()
            .flat_map(|guild| guild.events.values())
            .filter(|event| event["entity_type"] == EXTERNAL)
            .filter_map(|event| {
                let field = if event["status"] == ACTIVE {
                    "scheduled_end_time"
                } else {
                    "scheduled_start_time"
                };

                moment(event, field)
            })
            .min()
    }
}
