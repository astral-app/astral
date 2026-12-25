use astral_mirror::SERVER_ID;
use astral_world::World;
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const HOUR_MS: i64 = 60 * 60_000;
const SILENT: u64 = 1 << 12;

fn lounge() -> World {
    World::lounge(ME, None, NOW)
}

fn message(world: &mut World, channel: &str, content: &str) -> Value {
    world.compose(channel, SOL, content)
}

fn notifies(world: &mut World, content: &str) -> bool {
    let sent = message(world, CHAT, content);

    world.notifies(&sent)
}

fn set(world: &mut World, changes: &Value) {
    let route = format!("/users/@me/guilds/{SERVER_ID}/settings");
    assert_eq!(world.request("PATCH", &route, changes).status, 200);
}

fn set_channel(world: &mut World, channel: &str, changes: &Value) {
    set(world, &json!({ "channel_overrides": { channel: changes } }));
}

fn at_me() -> String {
    format!("<@{ME}> look")
}

#[test]
fn a_server_notifies_as_its_level_says() {
    let mut world = lounge();
    assert!(!notifies(&mut world, "hello"));
    assert!(notifies(&mut world, &at_me()));

    set(&mut world, &json!({ "message_notifications": 0 }));
    assert!(notifies(&mut world, "hello"));

    set_channel(&mut world, CHAT, &json!({ "message_notifications": 2 }));
    assert!(!notifies(&mut world, &at_me()));
}

#[test]
fn a_category_passes_its_level_and_its_mute_on() {
    let mut world = lounge();
    let above = world.channels[CHAT]["parent_id"]
        .as_str()
        .expect("a category")
        .to_owned();
    set_channel(&mut world, &above, &json!({ "message_notifications": 0 }));
    assert!(notifies(&mut world, "hello"));

    set_channel(&mut world, &above, &json!({ "muted": true }));
    assert!(!notifies(&mut world, &at_me()));
}

#[test]
fn a_muted_server_notifies_only_about_mentions() {
    let mut world = lounge();
    set(
        &mut world,
        &json!({ "message_notifications": 0, "muted": true }),
    );
    assert!(!notifies(&mut world, "hello"));
    assert!(notifies(&mut world, &at_me()));
}

#[test]
fn a_muted_channel_is_quiet_until_its_time_is_up() {
    let mut world = lounge();
    let ends = "2026-12-15T06:00:00.000000+00:00";
    set_channel(
        &mut world,
        CHAT,
        &json!({ "muted": true, "mute_config": { "end_time": ends } }),
    );
    world.now_ms = NOW - 30 * 24 * HOUR_MS;
    assert!(!notifies(&mut world, &at_me()));
    world.now_ms = NOW + 30 * 24 * HOUR_MS;
    assert!(notifies(&mut world, &at_me()));
}

#[test]
fn own_silent_and_blocked_messages_and_do_not_disturb_stay_quiet() {
    let mut world = lounge();
    let own = world.compose(CHAT, ME, &at_me());
    assert!(!world.notifies(&own));

    let mut silent = message(&mut world, CHAT, &at_me());
    silent["flags"] = json!(SILENT);
    assert!(!world.notifies(&silent));

    world.set_presence(ME, "dnd", &json!([]));
    assert!(!notifies(&mut world, &at_me()));
    world.set_presence(ME, "online", &json!([]));
    assert!(notifies(&mut world, &at_me()));

    let blocked = world.request(
        "PUT",
        &format!("/users/@me/relationships/{SOL}"),
        &json!({ "type": 2 }),
    );
    assert!(blocked.status < 300);
    assert!(!notifies(&mut world, &at_me()));
}

#[test]
fn a_direct_message_always_notifies() {
    let mut world = lounge();
    let direct = world
        .request(
            "POST",
            "/users/@me/channels",
            &json!({ "recipients": [SOL] }),
        )
        .body["id"]
        .as_str()
        .expect("a direct message")
        .to_owned();
    let sent = message(&mut world, &direct, "hi");
    assert!(world.notifies(&sent));
}
