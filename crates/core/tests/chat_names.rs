use std::path::PathBuf;

use serde_json::{Value, json};

use astral_core::app::forwarded_notifications::{notice, title_of};
use astral_core::discord::chat_names::chat_in;
use astral_core::support::sqlite_api::{self as sqlite, Database};

const BOTCAVE: &str = "100000000000000001";
const OTHER: &str = "100000000000000002";
const WORKSHOP: &str = "200000000000000009";
const BOTCAVE_GENERAL: &str = "200000000000000001";
const OTHER_GENERAL: &str = "200000000000000002";
const RELEASES: &str = "200000000000000003";
const ROBIN: &str = "300000000000000001";
const SAM: &str = "300000000000000002";
const OTHER_SAM: &str = "300000000000000003";
const ROBIN_CHAT: &str = "400000000000000001";
const SAM_CHAT: &str = "400000000000000002";
const OTHER_SAM_CHAT: &str = "400000000000000003";
const TRIP: &str = "400000000000000009";

fn padded(id: &str) -> String {
    format!("{id:0>20}")
}

fn insert(database: &Database, table: &str, key: &str, value: &Value) {
    assert!(database.execute(&format!("INSERT INTO {table} VALUES ('{key}', '{value}')")));
}

fn channel(database: &Database, guild: &str, id: &str, value: &Value) {
    let key = format!("{}:{}", padded(guild), padded(id));
    insert(database, "channels", &key, value);
}

fn person(database: &Database, id: &str, name: &str, chat: &str) {
    let user = json!({"username": format!("user{id}"), "global_name": name});
    insert(database, "users", &padded(id), &user);
    channel(database, "0", chat, &json!({"recipient_ids": [id]}));
}

fn store(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("astral-{name}-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);

    let database = Database::open(
        &path.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .unwrap();

    for table in ["guilds", "channels", "users", "relationships"] {
        assert!(database.execute(&format!(
            "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
        )));
    }

    for (id, name) in [(BOTCAVE, "Botcave"), (OTHER, "Elsewhere")] {
        let guild = json!({"properties": {"name": name}});
        insert(&database, "guilds", &padded(id), &guild);
    }

    for (guild, id, value) in [
        (BOTCAVE, WORKSHOP, json!({"name": "Workshop"})),
        (
            BOTCAVE,
            BOTCAVE_GENERAL,
            json!({"name": "general", "parent_id": WORKSHOP}),
        ),
        (OTHER, OTHER_GENERAL, json!({"name": "general"})),
        (OTHER, RELEASES, json!({"name": "releases"})),
        (
            "0",
            TRIP,
            json!({"name": "Trip", "recipient_ids": [ROBIN, SAM]}),
        ),
    ] {
        channel(&database, guild, id, &value);
    }

    person(&database, ROBIN, "Robin", ROBIN_CHAT);
    person(&database, SAM, "Sam", SAM_CHAT);
    person(&database, OTHER_SAM, "Sam", OTHER_SAM_CHAT);
    insert(
        &database,
        "relationships",
        &padded(SAM),
        &json!({"nickname": "Sammy"}),
    );

    path
}

#[test]
fn a_notification_leads_to_the_chat_its_title_names() {
    let store = store("chat-names");

    for (title, subtitle, expected) in [
        ("Robin", "", ROBIN_CHAT),
        ("Sammy", "", SAM_CHAT),
        ("Robin", "Trip", TRIP),
        ("Robin (#releases, News)", "", RELEASES),
        ("Robin (#general, Workshop)", "", BOTCAVE_GENERAL),
        ("Robin", "#general (Elsewhere)", OTHER_GENERAL),
    ] {
        assert_eq!(
            chat_in(&store, title, subtitle).as_deref(),
            Some(expected),
            "{title} {subtitle}"
        );
    }

    let _ = std::fs::remove_file(store);
}

#[test]
fn a_notification_that_fits_several_chats_leads_to_none() {
    let store = store("chat-names-unclear");

    for title in ["Sam", "Robin (#general, Somewhere)", "Nobody"] {
        assert_eq!(chat_in(&store, title, ""), None, "{title}");
    }

    let _ = std::fs::remove_file(store);
}

#[test]
fn a_forwarded_notification_keeps_what_discord_wrote() {
    assert_eq!(title_of("Robin", " "), "Robin");
    assert_eq!(title_of("Robin", "Trip"), "Robin · Trip");
    assert_eq!(notice("Robin", "hello", None).body, "hello");
    assert_eq!(notice("Robin", "hello", None).group, "");
    assert_eq!(
        notice("Robin", "hello", Some(ROBIN_CHAT)).group,
        format!("astral/{ROBIN_CHAT}")
    );
}
