use astral_mirror::SERVER_ID;
use astral_world::World;
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const ROLE: &str = "1575508337950000009";
const CATEGORY: &str = "1580000000000009000";
const SECRET: &str = "1580000000000009001";
const VOICE: &str = "1580000000000009002";
const NOW: i64 = 1_797_310_000_000;
const HIDDEN_FLAG: u64 = 1 << 17;

fn denied(id: &str) -> Value {
    json!([{ "id": id, "type": 0, "allow": "0", "deny": "1024" }])
}

fn with_hidden_channels() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world
        .guilds
        .get_mut(SERVER_ID)
        .expect("the server")
        .roles
        .insert(
            ROLE.to_owned(),
            json!({ "id": ROLE, "name": "Staff", "position": 5, "permissions": "0" }),
        );

    for (position, (id, kind, name, parent)) in [
        (CATEGORY, 4, "staff", Value::Null),
        (SECRET, 0, "plans", json!(CATEGORY)),
        (VOICE, 2, "meeting", json!(CATEGORY)),
    ]
    .into_iter()
    .enumerate()
    {
        world.channels.insert(
            id.to_owned(),
            json!({
                "id": id, "type": kind, "guild_id": SERVER_ID, "name": name, "position": 40 + position,
                "parent_id": parent, "topic": "for the staff", "last_message_id": null, "flags": 0,
                "permission_overwrites": denied(SERVER_ID),
            }),
        );
        world.order.push(id.to_owned());
    }

    let said = world.compose(SECRET, SOL, "nobody else reads this");
    world.insert(said);
    world.connect();

    world
}

fn told(world: &mut World) -> Vec<(String, Value)> {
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

fn channel<'a>(channels: &'a Value, id: &str) -> Option<&'a Value> {
    channels
        .as_array()?
        .iter()
        .find(|channel| channel["id"] == id)
}

fn let_in(world: &mut World, id: &str) {
    let found = world.channels[id].clone();
    world.change_channel(id, &found, &json!({ "permission_overwrites": [] }));
}

#[test]
fn signing_in_tells_only_the_place_of_a_hidden_channel() {
    let mut world = with_hidden_channels();
    let ready = told(&mut world).remove(0).1;
    let channels = &ready["guilds"][0]["channels"];
    let secret = channel(channels, SECRET).expect("the hidden channel");

    assert_eq!(secret["name"], "___hidden___");
    assert_eq!(secret["flags"], HIDDEN_FLAG);
    assert_eq!(secret["topic"], Value::Null);
    assert_eq!(secret["last_message_id"], Value::Null);
    assert_eq!(secret["permission_overwrites"], denied(SERVER_ID));
    assert_eq!(
        (&secret["type"], &secret["position"], &secret["parent_id"]),
        (&json!(0), &json!(41), &json!(CATEGORY))
    );
    assert_eq!(
        channel(channels, CATEGORY).map(|found| &found["name"]),
        Some(&json!("___hidden___"))
    );
    assert_ne!(
        channel(channels, CHAT).map(|found| &found["name"]),
        Some(&json!("___hidden___"))
    );
}

#[test]
fn the_channel_list_leaves_hidden_channels_out() {
    let mut world = with_hidden_channels();
    let listed = world
        .request(
            "GET",
            &format!("/guilds/{SERVER_ID}/channels"),
            &Value::Null,
        )
        .body;

    assert!(channel(&listed, CHAT).is_some());

    for id in [CATEGORY, SECRET, VOICE] {
        assert!(channel(&listed, id).is_none());
    }

    assert_eq!(
        world
            .request("GET", &format!("/channels/{SECRET}"), &Value::Null)
            .status,
        403
    );
}

#[test]
fn nothing_that_happens_in_a_hidden_channel_is_told() {
    let mut world = with_hidden_channels();
    told(&mut world);
    let message = world.compose(SECRET, SOL, "psst");
    let id = message["id"].as_str().unwrap_or_default().to_owned();
    world.post(message);
    world.react(SECRET, &id, &json!({ "id": null, "name": "👀" }), SOL, true);
    world.start_typing(SECRET, SOL);
    world.edit_message(SECRET, &id, &json!({ "content": "never mind" }));
    world.remove_message(SECRET, &id);

    assert_eq!(told(&mut world), []);

    world.start_typing(CHAT, SOL);

    assert_eq!(told(&mut world)[0].0, "TYPING_START");
}

#[test]
fn opening_a_hidden_channel_tells_it_and_its_category_in_full() {
    let mut world = with_hidden_channels();
    told(&mut world);
    let_in(&mut world, SECRET);
    let told = told(&mut world);
    let names: Vec<(&str, &Value)> = told
        .iter()
        .map(|(kind, data)| (kind.as_str(), &data["name"]))
        .collect();

    assert_eq!(
        names,
        [
            ("CHANNEL_UPDATE", &json!("plans")),
            ("CHANNEL_UPDATE", &json!("staff")),
        ]
    );
    assert_eq!(told[0].1["topic"], "for the staff");
}

#[test]
fn a_role_that_opens_channels_tells_them_once() {
    let mut world = with_hidden_channels();
    let found = world.channels[SECRET].clone();
    world.change_channel(
        SECRET,
        &found,
        &json!({ "permission_overwrites": [
            { "id": SERVER_ID, "type": 0, "allow": "0", "deny": "1024" },
            { "id": ROLE, "type": 0, "allow": "1024", "deny": "0" },
        ] }),
    );
    told(&mut world);
    world.view_as(Some(vec![ROLE.to_owned()]));
    let opened: Vec<Value> = told(&mut world)
        .into_iter()
        .map(|(_, data)| data["name"].clone())
        .collect();

    assert_eq!(opened, ["staff", "plans"]);

    world.view_as(None);
    let closed = told(&mut world);

    assert_eq!(closed.len(), 2);
    assert!(
        closed
            .iter()
            .all(|(_, data)| data["name"] == "___hidden___" && data["flags"] == HIDDEN_FLAG)
    );
}

#[test]
fn a_change_of_a_hidden_channel_is_told_without_its_name() {
    let mut world = with_hidden_channels();
    told(&mut world);
    let found = world.channels[SECRET].clone();
    world.change_channel(SECRET, &found, &json!({ "name": "secret plans" }));
    let changed = told(&mut world);

    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, "CHANNEL_UPDATE");
    assert_eq!(changed[0].1["name"], "___hidden___");
}

#[test]
fn an_app_signs_in_without_the_inside_of_hidden_channels() {
    let world = with_hidden_channels();
    let app = world.as_told();

    assert_eq!(app.channels[SECRET]["name"], "___hidden___");
    assert!(!app.messages.contains_key(SECRET));
    assert_eq!(app.channels[CHAT], world.channels[CHAT]);
    assert_eq!(app.messages[CHAT], world.messages[CHAT]);
}

#[test]
fn being_connected_to_a_voice_channel_shows_it() {
    let mut world = with_hidden_channels();
    told(&mut world);
    world.voices.insert(
        ME.to_owned(),
        json!({ "guild_id": SERVER_ID, "channel_id": VOICE, "user_id": ME }),
    );
    world.view_as(None);
    let shown: Vec<Value> = told(&mut world)
        .into_iter()
        .filter(|(kind, _)| kind == "CHANNEL_UPDATE")
        .map(|(_, data)| data["name"].clone())
        .collect();

    assert_eq!(shown, ["staff", "meeting"]);
}
