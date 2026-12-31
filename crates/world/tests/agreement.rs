use std::collections::{BTreeMap, BTreeSet};

use astral_mirror::SERVER_ID;
use astral_world::{Dice, Page, World, is_thread};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const NOW: i64 = 1_797_310_000_000;
const STEPS: usize = 60;
const SEEDS: u64 = 24;
const SEEDS_UNTIL_NOTICED: u64 = 60;
const STEPS_BETWEEN_SIGN_INS: usize = 15;
const PAGE: usize = 100;
const STAGE: u64 = 13;
const SEEDS_PER_BOT: u64 = 3;
const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;
const EPHEMERAL: u64 = 1 << 6;

const REQUESTS: [(&str, &str, &str); 61] = [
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
        r#"{"messages":["{newest}","{another}"]}"#,
    ),
    (
        "PUT",
        "/channels/{chat}/messages/{message}/reactions/%F0%9F%94%A5/@me",
        "null",
    ),
    (
        "DELETE",
        "/channels/{chat}/messages/{liked}/reactions/%F0%9F%94%A5/@me",
        "null",
    ),
    (
        "DELETE",
        "/channels/{chat}/messages/{reacted}/reactions",
        "null",
    ),
    (
        "PUT",
        "/channels/{chat}/polls/{poll}/answers/@me",
        r#"{"answer_ids":[1]}"#,
    ),
    (
        "PUT",
        "/channels/{chat}/polls/{voted}/answers/@me",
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
    ("PUT", "/users/@me/relationships/{person}/ignore", "null"),
    ("DELETE", "/users/@me/relationships/{person}/ignore", "null"),
    (
        "POST",
        "/guilds/{server}/emojis",
        r#"{"name":"blob{n}","image":"data:image/png;base64,iVBORw0KGgo="}"#,
    ),
    (
        "POST",
        "/guilds/{server}/stickers",
        r#"{"name":"wave{n}","tags":"wave","description":"","file":"data:image/png;base64,iVBORw0KGgo="}"#,
    ),
    (
        "POST",
        "/guilds/{server}/soundboard-sounds",
        r#"{"name":"honk{n}","sound":"data:audio/ogg;base64,T2dnUw=="}"#,
    ),
    (
        "PATCH",
        "/guilds/{server}/soundboard-sounds/{sound}",
        r#"{"name":"louder{n}"}"#,
    ),
    (
        "DELETE",
        "/guilds/{server}/soundboard-sounds/{sound}",
        "null",
    ),
    (
        "POST",
        "/guilds/{server}/channels",
        r#"{"name":"new-stage-{n}","type":13}"#,
    ),
    (
        "POST",
        "/stage-instances",
        r#"{"channel_id":"{stage}","topic":"Town hall {n}"}"#,
    ),
    (
        "PATCH",
        "/stage-instances/{talk}",
        r#"{"topic":"Later {n}"}"#,
    ),
    ("DELETE", "/stage-instances/{talk}", "null"),
    ("POST", "/channels/{direct}/call/ring", "null"),
    ("POST", "/channels/{ringing}/call/stop-ringing", "null"),
    (
        "PATCH",
        "/users/@me/guilds/@me/settings",
        r#"{"muted":true}"#,
    ),
    ("GET", "/channels/{chat}/messages", "null"),
    ("DELETE", "/users/@me/guilds/{server}", "null"),
];

