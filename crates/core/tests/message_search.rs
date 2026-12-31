use std::path::{Path, PathBuf};

use astral_core::discord::search::{forget_gone_accounts_in, match_expression, search_in};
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

fn stored(name: &str, owner: &str) -> (PathBuf, PathBuf, Database) {
    let work = std::env::temp_dir().join(format!(
        "astral-message-search-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&work);
    let store = work.join("store").join(owner).join("cache.sqlite");
    std::fs::create_dir_all(store.parent().expect("store folder")).expect("store folder");
    let phoenix = Database::open(
        &store.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("phoenix store");
    assert!(phoenix.execute("CREATE TABLE messages (k TEXT PRIMARY KEY, v BLOB)"));

    (work, store, phoenix)
}

fn files_holding(directory: &Path, text: &str) -> Vec<PathBuf> {
    std::fs::read_dir(directory)
        .expect("search folder")
        .flatten()
        .map(|file| file.path())
        .filter(|path| {
            std::fs::read(path)
                .expect("search file")
                .windows(text.len())
                .any(|window| window.eq_ignore_ascii_case(text.as_bytes()))
        })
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
    let (work, store, phoenix) = stored("follow", AUTHOR);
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
        search_in(&index, &store, query, channel, 10)
            .expect("search")
            .messages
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

#[test]
fn a_first_search_finds_the_newest_of_many_messages() {
    let (work, store, phoenix) = stored("newest-first", "200000000000000002");
    let index = work.join("search");
    assert!(phoenix.execute("BEGIN"));

    for number in 0..25_000 {
        put(
            &phoenix,
            CHANNEL,
            &(500_000_000_000_000_000_u64 + number).to_string(),
            match number {
                0 => "the oldest walrus",
                24_999 => "the newest walrus",
                _ => "nothing here",
            },
        );
    }

    assert!(phoenix.execute("COMMIT"));
    let first = search_in(&index, &store, "walrus", None, 10).expect("first search");
    assert_eq!(ids(&first.messages), ["500000000000024999"]);
    assert!(first.catching_up);

    let second = search_in(&index, &store, "walrus", None, 10).expect("second search");
    assert_eq!(second.messages.len(), 2);
    assert!(!second.catching_up);
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn deleted_text_leaves_the_files_and_its_row_can_be_used_again() {
    let (work, store, phoenix) = stored("erased", "200000000000000003");
    let index = work.join("search");

    let search = |query: &str| {
        search_in(&index, &store, query, None, 10)
            .expect("search")
            .messages
    };

    put(&phoenix, CHANNEL, "500000000000000001", "stays around");
    put(&phoenix, CHANNEL, "500000000000000002", "secretword");

    assert_eq!(ids(&search("secretword")), ["500000000000000002"]);
    assert!(!files_holding(&index, "secretword").is_empty());

    remove(&phoenix, CHANNEL, "500000000000000002");
    put(&phoenix, CHANNEL, "500000000000000003", "replacement");

    assert_eq!(ids(&search("replacement")), ["500000000000000003"]);
    assert!(search("secretword").is_empty());
    assert_eq!(files_holding(&index, "secretword"), Vec::<PathBuf>::new());
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn the_index_of_a_removed_account_is_deleted() {
    let (work, store, phoenix) = stored("gone", "200000000000000004");
    let index = work.join("search");
    let stores = work.join("store");
    put(&phoenix, CHANNEL, "500000000000000001", "hello");
    search_in(&index, &store, "hello", None, 10).expect("search");

    forget_gone_accounts_in(&index, &stores);
    assert_eq!(files_holding(&index, "hello").len(), 1);

    drop(phoenix);
    std::fs::remove_dir_all(store.parent().expect("account folder")).expect("removed account");
    forget_gone_accounts_in(&index, &stores);
    assert_eq!(std::fs::read_dir(&index).expect("search folder").count(), 0);
    let _ = std::fs::remove_dir_all(&work);
}
