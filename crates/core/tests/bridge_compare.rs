use astral_core::app::bridge_compare::{Comparison, Kind, Side, endpoint};

use serde_json::json;

#[test]
fn an_endpoint_holds_no_id_token_name_or_query() {
    assert_eq!(
        endpoint(
            "GET",
            "https://discord.com/api/v9/channels/123456789012345678/messages?limit=50"
        ),
        "GET discord.com/api/v9/channels/*/messages"
    );
    assert_eq!(
        endpoint(
            "POST",
            "https://discord.com/api/v9/webhooks/1234/aVeryLongTokenThatNobodyMayEverReadInAnyReport"
        ),
        "POST discord.com/api/v9/webhooks/*/*"
    );
    assert_eq!(
        endpoint(
            "PUT",
            "https://discord.com/api/v9/channels/1/messages/2/reactions/%F0%9F%91%8D/@me"
        ),
        "PUT discord.com/api/v9/channels/*/messages/*/reactions/*/*"
    );
}

#[test]
fn a_request_only_one_side_saw_is_named() {
    let mut seen = Comparison::default();
    let both = "GET discord.com/api/v9/users";
    seen.note(Side::Bridge, Kind::Request, both.into());
    seen.note(Side::Hooks, Kind::Request, both.into());
    seen.note(
        Side::Hooks,
        Kind::Request,
        "POST discord.com/api/v9/science".into(),
    );
    let report = seen.report();

    assert_eq!(report["requests"]["bridge"], 1);
    assert_eq!(report["requests"]["hooks"], 2);
    assert_eq!(
        report["requests"]["different"],
        json!([{"what": "POST discord.com/api/v9/science", "bridge": 0, "hooks": 1}])
    );
}

#[test]
fn a_reply_is_described_without_its_values() {
    let mut seen = Comparison::default();
    seen.note_shape(
        "@http",
        &json!({"status": 200, "body": "a private message", "headers": [["set-cookie", "secret"]]}),
    );
    let report = seen.report().to_string();

    assert!(report.contains("status"));
    assert!(!report.contains("private"));
    assert!(!report.contains("secret"));
    assert!(!report.contains("200"));
}

#[test]
fn a_long_run_stays_small() {
    let mut seen = Comparison::default();

    for index in 0..2000 {
        seen.note(Side::Hooks, Kind::Request, format!("GET host/{index}"));
    }

    let report = seen.report();
    assert_eq!(report["requests"]["hooks"], 500);
    assert_eq!(report["leftOut"], 1500);
}
