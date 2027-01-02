use astral_core::discord::cache as discord;
use astral_core::discord::entities;
use astral_core::support::sqlite_api::{self as sqlite, Database};
use serde_json::json;

const GUILD: &str = "100000000000000001";
const OWNER: &str = "200000000000000001";
const USER: &str = "200000000000000002";
const OTHER_ACCOUNT: &str = "200000000000000003";
const ROLE: &str = "300000000000000001";
const CHANNEL: &str = "400000000000000001";
const MESSAGE: &str = "500000000000000001";
const EMOJI: &str = "600000000000000001";
const SPLIT_GUILD: &str = "100000000000000009";
const SPLIT_EMOJI: &str = "600000000000000009";
const FAR_EMOJI: &str = "600000000000000010";
const REACTED_EMOJI: &str = "600000000000000011";
const DM_CHANNEL: &str = "400000000000000002";
const UNLISTED_GUILD: &str = "900000000000000009";
const UNLISTED_CHANNEL: &str = "900000000000000010";
const UNLISTED_MESSAGE: &str = "900000000000000011";
const UNCACHED_CHANNEL: &str = "900000000000000012";
const UNCACHED_MESSAGE: &str = "900000000000000013";

/// The messages are searched in the background, so the answer comes a moment after the first question.
fn found_in_messages(emoji: &str) -> std::sync::Arc<serde_json::Value> {
    for _ in 0..200 {
        if let Some(found) = discord::emoji(emoji) {
            return found;
        }

        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    panic!("{emoji} was not found in any message");
}

fn padded(id: &str) -> String {
    format!("{id:0>20}")
}

fn insert(database: &Database, table: &str, key: &str, value: &serde_json::Value) {
    let text = value.to_string();
    let mut statement = database.prepare(
        &format!("INSERT INTO {table} (k, v) VALUES (?, ?)"),
        &[key.as_bytes(), text.as_bytes()],
    );
    assert_eq!(statement.step(), sqlite::DONE);
}

fn build_store() {
    let directory = std::env::temp_dir().join(format!("astral-discord-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let account = directory.join("store").join(OWNER);
    std::fs::create_dir_all(&account).unwrap();
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .unwrap();

    for table in [
        "guilds",
        "members",
        "users",
        "channels",
        "messages",
        "relationships",
        "channel_overwrites",
        "guild_emojis",
        "guild_stickers",
    ] {
        assert!(database.execute(&format!(
            "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
        )));
    }

    insert(
        &database,
        "guilds",
        &padded(SPLIT_GUILD),
        &json!({"properties": {"name": "Split", "owner_id": OWNER}, "roles": []}),
    );
    insert(
        &database,
        "guild_emojis",
        &padded(SPLIT_GUILD),
        &json!([{"id": SPLIT_EMOJI, "name": "blob_wave", "animated": false, "available": true}]),
    );
    insert(
        &database,
        "guilds",
        &padded(GUILD),
        &json!({"properties": {"name": "Botcave", "owner_id": OWNER}, "emojis": [{"id": EMOJI, "name": "party_blob", "animated": true}], "stickers": [{"id": "700000000000000001", "name": "wave", "available": false}], "roles": [
            {"id": GUILD, "name": "@everyone", "permissions": "1024", "position": 0},
            {"id": ROLE, "name": "Mods", "permissions": "8192", "color": 255, "position": 1}
        ]}),
    );
    insert(
        &database,
        "members",
        &format!("{}:{}", padded(GUILD), padded(USER)),
        &json!({"roles": [ROLE], "nick": "Tester", "flags": 2}),
    );
    insert(
        &database,
        "users",
        &padded(USER),
        &json!({
            "username": "tester",
            "global_name": "Test",
            "email": "x",
            "avatar_decoration_data": {"asset": "decoration"},
            "primary_guild": {"identity_enabled": true, "tag": "ADA", "badge": "badge", "identity_guild_id": GUILD}
        }),
    );
    insert(
        &database,
        "channels",
        &format!("{}:{}", padded(GUILD), padded(CHANNEL)),
        &json!({"name": "general"}),
    );
    insert(
        &database,
        "channels",
        &format!("{}:{}", padded("0"), padded(DM_CHANNEL)),
        &json!({"recipient_ids": [OWNER, USER]}),
    );
    insert(
        &database,
        "channels",
        &format!("{}:{}", padded(UNLISTED_GUILD), padded(UNLISTED_CHANNEL)),
        &json!({"name": "unlisted"}),
    );
    insert(
        &database,
        "messages",
        &format!("{}:{}", padded(UNLISTED_CHANNEL), padded(UNLISTED_MESSAGE)),
        &json!({"content": "hi"}),
    );
    insert(
        &database,
        "messages",
        &format!("{}:{}", padded(UNCACHED_CHANNEL), padded(UNCACHED_MESSAGE)),
        &json!({"content": "hi", "reactions": [{"emoji": {"id": REACTED_EMOJI, "name": "still_blob"}}]}),
    );
    insert(
        &database,
        "relationships",
        &padded(USER),
        &json!({"type": 1, "nickname": "Pal"}),
    );
    insert(
        &database,
        "relationships",
        &padded("400000000000000001"),
        &json!({"type": 0, "user_ignored": true}),
    );
    insert(
        &database,
        "relationships",
        &padded("400000000000000002"),
        &json!({"type": 2, "user_ignored": true}),
    );
    insert(
        &database,
        "channel_overwrites",
        &format!("{}:{}", padded(GUILD), padded(CHANNEL)),
        &json!([{"id": GUILD, "allow": "0", "deny": "1024"}, {"id": USER, "allow": "2048", "deny": "0"}]),
    );
    insert(
        &database,
        "messages",
        &format!("{}:{}", padded(CHANNEL), padded(MESSAGE)),
        &json!({"content": format!("hi <a:party_blob:{EMOJI}> <a:far_blob:{FAR_EMOJI}>"), "author": {"id": USER, "email": "x", "username": "tester"}, "edit_history": []}),
    );

    for (channel, message) in [
        (CHANNEL, "500000000000000002"),
        (CHANNEL, "500000000000000003"),
        (CHANNEL, "500000000000000004"),
        (DM_CHANNEL, "500000000000000005"),
    ] {
        insert(
            &database,
            "messages",
            &format!("{}:{}", padded(channel), padded(message)),
            &json!({"id": message, "channel_id": channel, "content": format!("message {message}"), "embeds": [{"url": "https://example.com"}], "author": {"id": USER}}),
        );
    }

    drop(database);

    let other_account = directory.join("store").join(OTHER_ACCOUNT);
    std::fs::create_dir_all(&other_account).unwrap();
    let other_cache = other_account.join("cache.sqlite");
    let database = Database::open(
        &other_cache.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .unwrap();
    assert!(database.execute("CREATE TABLE users (k TEXT PRIMARY KEY, v BLOB)"));
    insert(
        &database,
        "users",
        &padded(USER),
        &json!({"username": "tester", "primary_guild": {"tag": "APPL"}}),
    );
    drop(database);
    std::fs::File::open(&other_cache)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)),
        )
        .unwrap();

    discord::set_data_directory(&directory.to_string_lossy());
}

#[test]
fn reads_records_and_resolves_permissions() {
    build_store();
    assert_eq!(discord::current_user().as_deref(), Some(OTHER_ACCOUNT));
    discord::set_current_user(OWNER);
    assert_eq!(discord::current_user().as_deref(), Some(OWNER));
    let guild = discord::guild(GUILD).unwrap();
    assert_eq!(guild["name"], "Botcave");
    assert_eq!(guild["roles"][ROLE]["colors"]["primary_color"], 255);
    discord::prefetch_authors(
        Some(GUILD),
        &[
            USER.to_owned(),
            "400000000000000009".to_owned(),
            "bad".to_owned(),
        ],
    );
    assert_eq!(discord::member(GUILD, USER).unwrap()["nick"], "Tester");
    assert_eq!(
        discord::stored("members", &format!("{GUILD}:{USER}")).unwrap()["nick"],
        "Tester"
    );
    assert_eq!(discord::stored("prefs", "anything"), None);
    let channels = discord::stored_scan("channels", GUILD, 10, "");
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].0, format!("{GUILD}:{CHANNEL}"));
    assert_eq!(discord::stored_scan("channels", "", 1, "").len(), 1);
    assert!(discord::stored_scan("channels", GUILD, 10, &channels[0].0).is_empty());
    assert_eq!(discord::stored_scan("channels", GUILD, 10, GUILD).len(), 1);
    assert!(discord::stored_scan("meta", "", 10, "").is_empty());
    assert_eq!(
        discord::member_named(GUILD, "Tester").as_deref(),
        Some(USER)
    );
    assert_eq!(discord::member_named(GUILD, "Test").as_deref(), Some(USER));
    assert_eq!(
        discord::dm_recipient_named(DM_CHANNEL, "Test").as_deref(),
        Some(USER)
    );
    assert_eq!(discord::dm_recipient_named(DM_CHANNEL, "Nobody"), None);
    assert_eq!(discord::channel_guild(CHANNEL).as_deref(), Some(GUILD));
    assert_eq!(discord::message_channel(MESSAGE).as_deref(), Some(CHANNEL));
    assert_eq!(
        discord::channel_guild(UNLISTED_CHANNEL).as_deref(),
        Some(UNLISTED_GUILD)
    );
    assert_eq!(
        discord::message_channel(UNLISTED_MESSAGE).as_deref(),
        Some(UNLISTED_CHANNEL)
    );
    assert_eq!(
        discord::message_channel(UNCACHED_MESSAGE).as_deref(),
        Some(UNCACHED_CHANNEL)
    );
    assert_eq!(
        *discord::user(USER).unwrap(),
        json!({
            "id": USER,
            "username": "tester",
            "global_name": "Test",
            "avatar_decoration_data": {"asset": "decoration"},
            "primary_guild": {"identity_enabled": true, "tag": "ADA", "badge": "badge", "identity_guild_id": GUILD}
        })
    );
    assert_eq!(discord::friend_nickname(USER).as_deref(), Some("Pal"));
    assert_eq!(discord::relationship_type(USER), Some(1));
    assert!(discord::user_ignored("400000000000000001"));
    assert!(!discord::user_ignored("400000000000000002"));
    assert!(!discord::user_ignored(USER));
    assert_eq!(discord::current_user().as_deref(), Some(OWNER));
    assert_eq!(
        discord::guilds(),
        json!([{"id": GUILD, "name": "Botcave"}, {"id": SPLIT_GUILD, "name": "Split"}])
    );
    assert_eq!(
        discord::sticker("700000000000000001").unwrap(),
        json!({"id": "700000000000000001", "name": "wave", "available": false, "guild_id": GUILD})
    );
    assert!(discord::sticker("700000000000000002").is_none());
    assert_eq!(
        discord::guild(GUILD).unwrap()["stickers"],
        json!([{"id": "700000000000000001", "name": "wave", "available": false}])
    );

    let raw = discord::raw_message(CHANNEL, MESSAGE).unwrap();
    assert!(raw.get("edit_history").is_none() && raw["author"].get("email").is_none());
    assert_eq!(
        discord::message(CHANNEL, MESSAGE).unwrap()["author"]["bot"],
        false
    );
    assert_eq!(
        *found_in_messages(FAR_EMOJI),
        json!({"id": FAR_EMOJI, "name": "far_blob", "animated": true})
    );
    assert_eq!(
        *found_in_messages(REACTED_EMOJI),
        json!({"id": REACTED_EMOJI, "name": "still_blob", "animated": false})
    );
    assert_eq!(
        *discord::emoji(EMOJI).unwrap(),
        json!({"id": EMOJI, "name": "party_blob", "animated": true, "available": true, "guild_id": GUILD})
    );
    assert_eq!(
        *discord::emoji_named("party_blob", Some(GUILD)).unwrap(),
        json!({"id": EMOJI, "name": "party_blob", "animated": true, "available": true, "guild_id": GUILD})
    );
    assert_eq!(
        *discord::emoji_named("party_blob", None).unwrap(),
        json!({"id": EMOJI, "name": "party_blob", "animated": true, "available": true, "guild_id": GUILD})
    );
    assert_eq!(discord::emoji_named("invalid-name", None), None);
    let split = json!({"id": SPLIT_EMOJI, "name": "blob_wave", "animated": false, "available": true, "guild_id": SPLIT_GUILD});
    assert_eq!(
        *discord::emoji_named("blob_wave", Some(SPLIT_GUILD)).unwrap(),
        split
    );
    assert_eq!(*discord::emoji_named("blob_wave", None).unwrap(), split);
    assert_eq!(*discord::emoji(SPLIT_EMOJI).unwrap(), split);

    assert_eq!(
        discord::permissions(GUILD, OWNER, None),
        Some(u64::MAX >> 11)
    );
    assert_eq!(discord::permissions(GUILD, USER, None), Some(1024 | 8192));
    assert_eq!(
        discord::permissions(GUILD, USER, Some(CHANNEL)),
        Some(8192 | 2048)
    );
    assert_eq!(discord::guild("123"), None);
    assert_entity_search();
    assert_messages_beside();
}

