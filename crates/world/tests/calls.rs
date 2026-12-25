use astral_world::{Act, VoiceState, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const JUNIPER: &str = "1300000000015000101";
const BEACON: &str = "1300000000030000104";
const START_MS: i64 = 1_797_000_000_000;

fn lounge() -> World {
    let mut world = World::lounge(ME, None, START_MS);
    world.take_events();

    world
}

fn pass(world: &mut World, milliseconds: i64) -> Vec<String> {
    world.now_ms += milliseconds;
    world.keep_promises();

    names(world)
}

fn names(world: &mut World) -> Vec<String> {
    world
        .take_events()
        .iter()
        .filter_map(|event| event["t"].as_str().map(str::to_owned))
        .collect()
}

fn sit(world: &mut World, voice: &str) {
    let state = VoiceState {
        voice: voice.to_owned(),
        ..VoiceState::default()
    };

    world.act(ME, "", "", Act::Voice(state)).expect("a seat");
}

fn call(world: &mut World, friend: &str) -> String {
    let direct = world.direct_with(friend).expect("a channel").to_owned();
    assert!(world.ring(&direct, ME));
    sit(world, &direct);

    direct
}

fn last(world: &World, channel: &str) -> Value {
    world.messages[channel]
        .values()
        .next_back()
        .cloned()
        .expect("a message")
}

#[test]
fn a_friend_picks_up_and_stays_until_i_leave() {
    let mut world = lounge();
    let direct = call(&mut world, JUNIPER);
    let events = names(&mut world);
    assert!(events.contains(&"CALL_CREATE".to_owned()));
    assert!(events.contains(&"MESSAGE_CREATE".to_owned()));
    assert_eq!(world.calls[&direct].ringing, [JUNIPER]);

    pass(&mut world, 1_000);
    assert_eq!(world.callers_in(&direct), [ME]);

    pass(&mut world, 4_000);
    assert_eq!(world.callers_in(&direct).len(), 2);
    assert!(world.calls[&direct].ringing.is_empty());

    sit(&mut world, "");
    pass(&mut world, 120_000);
    assert!(world.calls.is_empty() && world.voices.is_empty());
    let message = last(&world, &direct);
    assert_eq!(message["type"], 3);
    assert_eq!(message["call"]["participants"], json!([ME, JUNIPER]));
    assert!(message["call"]["ended_timestamp"].is_string());
    assert!(message["edited_timestamp"].is_null());
}

#[test]
fn a_bot_never_picks_up() {
    let mut world = lounge();
    let direct = call(&mut world, BEACON);

    for _ in 0..40 {
        pass(&mut world, 1_000);
    }

    assert_eq!(world.callers_in(&direct), [ME]);
    assert!(world.calls[&direct].ringing.is_empty());
}

#[test]
fn an_unanswered_friend_gives_up() {
    let mut world = lounge();
    world
        .act(JUNIPER, "", "", Act::Ring)
        .expect("a ringing phone");
    let direct = world.direct_with(JUNIPER).expect("a channel").to_owned();
    assert_eq!(world.calls[&direct].ringing, [ME]);

    pass(&mut world, 29_000);
    assert!(world.calls.contains_key(&direct));

    let events = pass(&mut world, 1_000);
    assert!(events.contains(&"CALL_DELETE".to_owned()));
    assert!(world.voices.is_empty());
    assert_eq!(
        last(&world, &direct)["call"]["participants"],
        json!([JUNIPER])
    );
}

#[test]
fn declining_ends_the_call() {
    let mut world = lounge();
    world
        .act(JUNIPER, "", "", Act::Ring)
        .expect("a ringing phone");
    let direct = world.direct_with(JUNIPER).expect("a channel").to_owned();
    let answer = world.request(
        "POST",
        &format!("/channels/{direct}/call/stop-ringing"),
        &json!({}),
    );
    assert!(answer.status < 300);
    pass(&mut world, 100);

    assert!(world.calls.is_empty());
}

#[test]
fn a_server_channel_does_not_ring() {
    let mut world = lounge();

    assert!(!world.ring("1580000000000001004", ME));
    sit(&mut world, "1580000000000001004");
    assert_eq!(world.voice_of(ME), Some("1580000000000001004"));
    assert_eq!(world.voices[ME]["guild_id"], "1575508337838006282");
}
