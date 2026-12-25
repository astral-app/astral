use astral_mirror::SERVER_ID;
use astral_world::{Scene, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const ROLE: &str = "1575508337950000009";
const NOW: i64 = 1_797_310_000_000;
const MENTION_EVERYONE: u64 = 1 << 17;

fn lounge(mentionable: bool) -> World {
    let mut world = World::lounge(ME, None, NOW);
    let server = world.guilds.get_mut(SERVER_ID).expect("the server");
    server.roles.insert(
        ROLE.to_owned(),
        json!({ "id": ROLE, "name": "Testers", "position": 5, "permissions": "0", "mentionable": mentionable }),
    );
    server.members.get_mut(ME).expect("me")["roles"] = json!([ROLE]);

    world
}

fn said(world: &mut World, author: &str, content: &str) -> Value {
    let message = world.compose(CHAT, author, content);

    world.post(message)
}

fn pings(world: &World) -> i64 {
    world
        .read_states
        .get(CHAT)
        .and_then(|state| state["mention_count"].as_i64())
        .unwrap_or_default()
}

fn send(world: &mut World, body: &Value) -> Value {
    world
        .request("POST", &format!("/channels/{CHAT}/messages"), body)
        .body
}

fn let_everyone_mention(world: &mut World) {
    let server = world.guilds.get_mut(SERVER_ID).expect("the server");
    let everyone = server.roles.get_mut(SERVER_ID).expect("everyone");
    let granted: u64 = everyone["permissions"]
        .as_str()
        .and_then(|bits| bits.parse().ok())
        .unwrap_or_default();
    everyone["permissions"] = json!((granted | MENTION_EVERYONE).to_string());
}

#[test]
fn a_mentioned_role_pings_those_who_wear_it() {
    let mut world = lounge(true);
    let message = said(&mut world, SOL, &format!("<@&{ROLE}> look"));

    assert_eq!(message["mention_roles"], json!([ROLE]));
    assert_eq!(message["mentions"], json!([]));
    assert_eq!(pings(&world), 1);

    let inbox = world.request("GET", "/users/@me/mentions?limit=1", &Value::Null);
    assert_eq!(inbox.body[0]["id"], message["id"]);

    let server = world.guilds.get_mut(SERVER_ID).expect("the server");
    server.members.get_mut(ME).expect("me")["roles"] = json!([]);
    said(&mut world, SOL, &format!("<@&{ROLE}> again"));
    assert_eq!(pings(&world), 1);
}

#[test]
fn a_role_nobody_may_mention_stays_quiet() {
    let mut world = lounge(false);
    let quiet = said(&mut world, SOL, &format!("<@&{ROLE}>"));

    assert_eq!(quiet["mention_roles"], json!([]));
    assert_eq!(pings(&world), 0);

    let_everyone_mention(&mut world);
    let loud = said(&mut world, SOL, &format!("<@&{ROLE}>"));

    assert_eq!(loud["mention_roles"], json!([ROLE]));
    assert_eq!(pings(&world), 1);
}

#[test]
fn only_those_allowed_to_reach_everyone_do() {
    let mut world = lounge(false);
    let quiet = said(&mut world, SOL, "@everyone look");

    assert_eq!(quiet["mention_everyone"], false);
    assert_eq!(pings(&world), 0);

    let_everyone_mention(&mut world);
    let loud = said(&mut world, SOL, "@here look");

    assert_eq!(loud["mention_everyone"], true);
    assert_eq!(pings(&world), 1);
}

#[test]
fn suppressed_pings_are_not_counted() {
    let mut world = lounge(true);
    let_everyone_mention(&mut world);
    world.request(
        "PATCH",
        &format!("/users/@me/guilds/{SERVER_ID}/settings"),
        &json!({ "suppress_everyone": true, "suppress_roles": true }),
    );
    said(&mut world, SOL, &format!("@everyone <@&{ROLE}>"));
    assert_eq!(pings(&world), 0);

    said(&mut world, SOL, &format!("<@{ME}>"));
    assert_eq!(pings(&world), 1);
}

#[test]
fn a_message_reaches_only_whom_it_allows() {
    let mut world = lounge(true);
    Scene::Moderator.set(&mut world);
    let content = format!("@everyone <@&{ROLE}> <@{SOL}>");

    let all = send(&mut world, &json!({ "content": content }));
    assert_eq!(all["mention_everyone"], true);
    assert_eq!(all["mention_roles"], json!([ROLE]));
    assert_eq!(all["mentions"][0]["id"], SOL);

    let none = send(
        &mut world,
        &json!({ "content": content, "allowed_mentions": { "parse": [] } }),
    );
    assert_eq!(none["mention_everyone"], false);
    assert_eq!(none["mention_roles"], json!([]));
    assert_eq!(none["mentions"], json!([]));

    let listed = send(
        &mut world,
        &json!({ "content": content, "allowed_mentions": { "parse": ["users"], "roles": [ROLE] } }),
    );
    assert_eq!(listed["mention_everyone"], false);
    assert_eq!(listed["mention_roles"], json!([ROLE]));
    assert_eq!(listed["mentions"][0]["id"], SOL);
}

#[test]
fn the_first_message_since_the_start_is_the_only_unread_one() {
    let mut world = lounge(true);
    let newest = world.channels[CHAT]["last_message_id"].clone();
    said(&mut world, SOL, "psst");

    assert!(world.unread(CHAT));
    assert_eq!(world.read_to(CHAT), newest.as_str());
}

#[test]
fn a_channel_shows_how_often_someone_mentioned_me() {
    let mut world = lounge(true);
    said(&mut world, SOL, &format!("<@{ME}> look"));
    said(&mut world, SOL, "nothing");
    said(&mut world, SOL, &format!("<@{ME}> again"));
    let snapshot = world.snapshot();
    let shown = snapshot
        .channels
        .iter()
        .find(|channel| channel.id == CHAT)
        .expect("the channel");

    assert_eq!(shown.mentions, 2);
}
