use std::time::{Duration, Instant};

use astral_core::discord::cache as discord;
use astral_core::lua::host::unloaded::refresh_when_loaded;
use astral_core::support::sqlite_api::{self as sqlite, Database};
use astral_core::wire::refresh_scope::{Refreshing, current};
use serde_json::json;

const OWNER: &str = "200000000000000001";
const CHANNEL: &str = "400000000000000001";
const LATE: u64 = 500_000_000_000_000_001;
const STORED: u64 = 500_000_000_000_000_002;

fn store(database: &Database, message: u64) {
    let value = json!({
        "id": message.to_string(),
        "channel_id": CHANNEL,
        "content": "late",
        "author": { "id": OWNER },
    });
    let (key, value) = (format!("{CHANNEL:0>20}:{message:0>20}"), value.to_string());
    let mut statement = database.prepare(
        "INSERT INTO messages (k, v) VALUES (?, ?)",
        &[key.as_bytes(), value.as_bytes()],
    );
    assert_eq!(statement.step(), sqlite::DONE);
}

/// The messages the waiting redraw is limited to. A full redraw counts as none.
fn drawn_again() -> Vec<u64> {
    let _refreshing = Refreshing::begin(false);

    current()
        .map(|scope| scope.messages.iter().copied().collect())
        .unwrap_or_default()
}

#[test]
fn a_message_is_drawn_again_once_it_is_stored() {
    let root = crate::support::work("unloaded-message");
    let account = root.join("store").join(OWNER);
    std::fs::create_dir_all(&account).unwrap();
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .unwrap();
    assert!(database.execute("CREATE TABLE messages (k TEXT PRIMARY KEY, v BLOB)"));
    store(&database, STORED);
    discord::set_data_directory(&root.to_string_lossy());
    discord::set_current_user(OWNER);
    drawn_again();

    refresh_when_loaded(CHANNEL, STORED);
    refresh_when_loaded(CHANNEL, LATE);
    refresh_when_loaded(CHANNEL, LATE);
    std::thread::sleep(Duration::from_millis(400));
    assert!(drawn_again().is_empty(), "nothing new is stored yet");

    store(&database, LATE);
    let began = Instant::now();

    loop {
        let again = drawn_again();

        if !again.is_empty() {
            assert_eq!(again, [LATE]);
            break;
        }

        assert!(began.elapsed() < Duration::from_secs(10), "never drawn");
        std::thread::sleep(Duration::from_millis(50));
    }

    std::fs::remove_dir_all(root).unwrap();
}
