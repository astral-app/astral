use astral_mirror::{BotPart, Unsent};
use astral_world::World;
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const HELPER: &str = "1200000000000009001";
const NOW: i64 = 1_797_310_000_000;
const EPHEMERAL: u64 = 64;
const THINKING: u64 = 128;

fn lounge() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world.take_events();

    world
}

fn index(world: &mut World) -> Value {
    world
        .request(
            "GET",
            &format!("/channels/{CHAT}/application-command-index"),
            &Value::Null,
        )
        .body
}

fn ask(world: &mut World, kind: u64, message: &str, data: &Value) -> Vec<Value> {
    let body = json!({
        "type": kind, "nonce": "1", "application_id": HELPER, "channel_id": CHAT,
        "message_id": message, "data": data,
    });
    let answer = world.request("POST", "/interactions", &body);
    assert_eq!(answer.status, 204, "{:?}", answer.body);

    world.take_events()
}

fn run(world: &mut World, name: &str, options: &Value) -> Vec<Value> {
    let commands = index(world)["application_commands"].clone();
    let command = commands
        .as_array()
        .into_iter()
        .flatten()
        .find(|command| command["name"] == name)
        .unwrap_or_else(|| panic!("no /{name}"));

    ask(
        world,
        2,
        "",
        &json!({ "id": command["id"], "name": name, "options": options }),
    )
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| event["t"].as_str())
        .collect()
}

fn pressed(world: &mut World, message: &str, control: &str) -> Vec<Value> {
    ask(
        world,
        3,
        message,
        &json!({ "component_type": 2, "custom_id": control }),
    )
}

#[test]
fn a_command_is_answered_by_its_bot() {
    let mut world = lounge();
    let events = run(&mut world, "ping", &json!([]));

    assert_eq!(
        kinds(&events),
        [
            "INTERACTION_CREATE",
            "INTERACTION_SUCCESS",
            "MESSAGE_CREATE"
        ]
    );
    let message = &events[2]["d"];
    assert_eq!(message["content"], "Pong!");
    assert_eq!(message["author"]["id"], HELPER);
    assert_eq!(message["author"]["bot"], true);
    assert_eq!(message["type"], 20);
    assert_eq!(message["interaction"]["name"], "ping");
    assert_eq!(message["interaction_metadata"]["user"]["id"], ME);
}

#[test]
fn a_bot_from_outside_the_server_has_its_name_but_is_no_member() {
    let mut world = lounge();
    run(&mut world, "ping", &json!([]));
    let shown = world.snapshot();

    assert_eq!(shown.person(HELPER).name, "Helper");
    assert!(shown.person(HELPER).bot);
    assert!(!shown.people.contains_key(HELPER));
}

#[test]
fn a_slow_bot_thinks_first() {
    let mut world = lounge();
    let events = run(&mut world, "slow", &json!([]));
    assert_eq!(events[2]["d"]["flags"], THINKING);
    assert_eq!(events[2]["d"]["content"], "");

    world.keep_promises();
    assert!(world.take_events().is_empty());
    world.now_ms = world.next_promise_ms().expect("a promise");
    world.keep_promises();
    let events = world.take_events();
    assert_eq!(kinds(&events), ["MESSAGE_UPDATE"]);
    assert_eq!(events[0]["d"]["flags"], 0);
    assert!(events[0]["d"]["edited_timestamp"].is_null());
    assert_eq!(
        events[0]["d"]["content"],
        format!("That took a moment, <@{ME}>.")
    );
    assert_eq!(world.next_promise_ms(), None);
}

#[test]
fn a_whisper_is_not_part_of_the_history() {
    let mut world = lounge();
    let text = json!([{ "name": "text", "type": 3, "value": "a secret" }]);
    let events = run(&mut world, "whisper", &text);
    let message = &events[2]["d"];
    assert_eq!(message["flags"], EPHEMERAL);
    assert_eq!(message["content"], "You said: a secret");

    let history = world.request("GET", &format!("/channels/{CHAT}/messages"), &Value::Null);
    assert!(!history.body.to_string().contains("a secret"));
}

#[test]
fn a_silent_bot_fails_after_a_while() {
    let mut world = lounge();
    assert_eq!(
        kinds(&run(&mut world, "silent", &json!([]))),
        ["INTERACTION_CREATE"]
    );
    world.now_ms = world.next_promise_ms().expect("a promise");
    world.keep_promises();
    assert_eq!(kinds(&world.take_events()), ["INTERACTION_FAILURE"]);
}

