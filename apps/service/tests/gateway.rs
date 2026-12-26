use astral_service::gateway::{
    CONNECT_GAP_MS, INTENTS, Link, STATUS, Step, identify, is_bot, lease_left,
};
use serde_json::json;

#[test]
fn signs_in_as_a_phone_with_the_studio_as_its_status() {
    let message = identify("secret", INTENTS);

    assert_eq!(message["op"], 2);
    assert_eq!(message["d"]["intents"], 0x8200);
    assert_eq!(message["d"]["properties"]["browser"], "Discord iOS");
    let activity = &message["d"]["presence"]["activities"][0];
    assert_eq!(activity["type"], 4);
    assert_eq!(activity["state"], STATUS);
}

#[test]
fn answers_hello_with_the_sign_in_and_beats_on_time() {
    let mut link = Link::opened(INTENTS);
    let hello = json!({ "op": 10, "d": { "heartbeat_interval": 30_000 }, "s": null });

    assert_eq!(link.receive(&hello, "secret").expect("an answer")["op"], 2);
    assert_eq!(link.beat_ms(), 30_000);
    link.receive(&json!({ "op": 0, "t": "READY", "s": 7, "d": {} }), "secret");
    assert_eq!(link.step(Some(1)), Step::Beat);
    assert_eq!(link.beat(), json!({ "op": 1, "d": 7 }));
}

#[test]
fn connects_again_when_a_beat_stays_unanswered() {
    let mut link = Link::opened(INTENTS);

    link.beat();
    assert_eq!(link.step(Some(CONNECT_GAP_MS)), Step::Connect);
    link.receive(&json!({ "op": 11 }), "secret");
    assert_eq!(link.step(Some(CONNECT_GAP_MS)), Step::Beat);
}

#[test]
fn waits_between_two_connections() {
    let mut link = Link::opened(INTENTS);

    link.receive(&json!({ "op": 7, "d": null }), "secret");
    assert_eq!(link.step(Some(20_000)), Step::Wait(CONNECT_GAP_MS - 20_000));
    assert_eq!(Link::default().step(None), Step::Connect);
}

#[test]
fn stands_in_only_while_the_bot_holds_no_lease() {
    assert_eq!(lease_left(Some(5_000.0), 2_000), Some(3_000));
    assert_eq!(lease_left(Some(5_000.0), 5_000), None);
    assert_eq!(lease_left(Some(5_000.0), 6_000), None);
    assert_eq!(lease_left(None, 6_000), None);
}

#[test]
fn only_the_bot_itself_gets_the_lease() {
    assert!(is_bot(Some("Bot secret"), "secret"));
    assert!(!is_bot(Some("Bot other"), "secret"));
    assert!(!is_bot(Some("secret"), "secret"));
    assert!(!is_bot(None, "secret"));
}
