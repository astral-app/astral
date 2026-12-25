use astral_mirror::SERVER_ID;
use astral_world::{Act, Response, Scene, World, ids};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const OWNER: &str = "1575508337838006283";
const MODERATOR: &str = "1575508337950000000";
const HIGHER: &str = "1575508337950000001";
const LOWER: &str = "1575508337950000002";
const CHAT: &str = "1580000000000001002";
const SOL: &str = "1300000000020000103";
const NOW: i64 = 1_797_310_000_000;
const DAY_MS: i64 = 86_400_000;
const MEBIBYTE: u64 = 1024 * 1024;

fn member() -> World {
    World::lounge(ME, None, NOW)
}

fn moderator() -> World {
    let mut world = member();
    Scene::Moderator.set(&mut world);
    let server = world.guilds.get_mut(SERVER_ID).expect("the server");

    for (id, position) in [(HIGHER, 60), (LOWER, 10)] {
        server.roles.insert(
            id.to_owned(),
            json!({ "id": id, "name": id, "position": position, "permissions": "0", "managed": false }),
        );
    }

    server.members.insert(
        OWNER.to_owned(),
        json!({ "user_id": OWNER, "roles": [], "nick": null }),
    );
    world
        .users
        .insert(OWNER.to_owned(), World::user(OWNER, "Owner"));

    world
}

fn wear(world: &mut World, user: &str, role: &str) {
    let server = world.guilds.get_mut(SERVER_ID).expect("the server");
    server.members.get_mut(user).expect("a member")["roles"] = json!([role]);
}

fn code(reply: &Response) -> (u16, u64) {
    (
        reply.status,
        reply.body["code"].as_u64().unwrap_or_default(),
    )
}

fn in_server(world: &mut World, method: &str, path: &str, body: &Value) -> (u16, u64) {
    code(&world.request(method, &format!("/guilds/{SERVER_ID}/{path}"), body))
}

fn in_chat(world: &mut World, method: &str, path: &str, body: &Value) -> Response {
    world.request(method, &format!("/channels/{CHAT}/{path}"), body)
}

fn time_out(world: &mut World, user: &str, minutes: i64) {
    world
        .act(user, SERVER_ID, CHAT, Act::Timeout { minutes })
        .expect("a timeout");
}

fn header<'a>(reply: &'a Response, name: &str) -> &'a str {
    reply.headers[name].as_str().unwrap_or_default()
}

#[test]
fn nobody_touches_the_owner() {
    let mut world = moderator();
    let member = format!("members/{OWNER}");
    let tomorrow = json!({ "communication_disabled_until": ids::timestamp(NOW + DAY_MS) });

    for (method, path, body) in [
        ("PUT", format!("bans/{OWNER}"), Value::Null),
        ("DELETE", member.clone(), Value::Null),
        ("PATCH", member.clone(), json!({ "nick": "x" })),
        ("PATCH", member, tomorrow),
    ] {
        assert_eq!(
            in_server(&mut world, method, &path, &body),
            (403, 50013),
            "{method} {path}"
        );
    }

    assert!(world.take_events().is_empty());
}

#[test]
fn members_with_an_equal_or_higher_role_are_out_of_reach() {
    let mut world = moderator();
    let ban = format!("bans/{SOL}");

    for role in [HIGHER, MODERATOR] {
        wear(&mut world, SOL, role);
        assert_eq!(
            in_server(&mut world, "PUT", &ban, &Value::Null),
            (403, 50013)
        );
    }

    wear(&mut world, SOL, LOWER);
    assert_eq!(in_server(&mut world, "PUT", &ban, &Value::Null), (204, 0));
}

#[test]
fn only_roles_below_ones_own_can_be_handed_out() {
    let mut world = moderator();
    let give = |role: &str| format!("members/{SOL}/roles/{role}");
    let member = format!("members/{SOL}");

    assert_eq!(
        in_server(&mut world, "PUT", &give(HIGHER), &Value::Null),
        (403, 50013)
    );
    assert_eq!(
        in_server(&mut world, "PATCH", &member, &json!({ "roles": [HIGHER] })),
        (403, 50013)
    );
    assert_eq!(
        in_server(&mut world, "PUT", &give(SERVER_ID), &Value::Null),
        (400, 50028)
    );
    assert_eq!(
        in_server(&mut world, "PUT", &give(LOWER), &Value::Null),
        (204, 0)
    );
}

#[test]
fn only_roles_below_ones_own_can_be_changed() {
    let mut world = moderator();
    let name = json!({ "name": "Renamed" });

    for role in [HIGHER, MODERATOR] {
        let path = format!("roles/{role}");
        assert_eq!(in_server(&mut world, "PATCH", &path, &name), (403, 50013));
        assert_eq!(
            in_server(&mut world, "DELETE", &path, &Value::Null),
            (403, 50013)
        );
    }

    let path = format!("roles/{LOWER}");
    assert_eq!(in_server(&mut world, "PATCH", &path, &name), (200, 0));
}