const DEEDS: [(&str, &str); 28] = [
    (
        "person",
        r#"{"kind":"message","content":"someone says {n}"}"#,
    ),
    (
        "person",
        r#"{"kind":"message","content":"look, <@{me}> {n}"}"#,
    ),
    (
        "person",
        r#"{"kind":"message","content":"indeed {n}","reply":"{message}"}"#,
    ),
    ("person", r#"{"kind":"share","part":"picture"}"#),
    ("person", r#"{"kind":"share","part":"poll"}"#),
    ("person", r#"{"kind":"typing"}"#),
    (
        "person",
        r#"{"kind":"react","message":"{message}","emoji":"🔥"}"#,
    ),
    (
        "person",
        r#"{"kind":"unreact","message":"{message}","emoji":"🔥"}"#,
    ),
    (
        "person",
        r#"{"kind":"vote","message":"{poll}","answers":[1,2]}"#,
    ),
    (
        "person",
        r#"{"kind":"vote","message":"{poll}","answers":[]}"#,
    ),
    (
        "person",
        r#"{"kind":"edit","message":"{message}","content":"put another way {n}"}"#,
    ),
    ("person", r#"{"kind":"delete","message":"{message}"}"#),
    ("person", r#"{"kind":"presence","status":"idle"}"#),
    ("person", r#"{"kind":"presence","status":"online"}"#),
    ("person", r#"{"kind":"tie","tie":"friend"}"#),
    ("person", r#"{"kind":"tie","tie":"requested"}"#),
    ("person", r#"{"kind":"tie","tie":"none"}"#),
    ("person", r#"{"kind":"nickname","name":"Nick {n}"}"#),
    ("stranger", r#"{"kind":"join","name":"Newcomer {n}"}"#),
    ("person", r#"{"kind":"leave"}"#),
    ("person", r#"{"kind":"voice","voice":"{voice}"}"#),
    ("person", r#"{"kind":"voice","voice":""}"#),
    ("person", r#"{"kind":"direct"}"#),
    ("person", r#"{"kind":"timeout","minutes":5}"#),
    ("person", r#"{"kind":"ring"}"#),
    ("person", r#"{"kind":"attend","event":"{event}"}"#),
    ("me", r#"{"kind":"voice","voice":"{ringing}"}"#),
    ("me", r#"{"kind":"voice","voice":""}"#),
];

/// Leaving the server comes last, as nothing is left to do after it.
const LEAVING: Step = Step {
    kind: REQUESTS.len() - 1,
    dice: 0,
};

/// Parts of the app's copy that may differ, each with the reason.
const ALLOWED: [(&str, &str); 2] = [
    (
        "fresh/typing",
        "Discord never tells who was typing before the app signed in",
    ),
    (
        "/call/participants",
        "who took part comes with the update at the end of a call; whether Discord also sends one as people join is not documented",
    ),
];

/// One thing that happens. What it is about is chosen by its dice, so it still means something without the steps before it.
#[derive(Clone, Copy, Debug)]
struct Step {
    kind: usize,
    dice: u64,
}

fn steps(seed: u64, count: usize) -> Vec<Step> {
    let mut dice = Dice::new(seed);

    let mut steps: Vec<Step> = (0..count)
        .map(|_| Step {
            kind: dice.index(REQUESTS.len() + DEEDS.len()),
            dice: dice.roll(),
        })
        .filter(|step| step.kind != LEAVING.kind)
        .collect();
    steps.push(LEAVING);

    steps
}

fn owned(seed: u64) -> World {
    let mut world = World::lounge(ME, None, NOW);
    world
        .guilds
        .get_mut(SERVER_ID)
        .expect("the server")
        .properties["owner_id"] = json!(ME);
    world.unhurried = true;

    if seed.is_multiple_of(SEEDS_PER_BOT) {
        world.users.get_mut(ME).expect("the account")["bot"] = json!(true);
    }

    let stage = world.request(
        "POST",
        &format!("/guilds/{SERVER_ID}/channels"),
        &json!({ "name": "talks", "type": STAGE }),
    );
    world.request(
        "POST",
        "/stage-instances",
        &json!({ "channel_id": stage.body["id"], "topic": "Town hall" }),
    );

    if let Some(voice) = channels(&world, |channel| channel["type"] == 2).first() {
        let join = json!({ "kind": "voice", "voice": voice });
        let person = world.guilds[SERVER_ID]
            .members
            .keys()
            .find(|user| *user != ME)
            .cloned()
            .expect("a person");
        let _ = world.act(
            &person,
            SERVER_ID,
            "",
            serde_json::from_value(join).expect("a deed"),
        );
    }

    world.take_events();

    world
}

/// Discord, and the app right after it asked to sign in.
fn signed_in(seed: u64) -> (World, World) {
    let mut server = owned(seed);
    let mut app = server.as_told();
    app.voices.clear();
    server.connect();

    (server, app)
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

const MESSAGE_HOLES: [&str; 8] = [
    "message", "newest", "another", "own", "poll", "liked", "reacted", "voted",
];

/// The messages of a chat that fit a name in braces.
fn fitting(world: &World, chat: &str, hole: &str) -> Vec<String> {
    let since = u64::try_from(NOW - DISCORD_EPOCH_MS).expect("after the epoch") << 22;

    let mut found = messages(world, chat, |message| {
        let reactions = message["reactions"].as_array();

        let is_recent = || {
            message["id"]
                .as_str()
                .and_then(|id| id.parse::<u64>().ok())
                .is_some_and(|id| id > since)
        };

        match hole {
            "newest" | "another" => is_recent(),
            "own" => message["author"]["id"] == ME,
            "poll" => message["poll"].is_object(),
            "liked" => reactions
                .into_iter()
                .flatten()
                .any(|reaction| reaction["me"] == true && reaction["emoji"]["name"] == "🔥"),
            "reacted" => reactions.is_some_and(|reactions| !reactions.is_empty()),
            "voted" => message["poll_votes"].to_string().contains(ME),
            _ => true,
        }
    });

    match hole {
        "newest" => found.split_off(found.len().saturating_sub(1)),
        "another" => {
            found.pop();
            found
        }
        _ => found,
    }
}

/// Puts something that exists now in the place of every name in braces.
fn filled(world: &World, template: &str, dice: &mut Dice) -> Option<String> {
    let guild = world.guilds.get(SERVER_ID)?;

    let is_open = |channel: &Value| {
        let kind = channel["type"].as_u64();
        kind == Some(0) || kind == Some(1) || is_thread(channel)
    };

    let mut chats = channels(world, is_open);
    chats.retain(|chat| {
        MESSAGE_HOLES.iter().all(|hole| {
            !template.contains(&format!("{{{hole}}}")) || !fitting(world, chat, hole).is_empty()
        })
    });
    let chat = dice.pick(&chats).cloned()?;

    let options = |name: &str| match name {
        "chat" => vec![chat.clone()],
        "server" => vec![SERVER_ID.to_owned()],
        "me" => vec![ME.to_owned()],
        hole if MESSAGE_HOLES.contains(&hole) => fitting(world, &chat, hole),
        "talk" => guild.stages.keys().cloned().collect(),
        "ringing" => world.calls.keys().cloned().collect(),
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
        "stranger" => world
            .users
            .keys()
            .filter(|user| !guild.members.contains_key(*user))
            .cloned()
            .collect(),
        "stage" => channels(world, |channel| channel["type"] == STAGE),
        "sound" => guild
            .sounds
            .iter()
            .filter_map(|sound| sound["sound_id"].as_str().map(str::to_owned))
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

    let names = [
        "chat", "server", "me", "thread", "made", "direct", "voice", "stage", "talk", "ringing",
        "sound", "stranger", "person", "role", "emoji", "sticker", "event",
    ];

    for name in names.into_iter().chain(MESSAGE_HOLES) {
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

    let (who, deed) = DEEDS[step.kind - REQUESTS.len()];

    let Some(whole) = filled(world, &format!("{{chat}}\n{{{who}}}\n{deed}"), &mut dice) else {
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

    let fields = message.as_object_mut().expect("a message");
    fields.remove("poll_votes");
    fields.retain(|name, value| name != "reactions" || *value != json!([]));

    message
}

fn without(kept: &BTreeMap<String, Value>, repeated: &[&str]) -> Value {
    kept.iter()
        .map(|(id, value)| {
            let mut value = value.clone();

            for name in repeated {
                value.as_object_mut().expect("an object").remove(*name);
            }

            (id.clone(), value)
        })
        .collect()
}

fn typing(world: &World) -> Value {
    world
        .typing
        .iter()
        .map(|(channel, people)| {
            let still = people.iter().filter(|(_, until)| **until > world.now_ms);

            (
                channel.clone(),
                still.map(|(user, _)| json!(user)).collect::<Value>(),
            )
        })
        .filter(|(_, people)| *people != json!([]))
        .collect()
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
        "events": guild.map(|guild| without(&guild.events, &["creator", "user_count"])),
        "goers": guild.map(|guild| guild.goers.iter().filter(|(_, goers)| !goers.is_empty()).collect::<Vec<_>>()),
        "me": world.users[ME],
        "relationships": without(&world.relationships, &["user"]),
        "read_states": world.read_states,
        "settings": world.guild_settings,
        "voices": world.voices,
        "sounds": guild.map(|guild| &guild.sounds),
        "stages": guild.map(|guild| &guild.stages),
        "calls": world.calls.iter().map(|(channel, call)| (channel.clone(), json!([call.message, call.ringing]))).collect::<Value>(),
        "typing": typing(world),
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

/// Does one step on the server, and gives the events it sends.
fn events_of(server: &mut World, app: &mut World, step: Step) -> Vec<Value> {
    server.now_ms += 1500;
    app.now_ms = server.now_ms;
    happen(server, step);
    server.keep_promises();

    server.take_events()
}

/// Runs the steps, and tells the first one after which the app is wrong, and how.
fn first_disagreement(seed: u64, steps: &[Step]) -> Option<(usize, Vec<String>)> {
    let (mut server, mut app) = signed_in(seed);

    for (at, step) in steps.iter().enumerate() {
        for event in events_of(&mut server, &mut app, *step) {
            app.receive(&event);
        }

        let mut found = Vec::new();
        let connected = visible(&app);
        differences("", &visible(&server.as_told()), &connected, &mut found);
        let signs_in = at + 1 == steps.len() || (at + 1) % STEPS_BETWEEN_SIGN_INS == 0;

        if found.is_empty() && signs_in {
            differences("fresh", &visible(&fresh(&server)), &connected, &mut found);
        }

        if !found.is_empty() {
            return Some((at, found));
        }
    }

    None
}

/// The fewest of the steps that still make the app wrong.
fn fewest(seed: u64, mut steps: Vec<Step>) -> Vec<Step> {
    let mut size = steps.len() / 2;

    while size > 0 {
        let mut at = 0;

        while at < steps.len() {
            let mut fewer = steps.clone();
            fewer.drain(at..(at + size).min(steps.len()));

            if first_disagreement(seed, &fewer).is_some() {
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
        .map_or_else(|| DEEDS[step.kind - REQUESTS.len()].1, |request| request.1)
}

#[test]
fn the_app_shows_what_discord_has_after_any_steps() {
    for seed in 0..SEEDS {
        let steps = steps(seed, STEPS);

        if let Some((at, _)) = first_disagreement(seed, &steps) {
            let steps = fewest(seed, steps[..=at].to_vec());
            let (_, found) = first_disagreement(seed, &steps).expect("still wrong");
            let names: Vec<&str> = steps.iter().map(|step| name_of(*step)).collect();
            panic!("seed {seed}: {steps:?}\n{names:#?}\n{}", found.join("\n"));
        }
    }
}

/// Whether the app is wrong when it never hears of events of one kind.
fn is_missed(server: &World, app: &World, events: &[Value], kind: &str) -> bool {
    let mut deaf = app.clone();

    for event in events.iter().filter(|event| event["t"] != kind) {
        deaf.receive(event);
    }

    let mut found = Vec::new();
    differences("", &visible(&server.as_told()), &visible(&deaf), &mut found);

    !found.is_empty()
}

#[test]
fn an_event_the_app_ignores_is_noticed() {
    let mut unnoticed = BTreeSet::from([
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
        "RELATIONSHIP_UPDATE",
        "TYPING_START",
        "CALL_CREATE",
        "CALL_UPDATE",
        "CALL_DELETE",
        "READY_SUPPLEMENTAL",
        "GUILD_SOUNDBOARD_SOUND_CREATE",
        "GUILD_SOUNDBOARD_SOUND_UPDATE",
        "GUILD_SOUNDBOARD_SOUND_DELETE",
        "STAGE_INSTANCE_CREATE",
        "STAGE_INSTANCE_UPDATE",
        "STAGE_INSTANCE_DELETE",
        "GUILD_DELETE",
    ]);

    for seed in 0..SEEDS_UNTIL_NOTICED {
        let (mut server, mut app) = signed_in(seed);

        for step in steps(seed, STEPS) {
            let events = events_of(&mut server, &mut app, step);
            unnoticed.retain(|kind| {
                !events.iter().any(|event| event["t"] == *kind)
                    || !is_missed(&server, &app, &events, kind)
            });

            if unnoticed.is_empty() {
                return;
            }

            for event in events {
                app.receive(&event);
            }
        }
    }

    panic!("nobody noticed {unnoticed:?} missing");
}
