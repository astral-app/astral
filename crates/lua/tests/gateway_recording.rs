use std::collections::HashMap;

use astral_lua::host::gateway_recording::{note, sanitize, start, stop};
use serde_json::json;

#[test]
fn recorded_dispatches_keep_their_shape_without_ids_or_personal_text() {
    let mut ids = HashMap::new();
    let message = json!({
        "id": "1234567890123456789",
        "channel_id": "1234567890123456790",
        "author": {"id": "1234567890123456791", "username": "someone", "email": "a@b.c"},
        "content": "my secret plans",
        "timestamp": "2026-12-11T10:00:00.000000+00:00",
        "type": 0,
        "mentions": [{"id": "1234567890123456791"}],
        "reactions": [{"emoji": {"name": "👍"}, "count": 2}],
        "attachments": [{"url": "https://cdn.discordapp.com/x.png", "content_type": "image/png"}],
    });

    let clean = sanitize(&message, "", &mut ids);

    let placeholders = [&clean["id"], &clean["channel_id"], &clean["author"]["id"]];

    assert!(placeholders.iter().all(|id| {
        id.as_str()
            .is_some_and(|id| id.starts_with("100000000000000000"))
    }));
    assert_ne!(clean["id"], clean["channel_id"]);
    assert_eq!(ids.len(), 3);
    assert_eq!(clean["mentions"][0]["id"], clean["author"]["id"]);
    assert_eq!(clean["author"]["username"], "username 7");
    assert_eq!(clean["author"].get("email"), None);
    assert_eq!(clean["content"], "content 15");
    assert_eq!(clean["timestamp"], "2026-12-11T10:00:00.000000+00:00");
    assert_eq!(clean["type"], 0);
    assert_eq!(clean["reactions"][0]["emoji"]["name"], "👍");
    assert_eq!(clean["attachments"][0]["url"], serde_json::Value::Null);
    assert_eq!(clean["attachments"][0]["content_type"], "image/png");
}

#[test]
fn recording_collects_dispatches_only_while_on() {
    note(br#"{"op":0,"t":"TYPING_START","d":{"user_id":"1234567890123456789"}}"#);
    start();
    note(br#"{"op":0,"t":"READY","d":{}}"#);
    note(br#"{"op":0,"t":"TYPING_START","d":{"user_id":"1234567890123456789"}}"#);
    let recorded = stop();
    note(br#"{"op":0,"t":"TYPING_START","d":{}}"#);

    assert_eq!(recorded.as_array().map(Vec::len), Some(1));
    assert_eq!(recorded[0]["type"], "TYPING_START");
    assert_eq!(recorded[0]["data"]["user_id"], "1000000000000000001");
}
