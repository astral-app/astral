use astral_tools::cloudflare_limits::{limits, report};
use serde_json::json;

fn account(requests: u64, awake: f64) -> serde_json::Value {
    json!({
        "requests": [{ "sum": { "requests": requests } }],
        "database": [],
        "keys": [
            { "dimensions": { "actionType": "read" }, "sum": { "requests": 50 } },
            { "dimensions": { "actionType": "write" }, "sum": { "requests": 200 } },
        ],
        "objects": [],
        "awake": [{ "sum": { "rowsRead": 1, "rowsWritten": 2, "duration": awake } }],
        "files": [
            { "dimensions": { "actionType": "GetObject" }, "sum": { "requests": 3 } },
            { "dimensions": { "actionType": "PutObject" }, "sum": { "requests": 4 } },
            { "dimensions": { "actionType": "ListObjects" }, "sum": { "requests": 5 } },
            { "dimensions": { "actionType": "DeleteObject" }, "sum": { "requests": 6 } },
        ],
    })
}

#[test]
fn usage_is_read_per_limit() {
    let found = limits(&account(70_000, 0.0));
    let used = |name: &str| {
        found
            .iter()
            .find(|limit| limit.name == name)
            .expect(name)
            .used
    };

    assert_eq!(used("Worker requests today"), 70_000);
    assert_eq!(used("KV reads today"), 50);
    assert_eq!(used("KV writes today"), 200);
    assert_eq!(used("R2 writes and lists this month"), 9);
    assert_eq!(used("R2 reads this month"), 3);
    assert_eq!(used("Database rows read today"), 0);
}

#[test]
fn only_a_close_limit_is_reported() {
    assert_eq!(report(&limits(&account(69_999, 0.0)), 70), None);

    let text = report(&limits(&account(70_000, 0.0)), 70).expect("a report");
    assert!(
        text.contains("| Worker requests today | 70000 | 100000 | 70% |"),
        "{text}"
    );
    assert!(!text.contains("KV reads"), "{text}");
}

#[test]
fn the_bot_alone_does_not_set_off_the_warning() {
    assert_eq!(report(&limits(&account(0, 11_059.0)), 70), None);
    assert!(report(&limits(&account(0, 12_400.0)), 70).is_some());
}
