use astral_service::rooms::{
    MESSAGES_PER_WINDOW, Member, WINDOW_MS, passed_on, valid_room, welcome,
};

use serde_json::json;

#[test]
fn a_room_is_named_by_a_digest() {
    assert!(valid_room("0123456789abcdef0123456789abcdef"));
    assert!(!valid_room("0123456789abcdef"));
    assert!(!valid_room("0123456789ABCDEF0123456789ABCDEF"));
    assert!(!valid_room("../../v1/account/sessions/000000"));
}

#[test]
fn a_member_may_send_again_once_the_window_passed() {
    let mut member = Member::new("a1".to_owned());

    for _ in 0..MESSAGES_PER_WINDOW {
        assert!(member.may_send(WINDOW_MS));
    }

    assert!(!member.may_send(WINDOW_MS + 1));
    assert!(member.may_send(WINDOW_MS * 2));
}

#[test]
fn members_hear_random_names_and_nothing_else() {
    assert_eq!(
        welcome("a1", &["b2".to_owned()]),
        json!({ "event": "welcome", "me": "a1", "members": ["b2"] })
    );
    assert_eq!(
        passed_on("a1", "sealed"),
        json!({ "event": "message", "from": "a1", "data": "sealed" })
    );
}
