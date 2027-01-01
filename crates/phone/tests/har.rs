use astral_phone::{Har, KeptAnswer};
use serde_json::{Value, json};

const STARTED_MS: i64 = 1_766_059_200_000;
const ANSWERED_MS: i64 = STARTED_MS + 42;

fn recorded() -> Har {
    let mut har = Har::default();
    har.started(
        1,
        &json!({ "url": "https://example.com/a", "method": "post", "headers": { "Content-Type": "application/json" }, "body": "{\"x\":1}" }),
        STARTED_MS,
    );
    har.completed(
        1,
        &json!({ "status": 201, "ok": true, "url": "https://example.com/a", "headers": { "content-type": "text/plain" }, "body": "made" }),
        ANSWERED_MS,
    );
    har.started(2, &json!({ "url": "https://example.com/png" }), STARTED_MS);
    har.completed(
        2,
        &json!({ "status": 200, "ok": true, "url": "https://example.com/png", "headers": {}, "body": "", "body_base64": "iVBORw0KGgo=" }),
        ANSWERED_MS,
    );
    har
}

#[test]
fn an_exchange_becomes_a_har_entry() {
    let exported = recorded().export("0.28.0");
    let entry = &exported["log"]["entries"][0];

    assert_eq!(exported["log"]["version"], "1.2");
    assert_eq!(entry["startedDateTime"], "2025-12-18T12:00:00.000000+00:00");
    assert_eq!(entry["time"], 42);
    assert_eq!(entry["request"]["method"], "POST");
    assert_eq!(entry["request"]["postData"]["mimeType"], "application/json");
    assert_eq!(entry["request"]["postData"]["text"], "{\"x\":1}");
    assert_eq!(entry["response"]["status"], 201);
    assert_eq!(entry["response"]["content"]["text"], "made");
    assert_eq!(
        exported["log"]["entries"][1]["response"]["content"]["encoding"],
        "base64"
    );
}

#[test]
fn a_loaded_har_answers_matching_requests() {
    let exported = recorded().export("0.28.0");
    let mut replay = Har::default();

    assert_eq!(replay.load(&exported), 2);

    let made = replay
        .answer(&json!({ "url": "https://example.com/a", "method": "POST" }))
        .expect("the recorded POST");
    assert_eq!(made["status"], 201);
    assert_eq!(made["ok"], true);
    assert_eq!(made["body"], "made");
    assert_eq!(made["headers"]["content-type"], "text/plain");

    let picture = replay
        .answer(&json!({ "url": "https://example.com/png" }))
        .expect("the recorded GET");
    assert_eq!(picture["body_base64"], "iVBORw0KGgo=");

    assert_eq!(
        replay.answer(&json!({ "url": "https://example.com/a" })),
        None::<Value>
    );
    assert!(
        replay
            .answer(&json!({ "url": "https://example.com/other" }))
            .is_none()
    );
}

#[test]
fn repeated_requests_replay_in_order_then_keep_the_last_answer() {
    let mut har = Har::default();

    for (request, body) in [(1, "first"), (2, "second")] {
        har.started(
            request,
            &json!({ "url": "https://example.com/poll" }),
            STARTED_MS,
        );
        har.completed(
            request,
            &json!({ "status": 200, "headers": {}, "body": body }),
            ANSWERED_MS,
        );
    }

    let mut replay = Har::default();
    replay.load(&har.export("0.28.0"));
    let poll = json!({ "url": "https://example.com/poll" });
    let bodies: Vec<Value> = (0..3)
        .filter_map(|_| replay.answer(&poll))
        .map(|answer| answer["body"].clone())
        .collect();

    assert_eq!(bodies, ["first", "second", "second"]);
}

#[test]
fn a_cancelled_request_leaves_no_entry() {
    let mut har = Har::default();
    har.started(7, &json!({ "url": "https://example.com/slow" }), STARTED_MS);
    har.cancelled(7);
    har.completed(7, &json!({ "status": 200 }), ANSWERED_MS);

    assert_eq!(har.export("0.28.0")["log"]["entries"], json!([]));
}

#[test]
fn an_answer_the_author_wrote_goes_before_recorded_ones_until_it_is_removed() {
    let mut har = recorded();
    let exported = har.export("0.28.0");
    har.load(&exported);
    let listed = har.list();
    assert_eq!(listed[0].url, "https://example.com/png");
    assert!(!listed[0].is_text);
    assert_eq!((listed[1].status, listed[1].took), (201, 42));
    assert_eq!(har.body(listed[1].id).as_deref(), Some("made"));

    let options = json!({ "url": "https://example.com/a", "method": "POST" });
    har.keep(&[KeptAnswer {
        method: "post".to_owned(),
        url: "https://example.com/a".to_owned(),
        status: 404,
        body: "{}".to_owned(),
    }]);

    for _ in 0..3 {
        let answer = har.answer(&options).expect("the written answer");
        assert_eq!(answer["status"], 404);
        assert_eq!(answer["ok"], false);
        assert_eq!(answer["body"], "{}");
    }

    har.keep(&[]);
    assert_eq!(
        har.answer(&options).expect("the recorded answer")["body"],
        "made"
    );
}
