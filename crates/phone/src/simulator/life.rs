use astral_mirror::{
    Choice, ChoiceOption, Clock, EVENT_NEXT, EVENT_START, EVENT_STARTS, EventDraft, Listed,
    SERVER_ID,
};
use astral_world::ids;
use serde_json::{Value, json};

use super::{CHOICE, Simulator};

/// Picked files with this request or a later one are for the phone itself, not for an addon.
const OWN_PICKS: u64 = 1 << 40;
const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
const SHELVES: [&str; 2] = ["emojis", "stickers"];
const MINUTE_MS: i64 = 60_000;
const FEW_LOGGED: usize = 50;
const TAKEN_WEBHOOK_NAME: &str = "Captain Hook";
const SCHEDULED: u64 = 1;

const EVENTS: &str = "events";
const AUDIT: &str = "server.audit";
const INVITES: &str = "server.invites";
const WEBHOOKS: &str = "server.integrations.webhooks";
const EMOJI: &str = "server.emoji";
const STICKERS: &str = "server.stickers";

const DEEDS: [(u64, &str, &str); 41] = [
    (1, "Update Server", "updated the server"),
    (10, "Create Channel", "created a channel"),
    (11, "Update Channel", "updated a channel"),
    (12, "Delete Channel", "removed a channel"),
    (20, "Kick Member", "kicked"),
    (22, "Ban Member", "banned"),
    (23, "Unban Member", "removed the ban for"),
    (24, "Update Member", "updated"),
    (25, "Update Member Roles", "updated roles for"),
    (30, "Create Role", "created a role"),
    (31, "Update Role", "updated a role"),
    (32, "Delete Role", "removed a role"),
    (40, "Create Invite", "created an invite"),
    (42, "Delete Invite", "deleted an invite"),
    (50, "Create Webhook", "created a webhook"),
    (51, "Update Webhook", "updated a webhook"),
    (52, "Delete Webhook", "removed a webhook"),
    (60, "Create Emoji", "added an emoji"),
    (61, "Update Emoji", "updated an emoji"),
    (62, "Delete Emoji", "removed an emoji"),
    (72, "Delete Messages", "deleted a message by"),
    (73, "Bulk Delete Messages", "deleted messages"),
    (74, "Pin Message", "pinned a message by"),
    (75, "Unpin Message", "unpinned a message by"),
    (83, "Start Stage", "started a stage"),
    (84, "Update Stage", "updated a stage"),
    (85, "End Stage", "ended a stage"),
    (90, "Create Sticker", "created a sticker"),
    (91, "Update Sticker", "updated a sticker"),
    (92, "Delete Sticker", "removed a sticker"),
    (100, "Create Event", "scheduled an event"),
    (101, "Update Event", "updated an event"),
    (102, "Cancel Event", "canceled an event"),
    (110, "Create Thread", "created a thread"),
    (111, "Update Thread", "updated a thread"),
    (112, "Delete Thread", "deleted a thread"),
    (130, "Create Soundboard Sound", "added a sound"),
    (131, "Update Soundboard Sound", "updated a sound"),
    (132, "Delete Soundboard Sound", "removed a sound"),
    (
        121,
        "Update Command Permissions",
        "updated command permissions",
    ),
    (140, "Create AutoMod Rule", "created an AutoMod rule"),
];

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

fn option(id: &str, name: &str) -> ChoiceOption {
    ChoiceOption {
        id: id.to_owned(),
        name: name.to_owned(),
        ..ChoiceOption::default()
    }
}

fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

impl Simulator {
    fn clock(&self) -> Clock {
        Clock {
            now_ms: self.now_ms as i64,
            offset_minutes: self.offset_minutes,
        }
    }

    /// What the server holds of the kind the shown page lists.
    pub(super) fn listed(&self) -> Vec<Listed> {
        let route = self.route().unwrap_or_default();
        let Some(guild) = self.server.guilds.get(SERVER_ID) else {
            return Vec::new();
        };

        match route {
            EVENTS => self
                .client
                .scheduled_events(SERVER_ID)
                .as_array()
                .into_iter()
                .flatten()
                .map(|event| self.listed_event(event))
                .collect(),
            AUDIT => self.logged_deeds(&guild.audit),
            INVITES => self
                .server
                .invites_to("guild_id", SERVER_ID)
                .iter()
                .map(|invite| self.listed_invite(invite))
                .collect(),
            WEBHOOKS => guild
                .webhooks
                .values()
                .map(|webhook| Listed {
                    id: text(webhook, "id").to_owned(),
                    name: text(webhook, "name").to_owned(),
                    detail: format!("#{}", self.channel_name(text(webhook, "channel_id"))),
                    icon: "res://rn_default_avatar_1".to_owned(),
                    is_face: true,
                })
                .collect(),
            EMOJI => self.listed_shelf("emojis", &guild.emojis),
            STICKERS => self.listed_shelf("stickers", &guild.stickers),
            _ => Vec::new(),
        }
    }

