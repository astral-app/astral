use astral_world::{Act, Part, VoiceState, World};
use serde_json::{Value, json};

use super::Deed;
use crate::chaos::SYSTEM_EVENTS;

const GREETING: &str = "hello there";
const HEART: &str = "❤️";
const PRESENCE: i64 = 3;
const VOICE_STATE: i64 = 4;
const REPLY: i64 = 19;
const JOINED: i64 = 7;
const UNKNOWN_MESSAGE: &str = "1300000000099999999";
const WEBHOOK: &str = "1300000000088888888";
const MUTED_MINUTES: i64 = 5;
const TIMERS: usize = 3;

pub const LINKS: [&str; 4] = [
    "https://example.com/a?b=c",
    "https://discord.com/channels/1/2/3",
    "http://example.com",
    "discord://-/settings",
];

/// The fields Discord leaves out of, or sends empty in, an event of one type.
pub struct Optional {
    pub absent: &'static [&'static str],
    pub null: &'static [&'static str],
}

pub fn optional(event: &str) -> Optional {
    let (absent, null): (&'static [&'static str], &'static [&'static str]) = match event {
        "MESSAGE_CREATE" => (
            &["/guild_id", "/member", "/referenced_message", "/nonce"],
            &[
                "/author/global_name",
                "/author/avatar",
                "/edited_timestamp",
                "/member/nick",
                "/referenced_message",
            ],
        ),
        "MESSAGE_UPDATE" => (
            &[
                "/author",
                "/content",
                "/member",
                "/embeds",
                "/attachments",
                "/mentions",
                "/guild_id",
                "/timestamp",
            ],
            &["/author/global_name", "/author/avatar"],
        ),
        "MESSAGE_REACTION_ADD" | "MESSAGE_REACTION_REMOVE" => (
            &["/guild_id", "/member", "/message_author_id"],
            &["/emoji/id", "/emoji/name"],
        ),
        "TYPING_START" => (&["/guild_id", "/member"], &[]),
        "PRESENCE_UPDATE" => (&["/guild_id", "/activities", "/client_status"], &[]),
        "VOICE_STATE_UPDATE" => (&["/member"], &["/channel_id"]),
        "GUILD_MEMBER_ADD" | "GUILD_MEMBER_UPDATE" => {
            (&["/nick", "/avatar"], &["/nick", "/avatar"])
        }
        _ => (&[], &[]),
    };

    Optional { absent, null }
}

fn event(kind: &str, data: Value) -> Value {
    json!({ "op": 0, "s": 1, "t": kind, "d": data })
}

fn changed(base: &Value, change: impl FnOnce(&mut Value)) -> Value {
    let mut copy = base.clone();
    change(&mut copy["d"]);

    copy
}

fn without(data: &mut Value, fields: &[&str]) {
    if let Some(object) = data.as_object_mut() {
        for field in fields {
            object.remove(*field);
        }
    }
}

fn shared(part: Part) -> Act {
    Act::Share {
        part,
        content: String::new(),
        reply: String::new(),
    }
}

fn messages(created: &Value, me: &Value) -> Vec<Value> {
    let data = &created["d"];
    let partial = json!({
        "id": data["id"], "channel_id": data["channel_id"], "guild_id": data["guild_id"], "embeds": [],
    });

    vec![
        changed(created, |data| without(data, &["guild_id", "member"])),
        changed(created, |data| data["author"] = me.clone()),
        changed(created, |data| data["author"]["bot"] = json!(true)),
        changed(created, |data| {
            data["webhook_id"] = json!(WEBHOOK);
            data["author"] = json!({ "id": WEBHOOK, "username": "Hook", "avatar": null, "discriminator": "0000", "bot": true });
            without(data, &["member"]);
        }),
        changed(created, |data| {
            data["content"] = json!("");
            data["attachments"] = json!([{
                "id": UNKNOWN_MESSAGE, "filename": "photo.png", "size": 1024, "width": 64, "height": 64,
                "url": "https://cdn.discordapp.com/attachments/1/2/photo.png",
                "proxy_url": "https://media.discordapp.net/attachments/1/2/photo.png", "content_type": "image/png",
            }]);
        }),
        changed(created, |data| {
            data["content"] = json!("");
            data["type"] = json!(JOINED);
        }),
        changed(created, |data| {
            data["type"] = json!(REPLY);
            data["referenced_message"] = Value::Null;
        }),
        event("MESSAGE_UPDATE", partial),
        event(
            "MESSAGE_DELETE",
            json!({ "id": UNKNOWN_MESSAGE, "channel_id": data["channel_id"], "guild_id": data["guild_id"] }),
        ),
        event(
            "MESSAGE_DELETE_BULK",
            json!({ "ids": [data["id"], UNKNOWN_MESSAGE], "channel_id": data["channel_id"], "guild_id": data["guild_id"] }),
        ),
    ]
}

