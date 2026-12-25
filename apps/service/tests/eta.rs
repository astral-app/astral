use astral_service::eta::{SERVER, answer};
use serde_json::{Value, json};

fn message(content: &str) -> Value {
    json!({
        "t": "MESSAGE_CREATE",
        "d": {
            "id": "5", "channel_id": "7", "guild_id": SERVER, "type": 0,
            "author": { "id": "9" }, "content": content,
        },
    })
}

#[test]
fn anyone_who_asks_for_an_eta_gets_a_no() {
    for content in ["eta?", "what's the ETA on iOS 27", "any ETAs", "**eta**"] {
        let (channel, reply) = answer(&message(content)).expect("an answer");

        assert_eq!(channel, "7");
        assert_eq!(reply["content"], "no");
        assert_eq!(reply["message_reference"]["message_id"], "5");
        assert_eq!(reply["allowed_mentions"], json!({ "parse": [] }));
    }
}

#[test]
fn other_messages_stay_unanswered() {
    for content in ["beta when", "metadata", "https://a.test/eta", ""] {
        assert_eq!(answer(&message(content)), None, "{content}");
    }

    let mut by_bot = message("eta?");
    by_bot["d"]["author"]["bot"] = json!(true);
    let mut elsewhere = message("eta?");
    elsewhere["d"]["guild_id"] = json!("1");
    let mut edited = message("eta?");
    edited["t"] = json!("MESSAGE_UPDATE");

    for event in [by_bot, elsewhere, edited] {
        assert_eq!(answer(&event), None);
    }
}