    fn channel_name(&self, channel: &str) -> String {
        self.client
            .channels
            .get(channel)
            .map(|found| text(found, "name").to_owned())
            .unwrap_or_default()
    }

    fn listed_event(&self, event: &Value) -> Listed {
        let clock = self.clock();
        let at = ids::moment(text(event, "scheduled_start_time"));
        let going = self
            .client
            .guilds
            .get(SERVER_ID)
            .and_then(|guild| guild.goers.get(text(event, "id")))
            .map_or(0, |goers| goers.len() as u64);
        let place = event["channel_id"].as_str().map_or_else(
            || text(&event["entity_metadata"], "location").to_owned(),
            |channel| self.channel_name(channel),
        );
        let when = if event["status"] == SCHEDULED {
            format!("{} at {}", clock.brief(at), clock.time(at))
        } else {
            "Happening now".to_owned()
        };

        Listed {
            id: text(event, "id").to_owned(),
            name: text(event, "name").to_owned(),
            detail: format!(
                "{when} · {place} · {}",
                counted(going, "person interested", "people interested")
            ),
            icon: "res://ic_mana_calendar".to_owned(),
            is_face: false,
        }
    }

    fn listed_invite(&self, invite: &Value) -> Listed {
        let uses = invite["uses"].as_u64().unwrap_or_default();
        let ends = invite["expires_at"]
            .as_str()
            .map_or("Never expires".to_owned(), |end| {
                format!("Expires {}", self.clock().short(ids::moment(end)))
            });

        Listed {
            id: text(invite, "code").to_owned(),
            name: text(invite, "code").to_owned(),
            detail: format!(
                "#{} · {} · {ends}",
                self.channel_name(text(invite, "channel_id")),
                counted(uses, "use", "uses")
            ),
            icon: "res://ic_mana_group_plus".to_owned(),
            is_face: false,
        }
    }

    fn listed_shelf(&self, shelf: &str, held: &[Value]) -> Vec<Listed> {
        held.iter()
            .map(|entry| {
                let id = text(entry, "id");

                Listed {
                    id: id.to_owned(),
                    name: if shelf == "emojis" {
                        format!(":{}:", text(entry, "name"))
                    } else {
                        text(entry, "name").to_owned()
                    },
                    detail: self.client.person(text(&entry["user"], "id")).name,
                    icon: format!("https://cdn.discordapp.com/{shelf}/{id}.png"),
                    is_face: false,
                }
            })
            .collect()
    }

