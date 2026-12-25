use astral_lua::host::shared_gets::{expire, finish, key_of, leave, start};
use serde_json::{Value, json};

fn get(url: &str) -> Value {
    json!({ "url": url, "method": "GET", "headers": {}, "timeout_ms": 15000 })
}

#[test]
fn identical_gets_share_one_request() {
    let options = get("https://share.test/a");

    assert!(start(1001, &options).is_some());
    assert!(start(1002, &options).is_none());

    let response = json!({ "status": 200, "ok": true, "body": "a" });
    let (replacement, recipients) = finish(1001, &response);

    assert_eq!((replacement, recipients), (None, vec![1001, 1002]));
    assert!(start(1003, &options).is_some());
    assert_eq!(finish(1003, &response).1, vec![1003]);
}

#[test]
fn timeouts_share_but_headers_and_methods_split() {
    let mut longer = get("https://share.test/b");
    longer["timeout_ms"] = json!(30000);
    let mut accepted = get("https://share.test/b");
    accepted["headers"]["Accept"] = json!("text/plain");
    let mut posted = get("https://share.test/b");
    posted["method"] = json!("POST");

    assert_eq!(key_of(&get("https://share.test/b")), key_of(&longer));
    assert_ne!(key_of(&get("https://share.test/b")), key_of(&accepted));
    assert_eq!(key_of(&posted), None);
}

#[test]
fn a_cancelled_leader_keeps_the_request_for_its_followers() {
    let options = get("https://share.test/");

    assert!(start(2001, &options).is_some());
    assert!(start(2002, &options).is_none());
    assert!(!leave(2001));
    assert!(!leave(2002));
    assert!(leave(2001));
    assert!(start(2003, &options).is_some());
    assert!(leave(2003));
}

#[test]
fn etags_revalidate_and_a_304_returns_the_cached_response() {
    let options = get("https://share.test/d");
    let fresh =
        json!({ "status": 200, "ok": true, "headers": { "ETag": "\"v1\"" }, "body": "cached" });

    start(3001, &options);
    finish(3001, &fresh);

    let sent = start(3002, &options).expect("leader sends");
    assert_eq!(sent["headers"]["If-None-Match"], json!("\"v1\""));

    let (replacement, recipients) =
        finish(3002, &json!({ "status": 304, "ok": false, "body": "" }));
    assert_eq!((replacement, recipients), (Some(fresh), vec![3002]));
}

#[test]
fn no_store_and_plugin_validators_skip_the_cache() {
    let options = get("https://share.test/e");

    start(4001, &options);
    finish(
        4001,
        &json!({ "status": 200, "ok": true, "headers": { "etag": "x", "cache-control": "no-store" }, "body": "" }),
    );
    let sent = start(4002, &options).expect("leader sends");
    assert!(sent["headers"].get("If-None-Match").is_none());
    finish(
        4002,
        &json!({ "status": 200, "ok": true, "headers": { "etag": "y" }, "body": "" }),
    );

    let mut own = options.clone();
    own["headers"]["if-none-match"] = json!("mine");
    let sent = start(4003, &own).expect("leader sends");
    assert_eq!(
        sent["headers"].as_object().map(|headers| headers.len()),
        Some(1)
    );
    let (replacement, _) = finish(4003, &json!({ "status": 304, "ok": false, "body": "" }));
    assert_eq!(replacement, None);
}

fn get_within(url: &str, timeout: u64) -> Value {
    let mut options = get(url);
    options["timeout_ms"] = json!(timeout);
    options
}

#[test]
fn a_patient_get_does_not_depend_on_an_impatient_one() {
    let url = "https://share.test/patient";
    let failed = json!({ "status": 0, "ok": false, "error": "timeout" });
    let answered = json!({ "status": 200, "ok": true, "body": "late" });

    assert!(start(6001, &get_within(url, 1000)).is_some());
    assert!(start(6002, &get_within(url, 30_000)).is_some());
    assert!(start(6003, &get_within(url, 20_000)).is_none());
    assert_eq!(finish(6001, &failed).1, vec![6001]);
    assert_eq!(finish(6002, &answered).1, vec![6002, 6003]);
}

#[test]
fn an_impatient_get_stops_waiting_for_the_shared_answer() {
    let url = "https://share.test/impatient";

    assert!(start(7001, &get_within(url, 30_000)).is_some());
    assert!(start(7002, &get_within(url, 1000)).is_none());
    assert!(expire(7002));
    assert!(!expire(7002));
    assert!(!expire(7001));
    assert_eq!(
        finish(7001, &json!({ "status": 200, "ok": true })).1,
        vec![7001]
    );
    assert!(!expire(7001));
}
