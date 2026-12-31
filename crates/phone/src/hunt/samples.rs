//! Messages that together hold most of what people write, so an addon that looks for something finds it.

use serde_json::{Value, json};

use super::{Deed, seeds};
use crate::routes;
use crate::simulator::Simulator;

const COMPOSER: &str = "composer";
const CREATED: &str = "MESSAGE_CREATE";
const LONG_WORD: &str = "a sentence that goes on ";
const TIMES_TOO_LONG: usize = 100;

const VIDEO: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
const PICTURE: &str = "https://example.com/cat.png";
const MENTION: &str = "<@";
const UNKNOWN_MENTION: &str = "<@1300000000099999999>";
const AVATAR: &str = "0123456789abcdef0123456789abcdef";
const DASHED: &str = "a-name-with-dashes";
const REWRITTEN: &str = "something else";
const TEXT_CHANNEL: u64 = 0;
const DIRECT_CHANNEL: u64 = 1;
const REPLY: i64 = 19;
const EMBEDS_HIDDEN: i64 = 1 << 2;
const LIKELY_SPAMMER: i64 = 1 << 20;

const TEXTS: [&str; 5] = [
    "It is 70 °F, 20 °C, 5 miles and 9 km away, €20 or $30 at 15:30, 2 cups #ff8800 /j",
    "**bold** *italic* ~~gone~~ ||secret|| `code`\n> quote\n```lua\nprint(1)\n```",
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ&utm_source=share",
    "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1",
    "https://example.com/cat.png",
];

const FILES: [(&str, &str); 4] = [
    ("archive.zip", "application/zip"),
    ("drawing.svg", "image/svg+xml"),
    ("song.mp3", "audio/mpeg"),
    ("photo.png", "image/png"),
];

fn attached(created: &Value, name: &str, kind: &str) -> Value {
    let mut event = created.clone();
    let id = event["d"]["id"].clone();
    let address = |host: &str| format!("https://{host}/attachments/1/2/{name}");
    let mut file = json!({
        "id": id, "filename": name, "size": 20480, "content_type": kind,
        "url": address("cdn.discordapp.com"), "proxy_url": address("media.discordapp.net"),
    });

    if kind == "image/png" {
        file["width"] = json!(640);
        file["height"] = json!(480);
    }

    event["d"]["content"] = json!("");
    event["d"]["attachments"] = json!([file]);

    event
}

fn changed(created: &Value, change: Value) -> Value {
    let mut event = created.clone();

    if let (Some(data), Value::Object(change)) = (event["d"].as_object_mut(), change) {
        data.extend(change);
    }

    event
}

fn happened(kind: &str, data: Value) -> Value {
    json!({ "op": 0, "s": 1, "t": kind, "d": data })
}

fn video_from(address: &str) -> Value {
    json!({
        "content": address,
        "embeds": [{
            "type": "video", "url": address, "title": "YOU WON'T BELIEVE THIS",
            "provider": { "name": "YouTube", "url": "https://www.youtube.com" },
            "author": { "name": "Someone", "url": "https://www.youtube.com/@someone" },
            "thumbnail": { "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", "proxy_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", "width": 480, "height": 360 },
            "video": { "url": "https://www.youtube.com/embed/dQw4w9WgXcQ", "width": 640, "height": 360 },
        }],
    })
}

fn picture_from(address: &str) -> Value {
    json!({
        "content": address,
        "embeds": [{
            "type": "image", "url": address,
            "thumbnail": { "url": address, "proxy_url": address, "width": 640, "height": 480 },
        }],
    })
}

/// Messages that are special for who wrote them or for what came with them.
fn special_messages(simulator: &Simulator, created: &Value) -> Vec<Value> {
    let world = simulator.server();
    let data = &created["d"];
    let mine = world.users.get(&world.me).cloned().unwrap_or_default();
    let mut answered = data.clone();
    answered["author"] = mine;
    let mut likely_spammer = data["author"].clone();
    likely_spammer["public_flags"] = json!(LIKELY_SPAMMER);
    likely_spammer["flags"] = json!(LIKELY_SPAMMER);
    let mut pictured = data["author"].clone();
    pictured["avatar"] = json!(AVATAR);

    vec![
        changed(created, video_from(VIDEO)),
        changed(created, picture_from(PICTURE)),
        changed(
            created,
            json!({ "content": VIDEO, "embeds": [], "flags": EMBEDS_HIDDEN }),
        ),
        changed(
            created,
            json!({
                "type": REPLY, "referenced_message": answered,
                "message_reference": { "message_id": data["id"], "channel_id": data["channel_id"], "guild_id": data["guild_id"] },
            }),
        ),
        changed(created, json!({ "author": likely_spammer })),
        changed(created, json!({ "author": pictured })),
        changed(created, json!({ "content": UNKNOWN_MENTION })),
        changed(
            created,
            json!({ "member": { "roles": [], "flags": 0, "joined_at": data["timestamp"] } }),
        ),
    ]
}