#[test]
fn buttons_menus_and_forms_are_answered() {
    let mut world = lounge();
    let events = run(&mut world, "panel", &json!([]));
    let panel = events[2]["d"]["id"].as_str().expect("an id").to_owned();
    let shown = world.shown_message(world.message(CHAT, &panel).expect("a panel"));
    let controls = shown.controls();
    assert_eq!(controls.len(), 3);
    assert_eq!(controls[0].buttons.len(), 3);
    assert!(controls[1].buttons[1].disabled);
    assert_eq!(shown.unsent, None::<Unsent>);

    let events = pressed(&mut world, &panel, "change");
    assert_eq!(events[2]["t"], "MESSAGE_UPDATE");
    assert_eq!(events[2]["d"]["content"], "You changed this message.");
    assert_eq!(
        events[2]["d"]["components"].as_array().map(Vec::len),
        Some(3)
    );

    let events = ask(
        &mut world,
        3,
        &panel,
        &json!({ "component_type": 3, "custom_id": "color", "values": ["pink"] }),
    );
    assert_eq!(events[2]["d"]["content"], "You picked pink.");

    let events = pressed(&mut world, &panel, "open-form");
    assert_eq!(events[1]["t"], "INTERACTION_MODAL_CREATE");
    let form = events[1]["d"]["custom_id"].clone();
    let rows = json!([{ "type": 1, "components": [{ "type": 4, "custom_id": "title", "value": "Icons" }] }]);
    let events = ask(
        &mut world,
        5,
        "",
        &json!({ "custom_id": form, "components": rows }),
    );
    assert_eq!(events[2]["d"]["content"], "Thank you for \"Icons\".");
}

fn shown_answer(world: &mut World, name: &str) -> (String, astral_mirror::Message) {
    let events = run(world, name, &json!([]));
    let id = events[2]["d"]["id"].as_str().expect("an id").to_owned();
    let shown = world.shown_message(world.message(CHAT, &id).expect("an answer"));

    (id, shown)
}

#[test]
fn a_message_built_from_parts_keeps_all_of_them() {
    let mut world = lounge();
    let (id, shown) = shown_answer(&mut world, "layout");
    let sent = world.message(CHAT, &id).expect("an answer");
    assert_eq!(sent["flags"], 1 << 15);

    let [BotPart::Words(words), BotPart::Container(card)] = shown.parts.as_slice() else {
        panic!("{:?}", shown.parts);
    };

    assert!(words.starts_with("# Weekly report"));
    assert_eq!(card.color.as_deref(), Some("#7c5cff"));
    assert_eq!(shown.part_pictures().len(), 3);
    assert_eq!(shown.controls()[0].buttons[0].icon, "emoji://1f44d");
}

#[test]
fn menus_offer_people_roles_and_channels() {
    let mut world = lounge();
    let (id, shown) = shown_answer(&mut world, "pick");
    let menus: Vec<_> = shown
        .controls()
        .into_iter()
        .filter_map(|row| row.menu)
        .collect();

    let [person, role, mention, channel, toppings] = menus.as_slice() else {
        panic!("{menus:?}");
    };

    assert_eq!(
        mention.options.len(),
        person.options.len() + role.options.len()
    );
    assert!(channel.options.iter().any(|option| option.id == CHAT));
    assert!(
        channel
            .options
            .iter()
            .all(|option| option.icon.starts_with("res://"))
    );
    assert_eq!((toppings.least, toppings.most), (1, 2));
    assert_eq!(toppings.options[0].detail, "A lot of it");

    let somebody = role.options[0].id.clone();
    let events = ask(
        &mut world,
        3,
        &id,
        &json!({ "component_type": 7, "custom_id": "mention", "values": [somebody] }),
    );
    assert_eq!(
        events[2]["d"]["content"],
        format!("You picked <@&{somebody}>.")
    );
}

#[test]
fn a_menu_in_a_direct_message_offers_the_people_in_it() {
    let mut world = lounge();
    let (id, _) = shown_answer(&mut world, "pick");
    let direct = world
        .request(
            "POST",
            "/users/@me/channels",
            &json!({ "recipients": [HELPER] }),
        )
        .body["id"]
        .as_str()
        .expect("a direct message")
        .to_owned();
    let mut asked = world.message(CHAT, &id).expect("an answer").clone();
    asked["channel_id"] = direct.into();
    let shown = world.shown_message(&asked);
    let menu = shown.controls()[0].menu.clone().expect("a menu");
    let offered: Vec<&str> = menu
        .options
        .iter()
        .map(|option| option.id.as_str())
        .collect();
    assert_eq!(offered, [HELPER, ME]);
}