fn assert_messages_beside() {
    let ids = |older: bool, anchor: &str, limit: usize| -> Vec<String> {
        discord::messages_beside(CHANNEL, anchor, older, limit)
            .iter()
            .filter_map(|message| message["id"].as_str().map(str::to_owned))
            .collect()
    };

    assert_eq!(
        ids(true, "500000000000000004", 10),
        ["500000000000000003", "500000000000000002"]
    );
    assert_eq!(ids(false, "500000000000000002", 1), ["500000000000000003"]);
    assert_eq!(ids(false, "500000000000000004", 10), Vec::<String>::new());
    let first = &discord::messages_beside(CHANNEL, "500000000000000003", true, 1)[0];
    assert_eq!(first["embeds"][0]["url"], "https://example.com");
    assert!(first.get("author").is_none());

    assert_eq!(
        discord::authors_beside(CHANNEL, "500000000000000004", true, 10),
        [
            ("500000000000000003".to_owned(), USER.to_owned()),
            ("500000000000000002".to_owned(), USER.to_owned()),
        ]
    );
}

fn assert_entity_search() {
    let names = |kind: &str, query: &str| -> Vec<String> {
        entities::search(kind, query, 10)
            .iter()
            .map(|entity| {
                format!(
                    "{} {}",
                    entity["name"].as_str().unwrap(),
                    entity["detail"].as_str().unwrap()
                )
            })
            .collect()
    };

    assert_eq!(names("users", "tes"), ["Test @tester"]);
    assert_eq!(names("users", USER), ["Test @tester"]);
    assert_eq!(names("guilds", "BOT"), ["Botcave "]);
    assert_eq!(names("channels", "#gen"), ["#general Botcave"]);
    assert_eq!(names("roles", "mod"), ["Mods Botcave"]);
    assert!(names("roles", "everyone").is_empty());
    assert!(names("users", "").is_empty());
    assert!(names("pets", "tes").is_empty());
    assert_eq!(
        entities::resolve("users", USER).unwrap()["image"],
        "https://cdn.discordapp.com/embed/avatars/0.png"
    );
    let ids = entities::ids(&format!(" {USER}\nnot-an-id\n{USER}\n{ROLE}"));
    assert_eq!(ids, [USER, ROLE]);
    assert_eq!(entities::joined(&ids), format!("{USER}\n{ROLE}"));
}

#[test]
fn reads_the_account_language_from_the_stored_settings() {
    let directory =
        std::env::temp_dir().join(format!("discord-locale-store-{}", std::process::id()));
    let account = directory.join("store").join(OWNER);
    std::fs::create_dir_all(&account).unwrap();
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .unwrap();
    assert!(database.execute("CREATE TABLE user_settings_proto (k TEXT PRIMARY KEY, v BLOB)"));
    let proto: &[u8] = &[0x62, 7, 0x0A, 5, 0x0A, 3, b'j', b'a', b'!'];
    let mut statement = database.prepare(
        "INSERT INTO user_settings_proto (k, v) VALUES (?1, ?2)",
        &[b"settings.preloaded", proto],
    );
    assert_eq!(statement.step(), sqlite::DONE);
    drop(statement);
    drop(database);

    discord::set_data_directory(&directory.to_string_lossy());
    let settings = discord::account_settings().expect("saved settings");
    assert_eq!(discord::locale_of(&settings).as_deref(), Some("ja!"));
    std::fs::remove_dir_all(&directory).unwrap();
}