#[test]
fn a_role_gets_only_permissions_its_editor_has() {
    let mut world = moderator();
    let administrator = json!({ "name": "Boss", "permissions": "8" });

    assert_eq!(
        in_server(&mut world, "POST", "roles", &administrator),
        (403, 50013)
    );
    assert_eq!(
        in_server(
            &mut world,
            "PATCH",
            &format!("roles/{LOWER}"),
            &administrator
        ),
        (403, 50013)
    );
}

#[test]
fn text_that_is_too_long_is_refused_everywhere() {
    let mut world = moderator();
    let sent = in_chat(&mut world, "POST", "messages", &json!({ "content": "hi" }));
    let message = format!("messages/{}", sent.body["id"].as_str().expect("an id"));

    let long = |field: &str, length: usize| {
        let mut body = json!({});
        body[field] = json!("a".repeat(length));
        body
    };

    assert_eq!(
        code(&in_chat(
            &mut world,
            "PATCH",
            &message,
            &long("content", 2001)
        )),
        (400, 50035)
    );
    assert_eq!(
        code(&in_chat(
            &mut world,
            "PATCH",
            &message,
            &long("content", 2000)
        )),
        (200, 0)
    );

    for (method, path, body) in [
        ("PATCH", format!("members/{SOL}"), long("nick", 33)),
        ("POST", "roles".to_owned(), long("name", 101)),
        ("POST", "channels".to_owned(), long("name", 101)),
        ("PATCH", String::new(), long("name", 1)),
    ] {
        assert_eq!(
            in_server(&mut world, method, &path, &body),
            (400, 50035),
            "{method} {path}"
        );
    }

    let channel = format!("/channels/{CHAT}");

    for body in [
        long("topic", 1025),
        json!({ "rate_limit_per_user": 21_601 }),
    ] {
        assert_eq!(code(&world.request("PATCH", &channel, &body)), (400, 50035));
    }

    let note = format!("/users/@me/notes/{SOL}");
    assert_eq!(
        code(&world.request("PUT", &note, &long("note", 257))),
        (400, 50015)
    );
}

#[test]
fn nitro_allows_longer_messages() {
    let mut world = member();
    world.users.get_mut(ME).expect("me")["premium_type"] = json!(2);

    let send = |world: &mut World, length: usize| {
        code(&in_chat(
            world,
            "POST",
            "messages",
            &json!({ "content": "a".repeat(length) }),
        ))
    };

    assert_eq!(send(&mut world, 4000), (200, 0));
    assert_eq!(send(&mut world, 4001), (400, 50035));
}

#[test]
fn only_bots_delete_many_messages_at_once() {
    let mut world = moderator();
    let chosen = json!({ "messages": ["1", "2"] });
    assert_eq!(
        code(&in_chat(
            &mut world,
            "POST",
            "messages/bulk-delete",
            &chosen
        )),
        (403, 20002)
    );
}

#[test]
fn a_bot_deletes_two_to_a_hundred_recent_messages() {
    let mut world = moderator();
    world.users.get_mut(ME).expect("me")["bot"] = json!(true);

    let mut delete = |chosen: &[String]| {
        in_chat(
            &mut world,
            "POST",
            "messages/bulk-delete",
            &json!({ "messages": chosen }),
        )
    };

    let recent = |count: u64| -> Vec<String> {
        (0..count)
            .map(|index| ids::snowflake(NOW - DAY_MS, index))
            .collect()
    };

    let old = ids::snowflake(NOW - 15 * DAY_MS, 1);

    assert_eq!(code(&delete(&recent(1))), (400, 50016));
    assert_eq!(code(&delete(&recent(101))), (400, 50016));
    assert_eq!(
        code(&delete(&[recent(1)[0].clone(), recent(1)[0].clone()])),
        (400, 50035)
    );
    assert_eq!(code(&delete(&[recent(1)[0].clone(), old])), (400, 50034));
    assert_eq!(delete(&recent(100)).status, 204);
    let events = world.take_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["t"], "MESSAGE_DELETE_BULK");
    assert_eq!(events[1]["t"], "GUILD_AUDIT_LOG_ENTRY_CREATE");
}

#[test]
fn a_file_over_the_limit_gets_no_upload_slot() {
    let mut world = member();

    let ask = |world: &mut World, size: u64| {
        code(&in_chat(
            world,
            "POST",
            "attachments",
            &json!({ "files": [{ "id": "0", "filename": "a.mp4", "file_size": size }] }),
        ))
    };

    assert_eq!(ask(&mut world, 20 * MEBIBYTE), (200, 0));
    assert_eq!(ask(&mut world, 20 * MEBIBYTE + 1), (413, 40005));
    world
        .guilds
        .get_mut(SERVER_ID)
        .expect("the server")
        .properties["premium_tier"] = json!(3);
    assert_eq!(ask(&mut world, 100 * MEBIBYTE), (200, 0));
}