    fn logged_deeds(&self, audit: &[Value]) -> Vec<Listed> {
        let wanted = self
            .answers
            .get(crate::pages::AUDIT_CHIP)
            .map(String::as_str)
            .unwrap_or_default();
        let action = DEEDS
            .iter()
            .find(|(_, name, _)| *name == wanted)
            .map(|(kind, ..)| *kind);

        audit
            .iter()
            .rev()
            .filter(|entry| action.is_none_or(|action| entry["action_type"] == action))
            .take(FEW_LOGGED)
            .map(|entry| {
                let deed = DEEDS
                    .iter()
                    .find(|(kind, ..)| entry["action_type"] == *kind)
                    .map_or("changed something", |(_, _, deed)| *deed);
                let target = text(entry, "target_id");
                let named = self
                    .client
                    .users
                    .contains_key(target)
                    .then(|| self.client.person(target).name)
                    .or_else(|| {
                        entry["changes"]
                            .as_array()?
                            .iter()
                            .find(|change| change["key"] == "name")
                            .and_then(|change| {
                                change["new_value"]
                                    .as_str()
                                    .or_else(|| change["old_value"].as_str())
                            })
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
                let person = self.client.person(text(entry, "user_id"));
                let when = self.clock().spoken(ids::created_at(text(entry, "id")));
                let reason = entry["reason"]
                    .as_str()
                    .map(|reason| format!(" · {reason}"))
                    .unwrap_or_default();

                Listed {
                    id: text(entry, "id").to_owned(),
                    name: format!("{} {deed} {named}", person.name)
                        .trim_end()
                        .to_owned(),
                    detail: format!("{when}{reason}"),
                    icon: astral_mirror::avatar_uri(&person).to_owned(),
                    is_face: true,
                }
            })
            .collect()
    }

    pub(super) fn event_draft(&mut self) -> &mut EventDraft {
        self.event.get_or_insert_with(|| EventDraft {
            after_minutes: EVENT_STARTS[0].1,
            ..EventDraft::default()
        })
    }

    /// Takes a step in making a server event: where it is, when it starts, and the event itself.
    pub(super) fn plan_event(&mut self, step: &str) {
        if step != EVENT_NEXT {
            if let Some(minutes) = step.strip_prefix(EVENT_START) {
                self.event_draft().after_minutes = minutes.parse().unwrap_or_default();
            } else {
                step.clone_into(&mut self.event_draft().place);
            }

            return;
        }

        let Some(draft) = self.event.clone().filter(|draft| !draft.place.is_empty()) else {
            self.open("server.event.required");
            return;
        };

        if !draft.details {
            self.event_draft().details = true;
            return;
        }

        if draft.name.trim().is_empty() || (draft.is_elsewhere() && draft.location.is_empty()) {
            self.effects
                .push(json!({ "kind": "tooltip", "text": "This field is required" }));
            return;
        }

        let start = self.now_ms as i64 + draft.after_minutes * MINUTE_MS;
        let mut body = json!({
            "name": draft.name.trim(), "description": draft.about, "privacy_level": 2,
            "scheduled_start_time": ids::timestamp(start),
        });

        if draft.is_elsewhere() {
            body["entity_type"] = json!(3);
            body["entity_metadata"] = json!({ "location": draft.location });
            body["scheduled_end_time"] = json!(ids::timestamp(start + 120 * MINUTE_MS));
        } else {
            body["entity_type"] = json!(2);
            body["channel_id"] = json!(self.client.order.iter().find(|id| {
                self.client
                    .channels
                    .get(*id)
                    .is_some_and(|channel| channel["type"] == super::VOICE_CHANNEL)
            }));
        }

        let answer = self.discord_request(
            "POST",
            &format!("/guilds/{SERVER_ID}/scheduled-events"),
            &body,
        );

        if answer.is_some_and(|answer| answer.status < 300) {
            self.event = None;
            self.back();
        }
    }

    /// Offers what can be done with something a server page lists.
    pub(super) fn press_listed(&mut self, entry: &str) {
        let route = self.route().unwrap_or_default();
        let options = match route {
            EVENTS => {
                let goes = self
                    .client
                    .guilds
                    .get(SERVER_ID)
                    .and_then(|guild| guild.goers.get(entry))
                    .is_some_and(|goers| goers.contains(&self.client.me));
                let is_planned = self
                    .client
                    .guilds
                    .get(SERVER_ID)
                    .and_then(|guild| guild.events.get(entry))
                    .is_some_and(|event| event["status"] == SCHEDULED);
                let mut options = vec![option(
                    if goes { "leave" } else { "join" },
                    if goes { "Not Interested" } else { "Interested" },
                )];

                if is_planned {
                    options.push(option("start", "Start Event"));
                    options.push(option("delete", "Cancel Event"));
                } else {
                    options.push(option("end", "End Event"));
                }

                options
            }
            WEBHOOKS => vec![
                option("copy", "Copy Webhook URL"),
                option("delete", "Delete Webhook"),
            ],
            INVITES => vec![
                option("copy", "Copy Invite Link"),
                option("delete", "Revoke Invite"),
            ],
            EMOJI => vec![option("delete", "Delete Emoji")],
            STICKERS => vec![option("delete", "Delete Sticker")],
            _ => return,
        };
        let title = self
            .listed()
            .into_iter()
            .find(|listed| listed.id == entry)
            .map(|listed| listed.name)
            .unwrap_or_default();

        self.listed_asked = Some(entry.to_owned());
        self.reordering = Some(Choice {
            title,
            options,
            ..Choice::default()
        });
        self.open(CHOICE);
    }

    pub(super) fn act_on_listed(&mut self, entry: &str, picked: &str) {
        let route = self.route().unwrap_or_default();
        let server = format!("/guilds/{SERVER_ID}");

        match (route, picked) {
            (EVENTS, "join" | "leave") => {
                let method = if picked == "join" { "PUT" } else { "DELETE" };
                self.discord_request(
                    method,
                    &format!("{server}/scheduled-events/{entry}/users/@me"),
                    &json!({}),
                );
            }
            (EVENTS, "start" | "end") => {
                let status = if picked == "start" { 2 } else { 3 };
                self.discord_request(
                    "PATCH",
                    &format!("{server}/scheduled-events/{entry}"),
                    &json!({ "status": status }),
                );
            }
            (EVENTS, _) => {
                self.discord_request(
                    "DELETE",
                    &format!("{server}/scheduled-events/{entry}"),
                    &Value::Null,
                );
            }
            (WEBHOOKS, "copy") => {
                let url = self
                    .server
                    .guilds
                    .get(SERVER_ID)
                    .and_then(|guild| guild.webhooks.get(entry))
                    .map(|webhook| text(webhook, "url").to_owned())
                    .unwrap_or_default();
                self.copy(&url);
            }
            (WEBHOOKS, _) => {
                self.discord_request("DELETE", &format!("/webhooks/{entry}"), &Value::Null);
            }
            (INVITES, "copy") => self.copy(&format!("https://discord.gg/{entry}")),
            (INVITES, _) => {
                self.discord_request("DELETE", &format!("/invites/{entry}"), &Value::Null);
            }
            (EMOJI, _) => {
                self.discord_request("DELETE", &format!("{server}/emojis/{entry}"), &Value::Null);
            }
            (STICKERS, _) => {
                self.discord_request(
                    "DELETE",
                    &format!("{server}/stickers/{entry}"),
                    &Value::Null,
                );
            }
            _ => {}
        }

        self.stale = true;
    }

    pub(super) fn add_webhook(&mut self) {
        let path = format!("/channels/{}/webhooks", self.channel);
        self.discord_request("POST", &path, &json!({ "name": TAKEN_WEBHOOK_NAME }));
    }

    /// Asks for the picture of a new emoji or sticker.
    pub(super) fn ask_expression(&mut self, shelf: &str) {
        let place = SHELVES.iter().position(|known| *known == shelf);
        self.effects.push(json!({
            "kind": "pickFile",
            "request": OWN_PICKS + place.unwrap_or_default() as u64,
            "extensions": PICTURES,
        }));
    }

    /// Takes a file the phone itself asked for. Those of addons are left to them.
    pub(super) fn takes_file(&mut self, answer: &Value) -> bool {
        let Some(shelf) = answer["request"]
            .as_u64()
            .filter(|_| answer["kind"] == "pickFile")
            .and_then(|request| request.checked_sub(OWN_PICKS))
            .and_then(|place| SHELVES.get(usize::try_from(place).ok()?))
        else {
            return false;
        };

        let (name, data) = (text(answer, "name"), text(answer, "data"));

        if data.is_empty() {
            return true;
        }

        let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "png"));
        let mut word: String = stem
            .chars()
            .map(|letter| {
                if letter.is_ascii_alphanumeric() {
                    letter
                } else {
                    '_'
                }
            })
            .take(30)
            .collect();

        if word.len() < 2 {
            word.push_str("_1");
        }

        let kind = match extension.to_lowercase().as_str() {
            "gif" => "image/gif",
            "webp" => "image/webp",
            "jpg" | "jpeg" => "image/jpeg",
            _ => "image/png",
        };
        let field = if *shelf == "emojis" { "image" } else { "file" };
        let mut body = json!({ "name": word, "description": "", "tags": "smile" });
        body[field] = json!(format!("data:{kind};base64,{data}"));
        self.discord_request("POST", &format!("/guilds/{SERVER_ID}/{shelf}"), &body);
        self.stale = true;

        true
    }

    /// Plays the soundboard sounds of the call I am in.
    pub(super) fn hear_sound(&mut self, event: &Value) {
        let data = &event["d"];

        if event["t"] != "VOICE_CHANNEL_EFFECT_SEND"
            || data["sound_id"].is_null()
            || self.client.voice_of(&self.client.me) != data["channel_id"].as_str()
        {
            return;
        }

        let id = text(data, "sound_id");
        let file = self
            .server
            .uploads
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("https://cdn.discordapp.com/soundboard-sounds/{id}"));
        self.effects.push(json!({
            "kind": "sound", "volume": data["sound_volume"], "path": file,
        }));
    }
}
