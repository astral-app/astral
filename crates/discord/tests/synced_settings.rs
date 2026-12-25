use astral_discord::synced_settings::{Group, changes, data_version, read};
use serde_json::{Map, Value, json};

const UNKNOWN: &[u8] = &[0xf8, 0x06, 0x07];

fn varint(mut value: usize) -> Vec<u8> {
    let mut output = Vec::new();

    while value >= 0x80 {
        output.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }

    output.push(value as u8);
    output
}

fn message(number: usize, payload: &[u8]) -> Vec<u8> {
    let mut output = varint((number << 3) | 2);
    output.extend(varint(payload.len()));
    output.extend_from_slice(payload);
    output
}

fn frecency() -> Vec<u8> {
    let favorite = [&[8, 1][..], &message(2, b"src"), &[24, 2], UNKNOWN].concat();
    let pair = [message(1, b"https://a"), message(2, &favorite)].concat();
    let gifs = [message(1, &pair), UNKNOWN.to_vec()].concat();
    let ids = [111_u64.to_le_bytes(), 222_u64.to_le_bytes()].concat();

    [
        message(1, &[24, 9]),
        message(2, &gifs),
        message(3, &message(1, &ids)),
        UNKNOWN.to_vec(),
    ]
    .concat()
}

fn read_object(group: Group, bytes: &[u8]) -> Map<String, Value> {
    read(group, bytes).expect("settings")
}

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[test]
fn reads_settings_by_name() {
    let settings = read_object(Group::Frecency, &frecency());
    assert_eq!(
        Value::Object(settings),
        json!({
            "versions": { "data_version": 9 },
            "favorite_gifs": {
                "gifs": { "https://a": { "format": 1, "src": "src", "width": 2 } },
            },
            "favorite_stickers": { "sticker_ids": ["111", "222"] },
        })
    );
    assert_eq!(data_version(&frecency()), Some(9));
}

#[test]
fn writes_only_what_changed_and_keeps_fields_it_does_not_know() {
    let bytes = frecency();
    let mut after = Value::Object(read_object(Group::Frecency, &bytes));
    assert!(changes(Group::Frecency, &bytes, &after).unwrap().is_empty());

    after["favorite_gifs"]["gifs"]["https://b"] =
        json!({ "format": 2, "src": "other", "order": 5 });
    after["favorite_gifs"]["gifs"]["https://a"]["width"] = json!(300.0);
    let written = changes(Group::Frecency, &bytes, &after).unwrap();
    let reread = read_object(Group::Frecency, &written);
    assert_eq!(reread.keys().collect::<Vec<_>>(), ["favorite_gifs"]);
    let gifs = &reread["favorite_gifs"]["gifs"];
    assert_eq!(gifs["https://a"]["width"], 300);
    assert_eq!(gifs["https://a"]["src"], "src");
    assert_eq!(gifs["https://b"]["order"], 5);
    let unknown = written
        .windows(UNKNOWN.len())
        .filter(|window| *window == UNKNOWN)
        .count();
    assert_eq!(unknown, 2);
}

#[test]
fn an_emptied_list_and_a_removed_group_are_sent_as_empty() {
    let bytes = frecency();
    let mut after = Value::Object(read_object(Group::Frecency, &bytes));
    after["favorite_stickers"]["sticker_ids"] = json!([]);
    after.as_object_mut().unwrap().remove("favorite_gifs");
    let written = changes(Group::Frecency, &bytes, &after).unwrap();
    assert!(written.starts_with(&message(2, &[])));
    let stickers = &read_object(Group::Frecency, &written)["favorite_stickers"];
    assert_eq!(stickers["sticker_ids"], json!([]));
}

#[test]
fn moved_folders_keep_what_only_discord_knows_about_them() {
    let folder = |id: u8, name: &[u8]| {
        let wrapped = message(3, &message(1, name));
        message(1, &[&message(2, &[8, id])[..], &wrapped, UNKNOWN].concat())
    };

    let bytes = message(14, &[folder(1, b"one"), folder(2, b"two")].concat());
    let mut after = Value::Object(read_object(Group::Preferences, &bytes));
    let folders = after["guild_folders"]["folders"].as_array_mut().unwrap();
    folders.swap(0, 1);
    folders[0]["name"] = json!("renamed");
    let written = changes(Group::Preferences, &bytes, &after).unwrap();
    let expected = message(14, &[folder(2, b"renamed"), folder(1, b"one")].concat());
    assert_eq!(
        read_object(Group::Preferences, &written),
        read_object(Group::Preferences, &expected)
    );
    assert!(holds(&written, &folder(1, b"one")));
}

#[test]
fn numbers_ids_and_signs_survive() {
    let after = json!({
        "status": { "status": "idle", "custom_status": { "emoji_id": "42", "expires_at_ms": 5 } },
        "localization": { "timezone_offset": -60 },
        "audio_context_settings": { "user": { "7": { "volume": 0.5, "muted": true } } },
        "text_and_images": { "gif_auto_play": false },
    });
    let written = changes(Group::Preferences, &[], &after).unwrap();
    assert_eq!(
        Value::Object(read_object(Group::Preferences, &written)),
        after
    );
}

#[test]
fn refuses_wrong_names_and_values() {
    for (settings, problem) in [
        (json!({ "colour": {} }), "Discord has no setting colour"),
        (
            json!({ "status": { "mood": 1 } }),
            "Discord has no setting status.mood",
        ),
        (
            json!({ "status": { "status": 1 } }),
            "status.status must be text",
        ),
        (
            json!({ "guild_folders": { "guild_positions": [7] } }),
            "guild_folders.guild_positions must be an ID as text",
        ),
        (
            json!({ "appearance": { "developer_mode": "yes" } }),
            "appearance.developer_mode must be true or false",
        ),
    ] {
        assert_eq!(
            changes(Group::Preferences, &[], &settings),
            Err(problem.to_owned())
        );
    }

    assert!(read(Group::Preferences, &[0x80]).is_none());
}
