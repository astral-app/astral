use astral_core::discord::search::{match_expression, search_in};
use astral_core::support::sqlite_api::{self as sqlite, Database};
use serde_json::json;

const CHANNEL: &str = "400000000000000001";
const OTHER_CHANNEL: &str = "400000000000000002";
const AUTHOR: &str = "200000000000000001";

fn key(channel: &str, message: &str) -> String {
    format!("{channel:0>20}:{message:0>20}")
}

fn put(database: &Database, channel: &str, message: &str, content: &str) {
    let value = json!({
        "id": message,
        "channel_id": channel,
        "content": content,
        "author": { "id": AUTHOR },
    })
    .to_string();
    let key = key(channel, message);
    let mut statement = database.prepare(
        "INSERT OR REPLACE INTO messages (k, v) VALUES (?, ?)",
        &[key.as_bytes(), value.as_bytes()],
    );
    assert_eq!(statement.step(), sqlite::DONE);
}

fn remove(database: &Database, channel: &str, message: &str) {
    let key = key(channel, message);
    let mut statement = database.prepare("DELETE FROM messages WHERE k = ?", &[key.as_bytes()]);
    assert_eq!(statement.step(), sqlite::DONE);
}

fn ids(found: &[serde_json::Value]) -> Vec<String> {
    found
        .iter()
        .map(|row| row["message_id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn quotes_terms_and_prefixes_the_last() {
    assert_eq!(
        match_expression("hello \"wor"),
        Some("\"hello\" \"\"\"wor\"*".to_owned())
    );
    assert_eq!(match_expression("   "), None);
}

#[test]
fn finds_follows_edits_and_drops_deleted_messages() {
    let work = std::env::temp_dir().join(format!("astral-message-search-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let store = work.join("store").join(AUTHOR).join("cache.sqlite");
    std::fs::create_dir_all(store.parent().expect("store folder")).expect("store folder");
    let phoenix = Database::open(
        &store.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("phoenix store");
    assert!(phoenix.execute("CREATE TABLE messages (k TEXT PRIMARY KEY, v BLOB)"));
    put(
        &phoenix,
        CHANNEL,
        "500000000000000001",
        "Lunch at the café?",
    );
    put(
        &phoenix,
        CHANNEL,
        "500000000000000002",
        "the build is green",
    );
    put(
        &phoenix,
        OTHER_CHANNEL,
        "500000000000000003",
        "cafeteria closed",
    );

    let index = work.join("search");
    let search = |query: &str, channel: Option<&str>| {
        search_in(&index, &store, query, channel, 10).expect("search")
    };

    assert_eq!(
        ids(&search("cafe", None)),
        ["500000000000000003", "500000000000000001"]
    );
    assert_eq!(ids(&search("cafe", Some(CHANNEL))), ["500000000000000001"]);
    assert_eq!(search("build", None)[0]["author_id"], AUTHOR);

    put(&phoenix, CHANNEL, "500000000000000002", "the build is red");
    remove(&phoenix, CHANNEL, "500000000000000001");

    assert!(search("green", None).is_empty());
    assert_eq!(search("red", None)[0]["content"], "the build is red");
    assert_eq!(ids(&search("cafe", None)), ["500000000000000003"]);
    let _ = std::fs::remove_dir_all(&work);
}
