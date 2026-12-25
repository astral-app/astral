use astral_mirror::{SERVER_ID, Snapshot};
use astral_world::{Scene, World, ids};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const ANNOUNCEMENTS: &str = "1580000000000001001";
const JUNIPER: &str = "1300000000015000101";
const SOL: &str = "1300000000020000103";
const NOW: i64 = 1_797_310_000_000;

fn lounge() -> World {
    World::lounge(ME, None, NOW)
}

fn kinds(world: &mut World) -> Vec<String> {
    world
        .take_events()
        .iter()
        .map(|event| event["t"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn newest(world: &World, offset: usize) -> String {
    world.messages[CHAT]
        .values()
        .rev()
        .nth(offset)
        .and_then(|message| message["id"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn send(world: &mut World, body: &Value) -> astral_world::Response {
    world.request("POST", &format!("/channels/{CHAT}/messages"), body)
}

#[test]
fn times_and_ids_agree() {
    assert_eq!(ids::moment(&ids::timestamp(NOW + 123)), NOW + 123);
    assert_eq!(ids::moment(&ids::timestamp(0)), 0);
    assert_eq!(ids::timestamp(0), "1970-01-01T00:00:00.000000+00:00");
    assert_eq!(
        ids::timestamp(1_797_310_000_123),
        "2026-12-15T04:46:40.123000+00:00"
    );
    assert_eq!(ids::created_at(&ids::snowflake(NOW, 7)), NOW);
}

#[test]
fn a_mirrored_server_survives_the_round_trip() {
    let source: Snapshot =
        toml::from_str(include_str!("../src/lounge.toml")).expect("the sample server");
    let mut shown = lounge().snapshot();

    for person in shown.people.values_mut() {
        person.shade = 0;
        person.roles.clear();
    }

    for reply in shown
        .messages
        .values_mut()
        .flatten()
        .filter_map(|message| message.reply.as_mut())
    {
        reply.of.clear();
    }

    assert_eq!(shown.server.name, source.server.name);
    assert_eq!(shown.people, source.people);

    for (channel, messages) in &source.messages {
        assert_eq!(
            format!("{:?}", shown.messages[channel]),
            format!("{messages:?}")
        );
    }

    for (left, right) in shown.channels.iter().zip(&source.channels) {
        assert_eq!(format!("{left:?}"), format!("{right:?}"));
    }
}

#[test]
fn a_sent_message_is_stored_announced_and_shown() {
    let mut world = lounge();
    let answered = newest(&world, 1);
    let reply = send(
        &mut world,
        &json!({ "content": "hi <@1300000000020000103>", "nonce": "9", "message_reference": { "message_id": answered } }),
    );
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body["type"], 19);
    assert_eq!(reply.body["nonce"], "9");
    assert_eq!(reply.body["mentions"].as_array().map(Vec::len), Some(2));
    let events = world.take_events();
    assert_eq!(events[0]["t"], "MESSAGE_CREATE");
    assert_eq!(events[0]["d"]["guild_id"], SERVER_ID);
    let shown = world.snapshot();
    let last = shown.messages[CHAT].last().expect("the message");
    assert_eq!(last.author, "me");
    assert!(last.reply.as_ref().is_some_and(|reply| reply.pinged));
}

#[test]
fn refusals_match_discords() {
    let mut world = lounge();
    let code = |reply: &astral_world::Response| (reply.status, reply.body["code"].as_u64());
    assert_eq!(code(&send(&mut world, &json!({}))), (400, Some(50006)));
    assert_eq!(
        code(&send(&mut world, &json!({ "content": "a".repeat(2001) }))),
        (400, Some(50035))
    );
    assert_eq!(
        code(&world.request(
            "POST",
            &format!("/channels/{ANNOUNCEMENTS}/messages"),
            &json!({ "content": "no" })
        )),
        (403, Some(50013))
    );
    assert_eq!(
        code(&world.request("GET", "/channels/1", &Value::Null)),
        (404, Some(10003))
    );
    let theirs = newest(&world, 1);
    let path = format!("/channels/{CHAT}/messages/{theirs}");
    assert_eq!(
        code(&world.request("PATCH", &path, &json!({ "content": "x" }))),
        (403, Some(50005))
    );
    assert_eq!(
        code(&world.request("DELETE", &path, &Value::Null)),
        (403, Some(50013))
    );
    assert!(world.take_events().is_empty());
    let missing = world.request("GET", "/quests/@me", &Value::Null);
    assert_eq!(missing.status, 404);
    assert_eq!(world.unsimulated, ["GET /quests/@me"]);
}

#[test]
fn sending_too_fast_is_limited_and_slow_mode_waits() {
    let mut world = lounge();

    for index in 0..5 {
        assert_eq!(
            send(&mut world, &json!({ "content": index.to_string() })).status,
            200
        );
    }

    let limited = send(&mut world, &json!({ "content": "6" }));
    assert_eq!(limited.status, 429);
    assert_eq!(limited.body["retry_after"], 5.0);
    world.now_ms += 5000;
    assert_eq!(send(&mut world, &json!({ "content": "6" })).status, 200);

    if let Some(channel) = world.channels.get_mut(CHAT) {
        channel["rate_limit_per_user"] = json!(30);
    }

    let slowed = send(&mut world, &json!({ "content": "7" }));
    assert_eq!((slowed.status, &slowed.body["code"]), (429, &json!(20016)));
}

#[test]
fn reactions_and_profile_edits_have_their_own_buckets() {
    let mut world = lounge();
    let message = newest(&world, 0);
    let fire = format!("/channels/{CHAT}/messages/{message}/reactions/%F0%9F%94%A5/@me");
    let heart = format!("/channels/{CHAT}/messages/{message}/reactions/%E2%9D%A4/@me");

    assert_eq!(world.request("PUT", &fire, &Value::Null).status, 204);
    let refused = world.request("PUT", &heart, &Value::Null);
    assert_eq!(refused.status, 429);
    assert_eq!(refused.body["global"], false);
    assert_eq!(refused.body["retry_after"], 0.25);
    world.now_ms += 250;
    assert_eq!(world.request("PUT", &heart, &Value::Null).status, 204);

    let rename = json!({ "global_name": "renamed" });
    assert_ne!(world.request("PATCH", "/users/@me", &rename).status, 429);
    assert_ne!(world.request("PATCH", "/users/@me", &rename).status, 429);
    assert_eq!(world.request("PATCH", "/users/@me", &rename).status, 429);
}

#[test]
fn viewing_as_a_role_gives_what_the_role_grants_and_nothing_else() {
    const MODERATORS: &str = "1580000000000009999";
    const MANAGE_ROLES: u64 = 1 << 28;
    let mut world = lounge();
    let me = world.me.clone();
    let server = world.guild_of(CHAT).expect("the chat's server");
    let own = world.guild_permissions(&me, &server);
    assert_eq!(own & MANAGE_ROLES, 0);
    world.guilds.get_mut(&server).expect("the server").roles.insert(
        MODERATORS.to_owned(),
        json!({ "id": MODERATORS, "name": "Moderators", "permissions": MANAGE_ROLES.to_string() }),
    );

    world.viewing_as = Some(vec![MODERATORS.to_owned()]);
    assert_ne!(world.guild_permissions(&me, &server) & MANAGE_ROLES, 0);

    world.viewing_as = Some(Vec::new());
    assert_eq!(world.guild_permissions(&me, &server) & MANAGE_ROLES, 0);

    world.viewing_as = None;
    assert_eq!(world.guild_permissions(&me, &server), own);
}

#[test]
fn reactions_count_people() {
    let mut world = lounge();
    let message = newest(&world, 0);
    let path = format!("/channels/{CHAT}/messages/{message}/reactions/%F0%9F%94%A5");
    assert_eq!(
        world
            .request("PUT", &format!("{path}/@me"), &Value::Null)
            .status,
        204
    );
    world.react(
        CHAT,
        &message,
        &json!({ "id": null, "name": "🔥" }),
        SOL,
        true,
    );
    let reactors = world.request("GET", &format!("{path}?limit=5&type=0"), &Value::Null);
    assert_eq!(reactors.body.as_array().map(Vec::len), Some(2));
    let read = world.request(
        "GET",
        &format!("/channels/{CHAT}/messages?around={message}&limit=1"),
        &Value::Null,
    );
    let reactions = &read.body[0]["reactions"];
    assert_eq!(reactions[0]["count"], 2);
    assert_eq!(reactions[0]["me"], true);
    assert!(reactions[0].get("by").is_none());
    world.request("DELETE", &format!("{path}/@me"), &Value::Null);
    world.react(
        CHAT,
        &message,
        &json!({ "id": null, "name": "🔥" }),
        SOL,
        false,
    );
    assert_eq!(
        kinds(&mut world),
        [
            "MESSAGE_REACTION_ADD",
            "MESSAGE_REACTION_ADD",
            "MESSAGE_REACTION_REMOVE",
            "MESSAGE_REACTION_REMOVE"
        ]
    );
    assert_eq!(
        world.message(CHAT, &message).expect("a message")["reactions"],
        json!([])
    );
}

#[test]
fn history_pages_like_discord() {
    let mut world = lounge();

    let ids = |reply: &astral_world::Response| -> Vec<String> {
        reply
            .body
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|message| message["id"].as_str().map(str::to_owned))
            .collect()
    };

    let mut page = |query: &str| {
        world.request(
            "GET",
            &format!("/channels/{CHAT}/messages?{query}"),
            &Value::Null,
        )
    };

    let all = ids(&page("limit=100"));
    assert_eq!(all.len(), 9);
    assert!(
        all.windows(2)
            .all(|pair| ids::number(&pair[0]) > ids::number(&pair[1]))
    );
    assert_eq!(ids(&page(&format!("before={}&limit=2", all[0]))), all[1..3]);
    assert_eq!(ids(&page(&format!("after={}&limit=2", all[8]))), all[6..8]);
    assert_eq!(ids(&page(&format!("around={}&limit=1", all[4]))), all[4..5]);
}

#[test]
fn scenes_change_what_is_allowed() {
    let mut world = lounge();
    Scene::Moderator.set(&mut world);
    let theirs = newest(&world, 1);
    let path = format!("/channels/{CHAT}/messages/{theirs}");
    assert_eq!(world.request("DELETE", &path, &Value::Null).status, 204);
    let mut world = lounge();
    Scene::Locked.set(&mut world);
    assert!(
        world
            .snapshot()
            .channels
            .iter()
            .all(|channel| !channel.writable)
    );
    let mut world = lounge();
    Scene::Huge.set(&mut world);
    let shown = world.snapshot();
    assert_eq!(
        (shown.people.len(), shown.messages[CHAT].len()),
        (1005, 1009)
    );
    let mut world = lounge();
    Scene::Blocked.set(&mut world);
    assert_eq!(world.relationship(JUNIPER), 2);
    Scene::Empty.set(&mut world);
    assert!(world.snapshot().channels.is_empty());
    assert!(world.take_events().is_empty());
}

#[test]
fn settings_merge_by_top_level_field() {
    let mut world = lounge();
    let path = "/users/@me/settings-proto/1";
    world.request("PATCH", path, &json!({ "settings": "CgIIAQ==" }));
    world.request("PATCH", path, &json!({ "settings": "EgIIAg==" }));
    let merged = world.request("PATCH", path, &json!({ "settings": "CgIIAw==" }));
    assert_eq!(merged.body["settings"], "EgIIAgoCCAM=");
    assert_eq!(world.request("GET", path, &Value::Null).body, merged.body);
    assert_eq!(
        world
            .request("PATCH", path, &json!({ "settings": "/w==" }))
            .status,
        400
    );
}

#[test]
fn connecting_sends_the_whole_account() {
    let mut world = lounge();
    world.connect();
    let events = world.take_events();
    assert_eq!(events[0]["t"], "READY");
    let ready = &events[0]["d"];
    assert_eq!(ready["user"]["id"], ME);
    assert_eq!(ready["guilds"][0]["properties"]["name"], "Studio Lounge");
    assert_eq!(events[1]["t"], "READY_SUPPLEMENTAL");
}

#[test]
fn a_dropped_session_identifies_again_from_the_first_sequence() {
    let mut world = lounge();
    world.connect();
    world.compose(CHAT, SOL, "before");
    world.take_events();
    world.drop_session(false);
    let events = world.take_events();
    assert_eq!(
        (events[0]["op"].as_u64(), events[0]["d"].as_bool()),
        (Some(9), Some(false))
    );
    assert_eq!(
        (events[1]["t"].as_str(), events[1]["s"].as_u64()),
        (Some("READY"), Some(1))
    );
    assert_eq!(events[2]["t"], "READY_SUPPLEMENTAL");
}

#[test]
fn a_resumable_session_and_a_reconnect_resume_where_they_were() {
    let mut world = lounge();
    world.connect();
    world.take_events();
    world.drop_session(true);
    world.reconnect();
    let events = world.take_events();
    let resumed = events[1]["s"].as_u64().expect("a sequence");
    let shape: Vec<(Option<u64>, Option<&str>, Option<u64>)> = events
        .iter()
        .map(|event| {
            (
                event["op"].as_u64(),
                event["t"].as_str(),
                event["s"].as_u64(),
            )
        })
        .collect();
    assert!(resumed > 2);
    assert_eq!(
        shape,
        [
            (Some(9), None, None),
            (Some(0), Some("RESUMED"), Some(resumed)),
            (Some(7), None, None),
            (Some(0), Some("RESUMED"), Some(resumed + 1)),
        ]
    );
}

#[test]
fn reading_clears_a_mention() {
    let mut world = lounge();
    let message = world.compose(CHAT, SOL, &format!("<@{ME}> look"));
    let id = message["id"].as_str().unwrap_or_default().to_owned();
    world.post(message);
    assert!(world.unread(CHAT));
    assert_eq!(world.read_states[CHAT]["mention_count"], 1);
    world.request(
        "POST",
        &format!("/channels/{CHAT}/messages/{id}/ack"),
        &json!({ "token": null }),
    );
    assert!(!world.unread(CHAT));
    assert_eq!(kinds(&mut world), ["MESSAGE_CREATE", "MESSAGE_ACK"]);
}

#[test]
fn a_client_follows_the_server_through_events() {
    let mut server = lounge();
    let mut client = server.clone();
    let rows = client.rows();
    assert!(
        rows.iter()
            .any(|row| row.table == "messages" && row.key.len() == 41)
    );
    let old = newest(&server, 0);
    let sent = send(&mut server, &json!({ "content": "first" }));
    let sent = sent.body["id"].as_str().unwrap_or_default().to_owned();
    let base = format!("/channels/{CHAT}/messages");
    server.request(
        "PATCH",
        &format!("{base}/{sent}"),
        &json!({ "content": "second" }),
    );
    server.request(
        "PUT",
        &format!("{base}/{sent}/reactions/%F0%9F%94%A5/@me"),
        &Value::Null,
    );
    server.request("DELETE", &format!("{base}/{old}"), &Value::Null);
    let mut changed = Vec::new();

    for event in server.take_events() {
        changed.extend(client.receive(&event));
    }

    assert_eq!(
        format!("{:?}", client.snapshot().messages),
        format!("{:?}", server.snapshot().messages)
    );
    assert!(
        changed
            .iter()
            .any(|row| row.table == "messages" && row.value.is_none())
    );
    let revision = client.revision();
    client.receive(&json!({ "t": "ASTRAL_FILTERED", "d": {} }));
    assert_eq!(client.revision(), revision);
}

#[test]
fn a_mirrored_mov_is_a_video_and_not_a_file() {
    let mut source: Snapshot =
        toml::from_str(include_str!("../src/lounge.toml")).expect("the sample server");
    let message = source
        .messages
        .get_mut(CHAT)
        .and_then(|messages| messages.last_mut())
        .expect("a message");
    let id = message.id.clone();
    message.videos = vec![astral_mirror::Picture {
        url: "https://cdn.discordapp.com/attachments/1/2/clip.mov?ex=1".to_owned(),
        width: 1080,
        height: 1920,
        ..astral_mirror::Picture::default()
    }];
    let world = World::mirroring(&source, ME, None, NOW);
    let sent = &world.messages[CHAT][&ids::number(&id)]["attachments"];
    assert!(sent.as_array().is_some_and(|sent| sent.iter().any(|file| {
        file["filename"] == "clip.mov" && file["content_type"] == "video/quicktime"
    })));
    let shown = world.snapshot().messages[CHAT]
        .iter()
        .find(|message| message.id == id)
        .cloned()
        .expect("the message");
    assert_eq!((shown.videos.len(), shown.files.len()), (1, 0));
}
