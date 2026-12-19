use astral_core::app::unloaded_mentions::{drawn_mentions, shows_unloaded_user, unloaded_users};
use serde_json::json;

#[test]
fn every_drawn_mention_is_read_in_order() {
    let message = json!({
        "content": "hi <@111111111111111111> and <@!222222222222222222>, not <@12> or <@&333333333333333333>",
        "embeds": [{
            "author": {"name": "<@444444444444444444>"},
            "fields": [{"name": "x", "value": "<@111111111111111111>"}],
            "footer": {"text": "<@555555555555555555>"}
        }]
    });

    assert_eq!(
        drawn_mentions(&message),
        [
            "111111111111111111",
            "222222222222222222",
            "444444444444444444",
            "555555555555555555",
            "111111111111111111",
        ]
    );
}

#[test]
fn only_users_phoenix_has_not_loaded_are_requested() {
    let message = json!({
        "content": "<@111111111111111111> <@222222222222222222> <@333333333333333333> <@333333333333333333>",
        "mentions": [{"id": "111111111111111111"}]
    });

    assert_eq!(
        unloaded_users(&message, |user| user == "222222222222222222"),
        ["333333333333333333"]
    );
    assert!(shows_unloaded_user("hey \u{2068}@unknown-user\u{2069}"));
    assert!(!shows_unloaded_user("hey @someone"));
}
