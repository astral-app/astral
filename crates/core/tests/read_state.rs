use astral_core::discord::cache::read_state_summary;
use serde_json::json;

#[test]
fn a_newer_channel_message_is_unread() {
    let stored = json!({ "ack_message_id": "100", "last_message_id": "100", "mention_count": 2, "badge_count": 1 });
    let channel = json!({ "id": "9", "last_message_id": "150" });
    let summary = read_state_summary(&stored, Some(&channel));

    assert_eq!(summary["unread"], true);
    assert_eq!(summary["last_message_id"], "150");
    assert_eq!(summary["mention_count"], 2);
    assert_eq!(summary["badge_count"], 1);
}

#[test]
fn a_channel_read_up_to_its_newest_message_is_read() {
    let stored = json!({ "ack_message_id": "150", "last_message_id": "150", "mention_count": 0 });
    let channel = json!({ "id": "9", "last_message_id": "150" });

    assert_eq!(read_state_summary(&stored, Some(&channel))["unread"], false);
}

#[test]
fn snowflakes_compare_as_numbers() {
    let stored = json!({ "ack_message_id": "99", "last_message_id": "99" });
    let channel = json!({ "last_message_id": "100" });

    assert_eq!(read_state_summary(&stored, Some(&channel))["unread"], true);
}

#[test]
fn a_missing_channel_falls_back_to_the_stored_newest() {
    let stored = json!({ "ack_message_id": "5", "last_message_id": "7" });

    assert_eq!(read_state_summary(&stored, None)["unread"], true);
}
