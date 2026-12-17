use astral_mirror::SERVER_ID;
use astral_world::{Act, Scene, Tie, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const SOL: &str = "1300000000020000103";
const NOW: i64 = 1_797_310_000_000;

fn lounge() -> World {
    World::lounge(ME, None, NOW)
}

fn act(world: &mut World, user: &str, act: Act) -> Value {
    world.act(user, SERVER_ID, CHAT, act).expect("an act")
}

fn events(world: &mut World) -> Vec<(String, Value)> {
    world
        .take_events()
        .into_iter()
        .map(|event| {
            (
                event["t"].as_str().unwrap_or_default().to_owned(),
                event["d"].clone(),
            )
        })
        .collect()
}

fn relay(server: &mut World, client: &mut World) {
    for event in server.take_events() {
        client.receive(&event);
    }
}

#[test]
fn commands_from_the_page_are_acts() {
    let read = |command: Value| serde_json::from_value::<Act>(command).expect("an act");
    assert_eq!(
        read(json!({ "kind": "message", "user": SOL, "content": "hi" })),
        Act::Message {
            content: "hi".into(),
            reply: String::new()
        }
    );
    assert_eq!(
        read(json!({ "kind": "tie", "tie": "friend" })),
        Act::Tie { tie: Tie::Friend }
    );
    assert!(serde_json::from_value::<Act>(json!({ "kind": "dance" })).is_err());
}

#[test]
fn someone_joins_is_banned_and_may_come_back() {
    let mut server = lounge();
    Scene::Moderator.set(&mut server);
    let mut client = server.clone();
    let before = server.guilds[SERVER_ID].member_count;
    let id = act(
        &mut server,
        "",
        Act::Join {
            name: "Wren".into(),
        },
    );
    let id = id.as_str().expect("an id").to_owned();
    assert_eq!(server.users[&id]["global_name"], "Wren");
    assert_eq!(server.guilds[SERVER_ID].member_count, before + 1);
    relay(&mut server, &mut client);
    assert!(client.guilds[SERVER_ID].members.contains_key(&id));

    act(&mut server, &id, Act::Ban);
    let happened: Vec<String> = server
        .take_events()
        .iter()
        .inspect(|event| {
            client.receive(event);
        })
        .map(|event| event["t"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(happened, ["GUILD_BAN_ADD", "GUILD_MEMBER_REMOVE"]);
    assert!(!client.guilds[SERVER_ID].members.contains_key(&id));
    let bans = server.request("GET", &format!("/guilds/{SERVER_ID}/bans"), &Value::Null);
    assert_eq!(bans.body[0]["user"]["id"], id.as_str());
    let unban = format!("/guilds/{SERVER_ID}/bans/{id}");
    assert_eq!(server.request("DELETE", &unban, &Value::Null).status, 204);
    assert_eq!(server.request("DELETE", &unban, &Value::Null).status, 404);

    act(
        &mut server,
        &id,
        Act::Join {
            name: String::new(),
        },
    );
    assert!(server.guilds[SERVER_ID].members.contains_key(&id));
}

#[test]
fn being_banned_takes_the_server_away() {
    let mut server = lounge();
    act(&mut server, ME, Act::Ban);
    assert!(
        events(&mut server)
            .iter()
            .any(|(kind, data)| kind == "GUILD_DELETE" && data["id"] == SERVER_ID)
    );
    assert!(server.guilds.is_empty());
}

#[test]
fn friends_come_and_go() {
    let mut server = lounge();
    act(&mut server, SOL, Act::Tie { tie: Tie::Friend });
    assert_eq!(server.relationship(SOL), 1);
    act(&mut server, SOL, Act::Tie { tie: Tie::None });
    let last = events(&mut server).pop().expect("an event");
    assert_eq!(last.0, "RELATIONSHIP_REMOVE");
    assert_eq!(last.1["type"], 1);
}

#[test]
fn a_timeout_and_a_nickname_change_the_member() {
    let mut server = lounge();
    act(&mut server, SOL, Act::Timeout { minutes: 10 });
    let member = act(
        &mut server,
        SOL,
        Act::Nickname {
            name: "Sunny".into(),
        },
    );
    assert_eq!(member["nick"], "Sunny");
    assert!(member["communication_disabled_until"].is_string());
    act(&mut server, SOL, Act::Timeout { minutes: 0 });
    assert!(server.member(SERVER_ID, SOL)["communication_disabled_until"].is_null());
    assert!(
        server
            .act("1", SERVER_ID, CHAT, Act::Typing)
            .is_err_and(|error| error.contains("not on the simulated Discord"))
    );
}

#[test]
fn a_moderator_runs_the_server() {
    let mut server = lounge();
    let channels = format!("/guilds/{SERVER_ID}/channels");
    let roles = format!("/guilds/{SERVER_ID}/roles");
    assert_eq!(
        server
            .request("POST", &channels, &json!({ "name": "new" }))
            .status,
        403
    );
    Scene::Moderator.set(&mut server);
    let mut client = server.clone();
    let channel = server
        .request("POST", &channels, &json!({ "name": "new" }))
        .body;
    let role = server
        .request("POST", &roles, &json!({ "name": "Helpers", "color": 255 }))
        .body;
    let role_id = role["id"].as_str().expect("a role");
    let give = format!("/guilds/{SERVER_ID}/members/{SOL}/roles/{role_id}");
    assert_eq!(server.request("PUT", &give, &Value::Null).status, 204);
    relay(&mut server, &mut client);
    assert_eq!(
        client.channels[channel["id"].as_str().expect("a channel")]["name"],
        "new"
    );
    assert_eq!(client.guilds[SERVER_ID].roles[role_id]["name"], "Helpers");
    let gone = server.request("DELETE", &format!("{roles}/{role_id}"), &Value::Null);
    assert_eq!(gone.status, 204);
    relay(&mut server, &mut client);
    assert!(!client.guilds[SERVER_ID].roles.contains_key(role_id));
    assert!(
        !client.member(SERVER_ID, SOL)["roles"]
            .as_array()
            .expect("roles")
            .contains(&json!(role_id))
    );
}

#[test]
fn search_finds_words_by_author() {
    let mut server = lounge();
    act(
        &mut server,
        SOL,
        Act::Message {
            content: "A purple heron".into(),
            reply: String::new(),
        },
    );
    let path =
        format!("/guilds/{SERVER_ID}/messages/search?content=PURPLE%20heron&author_id={SOL}");
    let found = server.request("GET", &path, &Value::Null).body;
    assert_eq!(found["total_results"], 1);
    assert_eq!(found["messages"][0][0]["content"], "A purple heron");
    let none = server.request("GET", &path.replace(SOL, ME), &Value::Null);
    assert_eq!(none.body["total_results"], 0);
}

#[test]
fn fifty_requests_a_second_are_the_limit() {
    let mut server = lounge();

    for _ in 0..50 {
        assert_eq!(
            server.request("GET", "/users/@me", &Value::Null).status,
            200
        );
    }

    let refused = server.request("GET", "/users/@me", &Value::Null);
    assert_eq!(refused.status, 429);
    assert_eq!(refused.body["global"], true);
    server.now_ms += 1000;
    assert_eq!(
        server.request("GET", "/users/@me", &Value::Null).status,
        200
    );
}
