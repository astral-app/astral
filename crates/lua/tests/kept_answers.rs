use std::time::{Duration, Instant};

use astral_lua::host::kept_answers::{configure, forget, may_keep, read, remember};
use astral_lua::host::shared_gets::{SharedGets, key_of};
use serde_json::{Value, json};

fn get(url: &str) -> Value {
    json!({ "url": url, "method": "GET", "headers": { "Accept": "text/plain" } })
}

fn answer() -> Value {
    json!({ "status": 200, "ok": true, "headers": { "ETag": "\"v1\"" }, "body": "list" })
}

fn soon(met: impl Fn() -> bool) -> bool {
    let started = Instant::now();

    while !met() {
        if started.elapsed() > Duration::from_secs(5) {
            return false;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    true
}

#[test]
fn personal_answers_are_never_kept() {
    let open = get("https://kept.test/list?page=2");
    let mut signed = open.clone();
    signed["headers"]["X-Api-Key"] = json!("mine");
    let mut private = answer();
    private["headers"]["Cache-Control"] = json!("private, max-age=60");
    let mut cookie = answer();
    cookie["headers"]["Set-Cookie"] = json!("id=1");

    assert!(may_keep(&open, &answer()));
    assert!(!may_keep(&signed, &answer()));
    assert!(!may_keep(
        &get("https://kept.test/list?api_key=mine"),
        &answer()
    ));
    assert!(!may_keep(&get("https://me:mine@kept.test/list"), &answer()));
    assert!(!may_keep(&open, &private) && !may_keep(&open, &cookie));
}

#[test]
fn the_next_launch_asks_whether_an_answer_changed() {
    let state = std::env::temp_dir().join(format!("astral-kept-answers-{}", std::process::id()));
    configure(&state);
    let options = get("https://kept.test/list");
    let key = key_of(&options).expect("a shareable request");
    let mut first = SharedGets::new();
    first.start(1, &options);
    first.finish(1, &answer());
    assert!(soon(|| read(&key).is_some()));

    let mut next = SharedGets::new();
    let sent = next.start(2, &options).expect("the leader sends");
    assert_eq!(sent["headers"]["If-None-Match"], json!("\"v1\""));
    let unchanged = json!({ "status": 304, "ok": false, "body": "" });
    let (kept, _) = next.finish(2, &unchanged);
    assert_eq!(kept.expect("the kept answer")["body"], json!("list"));

    remember("other", &answer());
    forget(&key);
    assert!(read(&key).is_none());
    assert!(soon(
        || std::fs::read_dir(state.join("web-answers")).is_ok_and(|files| files.count() == 1)
    ));
    let _ = std::fs::remove_dir_all(state);
}