#[test]
fn someone_timed_out_can_only_read() {
    let mut world = member();
    let sent = in_chat(&mut world, "POST", "messages", &json!({ "content": "hi" }));
    let message = sent.body["id"].as_str().expect("an id").to_owned();
    let react = format!("messages/{message}/reactions/%F0%9F%94%A5/@me");
    time_out(&mut world, ME, 10);

    assert_eq!(
        in_chat(&mut world, "GET", "messages", &Value::Null).status,
        200
    );

    for (method, path, body) in [
        ("POST", "messages", json!({ "content": "hi" })),
        ("POST", "typing", Value::Null),
        ("PUT", react.as_str(), Value::Null),
    ] {
        assert_eq!(
            code(&in_chat(&mut world, method, path, &body)),
            (403, 50013),
            "{method} {path}"
        );
    }

    world.now_ms += 10 * 60_000;
    assert_eq!(
        in_chat(&mut world, "POST", "messages", &json!({ "content": "hi" })).status,
        200
    );
}

#[test]
fn administrators_and_the_owner_ignore_a_timeout() {
    let mut world = moderator();
    let server = world.guilds.get_mut(SERVER_ID).expect("the server");
    server.roles.get_mut(LOWER).expect("a role")["permissions"] = json!("8");
    wear(&mut world, SOL, LOWER);
    let until = json!({ "communication_disabled_until": ids::timestamp(NOW + DAY_MS) });

    assert_eq!(
        in_server(&mut world, "PATCH", &format!("members/{SOL}"), &until),
        (403, 50013)
    );

    for user in [SOL, OWNER] {
        let before = world.permissions(user, CHAT);
        time_out(&mut world, user, 10);
        assert_eq!(world.permissions(user, CHAT), before);
    }
}

#[test]
fn a_timeout_lasts_at_most_28_days() {
    let mut world = moderator();
    let member = format!("members/{SOL}");

    let until =
        |days: i64| json!({ "communication_disabled_until": ids::timestamp(NOW + days * DAY_MS) });

    assert_eq!(
        in_server(&mut world, "PATCH", &member, &until(29)),
        (400, 50035)
    );
    assert_eq!(
        in_server(&mut world, "PATCH", &member, &until(28)),
        (200, 0)
    );
}

#[test]
fn every_limited_answer_says_what_is_left() {
    let mut world = member();
    let hello = json!({ "content": "hi" });
    let first = in_chat(&mut world, "POST", "messages", &hello);
    assert_eq!(header(&first, "x-ratelimit-limit"), "5");
    assert_eq!(header(&first, "x-ratelimit-remaining"), "4");
    assert_eq!(header(&first, "x-ratelimit-reset-after"), "5.000");
    assert_eq!(header(&first, "x-ratelimit-reset"), "1797310005.000");
    world.now_ms += 1500;

    for _ in 0..4 {
        in_chat(&mut world, "POST", "messages", &hello);
    }

    let refused = in_chat(&mut world, "POST", "messages", &hello);
    assert_eq!(refused.status, 429);
    assert_eq!(header(&refused, "x-ratelimit-remaining"), "0");
    assert_eq!(header(&refused, "x-ratelimit-reset-after"), "3.500");
    assert_eq!(header(&refused, "x-ratelimit-scope"), "user");
    assert_eq!(header(&refused, "retry-after"), "4");
    assert_eq!(
        header(&refused, "x-ratelimit-bucket"),
        header(&first, "x-ratelimit-bucket")
    );
    world.now_ms += 3500;
    let again = in_chat(&mut world, "POST", "messages", &hello);
    assert_eq!(header(&again, "x-ratelimit-remaining"), "4");
}

#[test]
fn people_may_not_use_the_addresses_for_bots() {
    let mut world = moderator();
    let sent = in_chat(
        &mut world,
        "POST",
        "messages",
        &json!({ "content": "hello" }),
    );
    let message = sent.body["id"].as_str().expect("an id").to_owned();

    let addresses = [
        format!("/channels/{CHAT}/messages/{message}"),
        format!("/channels/{CHAT}/thread-members"),
        format!("/guilds/{SERVER_ID}/threads/active"),
        format!("/guilds/{SERVER_ID}/members"),
        format!("/guilds/{SERVER_ID}/members/search?query=a"),
    ];

    for address in &addresses {
        let answer = world.request("GET", address, &Value::Null);
        assert_eq!(code(&answer), (403, 20002), "{address}");
    }

    let around = format!("/channels/{CHAT}/messages?around={message}&limit=1");
    let found = world.request("GET", &around, &Value::Null);
    assert_eq!(found.body[0]["id"], message);

    world.users.get_mut(ME).expect("me")["bot"] = json!(true);
    let answer = world.request("GET", &addresses[0], &Value::Null);
    assert_eq!(answer.body["id"], message);
}