/// Events shaped as Discord sends them, made by letting someone do things in a copy of `world`.
pub fn events(world: &World, channel: &str) -> Vec<Value> {
    let mut world = world.clone();
    world.take_events();
    let guild = world.guild_of(channel).unwrap_or_default();

    let Some(person) = world
        .users
        .keys()
        .find(|id| {
            **id != world.me
                && world
                    .guilds
                    .get(&guild)
                    .is_none_or(|found| found.members.contains_key(*id))
        })
        .cloned()
    else {
        return Vec::new();
    };

    let me = world.users.get(&world.me).cloned().unwrap_or_default();
    let written = world
        .act(
            &person,
            &guild,
            channel,
            Act::Message {
                content: GREETING.to_owned(),
                reply: String::new(),
            },
        )
        .unwrap_or_default();
    let message = written["id"].as_str().unwrap_or_default().to_owned();
    let emoji = HEART.to_owned();

    for act in [
        Act::Message {
            content: GREETING.to_owned(),
            reply: message.clone(),
        },
        Act::Message {
            content: format!("<@{}> {GREETING}", world.me),
            reply: String::new(),
        },
        shared(Part::Video),
        shared(Part::Voice),
        shared(Part::Sticker),
        shared(Part::Poll),
        shared(Part::File),
        shared(Part::Link),
        shared(Part::Forward),
        shared(Part::Boosted),
        Act::Edit {
            message: message.clone(),
            content: format!("{GREETING}!"),
        },
        Act::React {
            message: message.clone(),
            emoji: emoji.clone(),
        },
        Act::Unreact {
            message: message.clone(),
            emoji,
        },
        Act::Typing,
        Act::Presence {
            status: "idle".to_owned(),
            activities: Vec::new(),
        },
        Act::Nickname {
            name: "Nick".to_owned(),
        },
        Act::Timeout {
            minutes: MUTED_MINUTES,
        },
        Act::Voice(VoiceState {
            voice: channel.to_owned(),
            stream: false,
            muted: false,
            ..VoiceState::default()
        }),
        Act::Voice(VoiceState {
            voice: String::new(),
            stream: false,
            muted: false,
            ..VoiceState::default()
        }),
        Act::Delete { message },
        Act::Leave,
        Act::Join {
            name: String::new(),
        },
    ] {
        let _ = world.act(&person, &guild, channel, act);
    }

    let mut found: Vec<Value> = world
        .take_events()
        .into_iter()
        .filter(|event| event["t"].is_string())
        .collect();
    let created = found
        .iter()
        .find(|event| event["t"] == "MESSAGE_CREATE")
        .cloned();
    found.extend(created.iter().flat_map(|created| messages(created, &me)));
    let unseen = found
        .iter()
        .find(|event| event["t"] == "MESSAGE_REACTION_ADD")
        .map(|added| changed(added, |data| data["message_id"] = json!(UNKNOWN_MESSAGE)));
    found.extend(unseen);

    if let Some(described) = world.channels.get(channel) {
        for kind in ["CHANNEL_CREATE", "CHANNEL_UPDATE", "CHANNEL_DELETE"] {
            found.push(event(kind, described.clone()));
        }
    }

    found
}

/// What Discord sends when you join a voice channel, call someone, leave, or change your status.
pub fn sent(world: &World, channel: &str) -> Vec<Deed> {
    let voice = |guild: Value, channel: Value, video: bool| Deed::Sent {
        op: VOICE_STATE,
        data: json!({
            "guild_id": guild, "channel_id": channel, "self_mute": false, "self_deaf": false,
            "self_video": video, "flags": 2,
        }),
    };

    let guild = json!(world.guild_of(channel).unwrap_or_default());

    vec![
        voice(guild.clone(), json!(channel), false),
        voice(Value::Null, json!(channel), false),
        voice(Value::Null, json!(channel), true),
        voice(guild, Value::Null, false),
        Deed::Sent {
            op: PRESENCE,
            data: json!({ "status": "idle", "since": 0, "activities": [], "afk": false }),
        },
    ]
}

pub fn first_deeds(events: &[Value]) -> Vec<Vec<Deed>> {
    let heard = events.iter().map(|event| {
        vec![Deed::Gateway {
            event: event.clone(),
        }]
    });
    let system = SYSTEM_EVENTS.iter().map(|event| {
        vec![Deed::System {
            event: (*event).to_owned(),
        }]
    });
    let said = core::iter::once(vec![Deed::Say {
        text: GREETING.to_owned(),
    }]);
    let timers = (0..TIMERS).map(|nth| vec![Deed::Timer { nth }]);

    let unstored = core::iter::once(vec![Deed::Unstored]);

    heard
        .chain(system)
        .chain(said)
        .chain(timers)
        .chain(unstored)
        .collect()
}