/// Pings that arrive while another channel is open: one in the same server and one in a direct message.
fn pings_elsewhere(simulator: &Simulator, created: &Value) -> Vec<Value> {
    let world = simulator.server();
    let open = simulator.channel();
    let here = world.guild_of(open);

    let elsewhere = |is_wanted: &dyn Fn(&Value) -> bool| {
        world
            .channels
            .iter()
            .find(|(id, channel)| id.as_str() != open && is_wanted(channel))
            .map(|(id, channel)| (id.clone(), channel["guild_id"].clone()))
    };

    let neighbour = elsewhere(&|channel| {
        channel["type"] == TEXT_CHANNEL && channel["guild_id"].as_str() == here.as_deref()
    });
    let direct = elsewhere(&|channel| channel["type"] == DIRECT_CHANNEL);
    let mine = world.users.get(&world.me).cloned().unwrap_or_default();

    neighbour
        .into_iter()
        .chain(direct)
        .map(|(id, guild)| {
            let ping = json!({
                "channel_id": id, "guild_id": guild,
                "content": format!("<@{}>", world.me), "mentions": [mine],
            });

            changed(created, ping)
        })
        .collect()
}

/// Changes to the open channel and what is in it.
fn changes_here(simulator: &Simulator, created: &Value) -> Vec<Vec<Value>> {
    let world = simulator.server();
    let id = simulator.channel();

    let Some(channel) = world.channels.get(id) else {
        return Vec::new();
    };

    let picture = attached(created, "photo.png", "image/png");
    let restricted = changed(
        &happened("CHANNEL_UPDATE", channel.clone()),
        json!({ "nsfw": true }),
    );
    let renamed = changed(
        &happened("CHANNEL_UPDATE", channel.clone()),
        json!({ "name": DASHED }),
    );
    let last = world
        .messages
        .get(id)
        .and_then(|messages| messages.values().next_back());

    let gone = last.map(|message| {
        vec![happened(
            "MESSAGE_DELETE",
            json!({ "id": message["id"], "channel_id": id, "guild_id": channel["guild_id"] }),
        )]
    });
    let edited = last.map(|message| {
        let edit = json!({ "content": REWRITTEN, "edited_timestamp": created["d"]["timestamp"] });

        vec![changed(&happened("MESSAGE_UPDATE", message.clone()), edit)]
    });

    [vec![restricted, picture], vec![renamed]]
        .into_iter()
        .chain(gone)
        .chain(edited)
        .collect()
}

fn said(created: &Value, text: &str) -> Deed {
    let mut event = created.clone();
    event["d"]["content"] = json!(text);

    if text.starts_with(MENTION) {
        event["d"]["mentions"] = json!([created["d"]["author"]]);
    }

    Deed::Gateway { event }
}

/// A link to a message and a mention, which only exist on this phone.
fn local_texts(simulator: &Simulator, created: &Value) -> Vec<String> {
    let world = simulator.server();
    let channel = simulator.channel();
    let guild = world.guild_of(channel).unwrap_or_default();
    let first = world
        .messages
        .get(channel)
        .and_then(|messages| messages.keys().next())
        .cloned()
        .unwrap_or_default();
    let someone = created["d"]["author"]["id"].as_str().unwrap_or_default();

    vec![
        format!("https://discord.com/channels/{guild}/{channel}/{first}"),
        format!("<@{someone}> <@{}>", world.me),
    ]
}

fn composer_label(simulator: &mut Simulator) -> Option<String> {
    super::fields(simulator)
        .into_iter()
        .find(|field| routes::id_of(&field.node) == COMPOSER)
        .map(|field| field.label)
}

/// Every sample received, sent and typed, one at a time.
pub fn samples(simulator: &mut Simulator, events: &[Value]) -> Vec<Vec<Deed>> {
    let Some(created) = events.iter().find(|event| event["t"] == CREATED) else {
        return Vec::new();
    };

    let texts: Vec<String> = TEXTS
        .into_iter()
        .map(str::to_owned)
        .chain(local_texts(simulator, created))
        .collect();
    let received = texts.iter().map(|text| said(created, text));
    let files = FILES.map(|(name, kind)| Deed::Gateway {
        event: attached(created, name, kind),
    });
    let long = LONG_WORD.repeat(TIMES_TOO_LONG);
    let sent = texts
        .iter()
        .chain([&long])
        .map(|text| Deed::Say { text: text.clone() });
    let label = composer_label(simulator);
    let typed = label.iter().flat_map(|label| {
        texts.iter().take(2).chain([&long]).map(|text| Deed::Type {
            label: label.clone(),
            after: 0,
            text: text.clone(),
        })
    });

    let gateway = |event| Deed::Gateway { event };
    let special = special_messages(simulator, created)
        .into_iter()
        .chain(pings_elsewhere(simulator, created))
        .map(gateway);
    let usual = events.iter().cloned().map(gateway);
    let outgoing = seeds::sent(simulator.server(), simulator.channel());
    let here = changes_here(simulator, created)
        .into_iter()
        .map(|events| events.into_iter().map(gateway).collect());

    received
        .chain(files)
        .chain(sent)
        .chain(typed)
        .chain(special)
        .chain(outgoing)
        .map(|deed| vec![deed])
        .chain(here)
        .chain(usual.map(|deed| vec![deed]))
        .collect()
}
