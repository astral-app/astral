use std::collections::BTreeSet;

use astral_mirror::SERVER_ID;
use astral_world::{Dice, Page, World, is_thread};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const NOW: i64 = 1_797_310_000_000;
const STEPS: usize = 60;
const SEEDS: u64 = 40;
const STEPS_UNTIL_NOTICED: usize = 400;
const PAGE: usize = 100;
const EPHEMERAL: u64 = 1 << 6;

const REQUESTS: [(&str, &str, &str); 45] = [
    (
        "POST",
        "/channels/{chat}/messages",
        r#"{"content":"hello {n}"}"#,
    ),
    (
        "POST",
        "/channels/{chat}/messages",
        r#"{"content":"hey <@{person}> {n}"}"#,
    ),
    (
        "POST",
        "/channels/{chat}/messages",
        r#"{"content":"yes {n}","message_reference":{"message_id":"{message}","channel_id":"{chat}"}}"#,
    ),
    (
        "POST",
        "/channels/{chat}/messages",
        r#"{"poll":{"question":{"text":"Tea?"},"answers":[{"poll_media":{"text":"Yes"}},{"poll_media":{"text":"No"}}],"duration":24,"allow_multiselect":true,"layout_type":1}}"#,
    ),
    (
        "PATCH",
        "/channels/{chat}/messages/{own}",
        r#"{"content":"changed {n}"}"#,
    ),
    ("DELETE", "/channels/{chat}/messages/{message}", "null"),
    (
        "POST",
        "/channels/{chat}/messages/bulk-delete",
        r#"{"messages":["{message}","{another}"]}"#,
    ),
    (
        "PUT",
        "/channels/{chat}/messages/{message}/reactions/%F0%9F%94%A5/@me",
        "null",
    ),
    (
        "DELETE",
        "/channels/{chat}/messages/{message}/reactions/%F0%9F%94%A5/@me",
        "null",
    ),
    (
        "DELETE",
        "/channels/{chat}/messages/{message}/reactions",
        "null",
    ),
    (
        "PUT",
        "/channels/{chat}/polls/{poll}/answers/@me",
        r#"{"answer_ids":[1]}"#,
    ),
    (
        "PUT",
        "/channels/{chat}/polls/{poll}/answers/@me",
        r#"{"answer_ids":[]}"#,
    ),
    ("POST", "/channels/{chat}/polls/{poll}/expire", "null"),
    ("PUT", "/channels/{chat}/messages/pins/{message}", "null"),
    ("DELETE", "/channels/{chat}/messages/pins/{message}", "null"),
    (
        "POST",
        "/channels/{chat}/messages/{message}/ack",
        r#"{"token":null}"#,
    ),
    (
        "POST",
        "/channels/{chat}/messages/{message}/threads",
        r#"{"name":"from a message {n}"}"#,
    ),
    (
        "POST",
        "/channels/{chat}/threads",
        r#"{"name":"on its own {n}","type":11}"#,
    ),
    (
        "PATCH",
        "/channels/{thread}",
        r#"{"name":"renamed {n}","archived":false}"#,
    ),
    ("PATCH", "/channels/{thread}", r#"{"archived":true}"#),
    ("DELETE", "/channels/{thread}", "null"),
    (
        "PATCH",
        "/channels/{chat}",
        r#"{"topic":"about {n}","rate_limit_per_user":0}"#,
    ),
    (
        "POST",
        "/guilds/{server}/channels",
        r#"{"name":"new-{n}","type":0}"#,
    ),
    ("DELETE", "/channels/{made}", "null"),
    (
        "PATCH",
        "/guilds/{server}",
        r#"{"description":"a place {n}"}"#,
    ),
    (
        "POST",
        "/guilds/{server}/roles",
        r#"{"name":"Role {n}","color":255}"#,
    ),
    (
        "PATCH",
        "/guilds/{server}/roles/{role}",
        r#"{"name":"Renamed {n}"}"#,
    ),
    ("DELETE", "/guilds/{server}/roles/{role}", "null"),
    (
        "PUT",
        "/guilds/{server}/members/{person}/roles/{role}",
        "null",
    ),
    (
        "PATCH",
        "/guilds/{server}/members/@me",
        r#"{"nick":"Me {n}"}"#,
    ),
    (
        "PUT",
        "/guilds/{server}/bans/{person}",
        r#"{"delete_message_seconds":0}"#,
    ),
    ("DELETE", "/guilds/{server}/emojis/{emoji}", "null"),
    ("DELETE", "/guilds/{server}/stickers/{sticker}", "null"),
    (
        "POST",
        "/guilds/{server}/scheduled-events",
        r#"{"name":"Night {n}","privacy_level":2,"scheduled_start_time":"2027-06-01T18:00:00+00:00","scheduled_end_time":"2027-06-01T20:00:00+00:00","entity_type":3,"entity_metadata":{"location":"the park"}}"#,
    ),
    (
        "PATCH",
        "/guilds/{server}/scheduled-events/{event}",
        r#"{"name":"Later {n}"}"#,
    ),
    (
        "DELETE",
        "/guilds/{server}/scheduled-events/{event}",
        "null",
    ),
    (
        "PUT",
        "/guilds/{server}/scheduled-events/{event}/users/@me",
        "null",
    ),
    (
        "DELETE",
        "/guilds/{server}/scheduled-events/{event}/users/@me",
        "null",
    ),
    (
        "POST",
        "/users/@me/channels",
        r#"{"recipient_id":"{person}"}"#,
    ),
    ("DELETE", "/channels/{direct}", "null"),
    ("PATCH", "/users/@me", r#"{"global_name":"Nova {n}"}"#),
    (
        "PATCH",
        "/users/@me/guilds/{server}/settings",
        r#"{"muted":true}"#,
    ),
    (
        "PATCH",
        "/users/@me/guilds/{server}/settings",
        r#"{"muted":false}"#,
    ),
    ("PUT", "/users/@me/relationships/{person}", r#"{"type":2}"#),
    ("DELETE", "/users/@me/relationships/{person}", "null"),
];

const DEEDS: [&str; 24] = [
    r#"{"kind":"message","content":"someone says {n}"}"#,
    r#"{"kind":"message","content":"look, <@{me}> {n}"}"#,
    r#"{"kind":"message","content":"indeed {n}","reply":"{message}"}"#,
    r#"{"kind":"share","part":"picture"}"#,
    r#"{"kind":"share","part":"poll"}"#,
    r#"{"kind":"typing"}"#,
    r#"{"kind":"react","message":"{message}","emoji":"🔥"}"#,
    r#"{"kind":"unreact","message":"{message}","emoji":"🔥"}"#,
    r#"{"kind":"vote","message":"{poll}","answers":[1,2]}"#,
    r#"{"kind":"vote","message":"{poll}","answers":[]}"#,
    r#"{"kind":"edit","message":"{message}","content":"put another way {n}"}"#,
    r#"{"kind":"delete","message":"{message}"}"#,
    r#"{"kind":"presence","status":"idle"}"#,
    r#"{"kind":"presence","status":"online"}"#,
    r#"{"kind":"tie","tie":"friend"}"#,
    r#"{"kind":"tie","tie":"requested"}"#,
    r#"{"kind":"tie","tie":"none"}"#,
    r#"{"kind":"nickname","name":"Nick {n}"}"#,
    r#"{"kind":"join","name":"Newcomer {n}"}"#,
    r#"{"kind":"leave"}"#,
    r#"{"kind":"voice","voice":"{voice}"}"#,
    r#"{"kind":"voice","voice":""}"#,
    r#"{"kind":"direct"}"#,
    r#"{"kind":"timeout","minutes":5}"#,
];

/// Parts of the app's copy that may differ, each with the reason.
const ALLOWED: [(&str, &str); 0] = [];

/// One thing that happens. What it is about is chosen by its dice, so it still means something without the steps before it.
#[derive(Clone, Copy, Debug)]
struct Step {
    kind: usize,
    dice: u64,
}

fn steps(seed: u64, count: usize) -> Vec<Step> {
    let mut dice = Dice::new(seed);

    (0..count)
        .map(|_| Step {
            kind: dice.index(REQUESTS.len() + DEEDS.len()),
            dice: dice.roll(),
        })
        .collect()
}

fn owned() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world
        .guilds
        .get_mut(SERVER_ID)
        .expect("the server")
        .properties["owner_id"] = json!(ME);
    world.unhurried = true;
    world.connect();

    world
}

fn channels(world: &World, wanted: impl Fn(&Value) -> bool) -> Vec<String> {
    world
        .channels
        .iter()
        .filter(|(_, channel)| wanted(channel))
        .map(|(id, _)| id.clone())
        .collect()
}

fn messages(world: &World, chat: &str, wanted: impl Fn(&Value) -> bool) -> Vec<String> {
    world
        .messages
        .get(chat)
        .into_iter()
        .flat_map(|messages| messages.values())
        .filter(|message| wanted(message))
        .filter_map(|message| message["id"].as_str().map(str::to_owned))
        .collect()
}

fn ids(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .filter_map(|value| value["id"].as_str().map(str::to_owned))
        .collect()
}

/// Puts something that exists now in the place of every name in braces.
fn filled(world: &World, template: &str, dice: &mut Dice) -> Option<String> {
    let guild = &world.guilds[SERVER_ID];
    let is_open = |channel: &Value| {
        let kind = channel["type"].as_u64();
        kind == Some(0) || kind == Some(1) || is_thread(channel)
    };
    let chat = dice.pick(&channels(world, is_open)).cloned()?;
    let options = |name: &str| match name {
        "chat" => vec![chat.clone()],
        "server" => vec![SERVER_ID.to_owned()],
        "me" => vec![ME.to_owned()],
        "message" | "another" => messages(world, &chat, |_| true),
        "own" => messages(world, &chat, |message| message["author"]["id"] == ME),
        "poll" => messages(world, &chat, |message| message["poll"].is_object()),
        "thread" => channels(world, is_thread),
        "made" => channels(world, |channel| {
            channel["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("new-"))
        }),
        "direct" => channels(world, |channel| channel["type"] == 1),
        "voice" => channels(world, |channel| channel["type"] == 2),
        "person" => guild
            .members
            .keys()
            .filter(|user| *user != ME)
            .cloned()
            .collect(),
        "role" => guild
            .roles
            .keys()
            .filter(|role| *role != SERVER_ID)
            .cloned()
            .collect(),
        "emoji" => ids(&guild.emojis),
        "sticker" => ids(&guild.stickers),
        "event" => guild.events.keys().cloned().collect(),
        _ => Vec::new(),
    };
    let mut text = template.replace("{n}", &dice.below(1000).to_string());

    for name in [
        "chat", "server", "me", "message", "another", "own", "poll", "thread", "made", "direct",
        "voice", "person", "role", "emoji", "sticker", "event",
    ] {
        let hole = format!("{{{name}}}");

        if text.contains(&hole) {
            text = text.replace(&hole, dice.pick(&options(name))?);
        }
    }

    Some(text)
}

fn happen(world: &mut World, step: Step) {
    let mut dice = Dice::new(step.dice);

    if let Some((method, path, body)) = REQUESTS.get(step.kind) {
        let Some(whole) = filled(world, &format!("{path}\n{body}"), &mut dice) else {
            return;
        };
        let (path, body) = whole.split_once('\n').expect("both parts");
        world.request(method, path, &serde_json::from_str(body).expect("a body"));
        return;
    }

    let deed = DEEDS[step.kind - REQUESTS.len()];
    let Some(whole) = filled(world, &format!("{{chat}}\n{{person}}\n{deed}"), &mut dice) else {
        return;
    };
    let mut parts = whole.splitn(3, '\n');
    let (chat, person, deed) = (
        parts.next().expect("a chat"),
        parts.next().expect("a person"),
        parts.next().expect("a deed"),
    );
    let act = serde_json::from_str(deed).expect("a deed");
    let _ = world.act(person, SERVER_ID, chat, act);
}

fn seen_message(message: &Value) -> Value {
    let mut message = message.clone();

    for reaction in message["reactions"].as_array_mut().into_iter().flatten() {
        if let Some(fields) = reaction.as_object_mut() {
            fields.remove("by");
        }
    }

    message
}

/// Everything a person could see in the app.
fn visible(world: &World) -> Value {
    let shown = world.snapshot();
    let guild = world.guilds.get(SERVER_ID);
    let messages: Value = world
        .messages
        .iter()
        .filter(|(channel, messages)| world.channels.contains_key(*channel) && !messages.is_empty())
        .map(|(channel, messages)| {
            let messages: Value = messages
                .values()
                .filter(|message| message["flags"].as_u64().unwrap_or_default() & EPHEMERAL == 0)
                .map(|message| {
                    (
                        message["id"].as_str().unwrap_or_default().to_owned(),
                        seen_message(message),
                    )
                })
                .collect();

            (channel.clone(), messages)
        })
        .collect();

    json!({
        "messages": messages,
        "channels": world.channels,
        "roles": guild.map(|guild| &guild.roles),
        "members": guild.map(|guild| &guild.members),
        "server": guild.map(|guild| &guild.properties),
        "emojis": guild.map(|guild| &guild.emojis),
        "stickers": guild.map(|guild| &guild.stickers),
        "events": guild.map(|guild| &guild.events),
        "goers": guild.map(|guild| guild.goers.iter().filter(|(_, goers)| !goers.is_empty()).collect::<Vec<_>>()),
        "me": world.users[ME],
        "relationships": world.relationships,
        "read_states": world.read_states,
        "settings": world.guild_settings,
        "voices": world.voices,
        "statuses": shown.statuses,
        "names": shown.people.iter().map(|(id, person)| (id.clone(), json!(person.name))).collect::<Value>(),
    })
}

fn differences(place: &str, truth: &Value, told: &Value, found: &mut Vec<String>) {
    if ALLOWED.iter().any(|(allowed, _)| place.contains(allowed)) {
        return;
    }

    match (truth, told) {
        (Value::Object(truth), Value::Object(told)) => {
            let names: BTreeSet<&String> = truth.keys().chain(told.keys()).collect();

            for name in names {
                differences(
                    &format!("{place}/{name}"),
                    truth.get(name).unwrap_or(&Value::Null),
                    told.get(name).unwrap_or(&Value::Null),
                    found,
                );
            }
        }
        (Value::Array(truth), Value::Array(told)) if truth.len() == told.len() => {
            for (at, (truth, told)) in truth.iter().zip(told).enumerate() {
                differences(&format!("{place}/{at}"), truth, told, found);
            }
        }
        _ if truth == told => {}
        _ => found.push(format!("{place}: Discord has {truth}, the app {told}")),
    }
}

/// What a phone shows that signs in now and opens every chat.
fn fresh(world: &World) -> World {
    let mut server = world.clone();
    let mut app = world.as_ready();

    for channel in app.channels.keys().cloned().collect::<Vec<_>>() {
        let page = Page::newest(&channel, PAGE);
        let answer = server.request("GET", &page.route(), &Value::Null);

        if answer.status == 200 {
            app.receive_page(&page, answer.body.as_array().map_or(&[], Vec::as_slice));
        }
    }

    app
}

/// Runs the steps, and tells the first one after which the app is wrong, and how.
fn first_disagreement(steps: &[Step], ignored: Option<&str>) -> Option<(usize, Vec<String>)> {
    let mut server = owned();
    server.take_events();
    let mut app = server.as_told();

    for (at, step) in steps.iter().enumerate() {
        server.now_ms += 1500;
        app.now_ms = server.now_ms;
        happen(&mut server, *step);
        server.keep_promises();

        for event in server.take_events() {
            if ignored.is_none_or(|ignored| event["t"] != ignored) {
                app.receive(&event);
            }
        }

        let mut found = Vec::new();
        let connected = visible(&app);
        differences("", &visible(&server.as_told()), &connected, &mut found);

        if found.is_empty() && ignored.is_none() {
            differences("fresh", &visible(&fresh(&server)), &connected, &mut found);
        }

        if !found.is_empty() {
            return Some((at, found));
        }
    }

    None
}

/// The fewest of the steps that still make the app wrong.
fn fewest(mut steps: Vec<Step>) -> Vec<Step> {
    let mut size = steps.len() / 2;

    while size > 0 {
        let mut at = 0;

        while at < steps.len() {
            let mut fewer = steps.clone();
            fewer.drain(at..(at + size).min(steps.len()));

            if first_disagreement(&fewer, None).is_some() {
                steps = fewer;
            } else {
                at += size;
            }
        }

        size /= 2;
    }

    steps
}

fn name_of(step: Step) -> &'static str {
    REQUESTS
        .get(step.kind)
        .map_or_else(|| DEEDS[step.kind - REQUESTS.len()], |request| request.1)
}

#[test]
fn the_app_shows_what_discord_has_after_any_steps() {
    for seed in 0..SEEDS {
        let steps = steps(seed, STEPS);

        if let Some((at, _)) = first_disagreement(&steps, None) {
            let steps = fewest(steps[..=at].to_vec());
            let (_, found) = first_disagreement(&steps, None).expect("still wrong");
            let names: Vec<&str> = steps.iter().map(|step| name_of(*step)).collect();
            panic!("seed {seed}: {steps:?}\n{names:#?}\n{}", found.join("\n"));
        }
    }
}

#[test]
fn an_event_the_app_ignores_is_noticed() {
    let events = [
        "MESSAGE_CREATE",
        "MESSAGE_UPDATE",
        "MESSAGE_DELETE",
        "MESSAGE_DELETE_BULK",
        "MESSAGE_REACTION_ADD",
        "MESSAGE_REACTION_REMOVE",
        "MESSAGE_REACTION_REMOVE_ALL",
        "MESSAGE_POLL_VOTE_ADD",
        "MESSAGE_POLL_VOTE_REMOVE",
        "MESSAGE_ACK",
        "CHANNEL_CREATE",
        "CHANNEL_UPDATE",
        "CHANNEL_DELETE",
        "THREAD_CREATE",
        "THREAD_UPDATE",
        "THREAD_DELETE",
        "GUILD_MEMBER_ADD",
        "GUILD_MEMBER_UPDATE",
        "GUILD_MEMBER_REMOVE",
        "GUILD_UPDATE",
        "GUILD_ROLE_CREATE",
        "GUILD_ROLE_UPDATE",
        "GUILD_ROLE_DELETE",
        "GUILD_EMOJIS_UPDATE",
        "GUILD_STICKERS_UPDATE",
        "GUILD_SCHEDULED_EVENT_CREATE",
        "GUILD_SCHEDULED_EVENT_UPDATE",
        "GUILD_SCHEDULED_EVENT_DELETE",
        "GUILD_SCHEDULED_EVENT_USER_ADD",
        "GUILD_SCHEDULED_EVENT_USER_REMOVE",
        "RELATIONSHIP_ADD",
        "RELATIONSHIP_REMOVE",
        "PRESENCE_UPDATE",
        "VOICE_STATE_UPDATE",
        "USER_UPDATE",
        "USER_GUILD_SETTINGS_UPDATE",
    ];
    let unnoticed: Vec<&str> = events
        .into_iter()
        .filter(|event| {
            !(0..SEEDS).any(|seed| {
                first_disagreement(&steps(seed, STEPS_UNTIL_NOTICED / 4), Some(event)).is_some()
            })
        })
        .collect();

    assert!(unnoticed.is_empty(), "nobody noticed {unnoticed:?} missing");
}
