use astral_core::plugins::lookalikes::{Imitated, copies, imitated, plain};
use astral_core::plugins::marketplace::ENTRY_LISTS;
use serde_json::{Value, json};

const OURS: &str = "https://example.com/ours/index.toml";
const THEIRS: &str = "https://example.com/theirs/index.toml";
const CATALOG: &str = include_str!("../../../packages/catalog/index.toml");

#[test]
fn names_that_look_the_same_are_copies() {
    for name in [
        "Message Logger",
        "message logger",
        "MessageLogger",
        "Message  Logger",
        "Message-Logger",
        "Message L0gger",
        "Message Iogger",
        "Message 1ogger",
        "Меssаgе Lоggеr",
        "Méssage Lögger",
        "Μessage Logger",
        "ΜΕSSΑGΕ LΟGGΕR",
        "Mεssage Loggεr",
        "Rnessage Logger",
        "Ｍｅｓｓａｇｅ Ｌｏｇｇｅｒ",
        "𝐌𝐞𝐬𝐬𝐚𝐠𝐞 𝐋𝐨𝐠𝐠𝐞𝐫",
        "Message\u{200b} Logger",
        "Message Logger Pro",
        "Message Logger 2",
        "Message Logger v2 Beta",
        "Official Message Logger",
        "MessageLoggerPlus",
    ] {
        assert!(copies(name, "Message Logger"), "{name}: {}", plain(name));
    }
}

#[test]
fn greek_capitals_look_like_latin_ones() {
    assert_eq!(plain("ΑΒΕΖΗΙΚΜΝΟΡΤΥΧ"), plain("ABEZHIKMNOPTYX"));
}

#[test]
fn other_names_are_not_copies() {
    for name in ["Message Log", "Logger", "Voice Message Logger", "", "Pro"] {
        assert!(!copies(name, "Message Logger"), "{name}");
    }

    assert!(!copies("🎉", "✨"));
    assert!(!copies("メッセージ", "Message Logger"));
}

fn catalog() -> Value {
    json!({"plugins": [
        {"id": "astral.logger", "name": "Message Logger"},
        {"id": "ours.clock", "name": "Clock", "repository": OURS},
        {"id": "theirs.clock", "name": "Cl0ck", "repository": THEIRS},
    ]})
}

fn warned(name: &str, repository: Option<&str>, installed: &str) -> Option<Imitated> {
    imitated(&catalog(), "plugins", name, repository, |entry| {
        entry["id"].as_str() == Some(installed)
    })
}

#[test]
fn only_trusted_names_from_another_maker_are_protected() {
    assert_eq!(
        warned("Message L0gger", Some(THEIRS), ""),
        Some(Imitated {
            name: "Message Logger".to_owned(),
            official: true,
        })
    );
    assert_eq!(
        warned("Cl0ck", Some(THEIRS), "ours.clock"),
        Some(Imitated {
            name: "Clock".to_owned(),
            official: false,
        })
    );
    assert_eq!(warned("Cl0ck", Some(THEIRS), ""), None);
    assert_eq!(warned("Clock", Some(OURS), "ours.clock"), None);
    assert!(warned("Clock", None, "ours.clock").is_some());
}

#[test]
fn official_addons_do_not_copy_each_other() {
    let catalog: Value = toml::from_str(CATALOG).expect("the catalog");

    for list in ENTRY_LISTS {
        let names: Vec<&str> = catalog[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry["name"].as_str())
            .collect();

        for (index, name) in names.iter().enumerate() {
            for (other, original) in names.iter().enumerate() {
                assert!(
                    index == other || !copies(name, original),
                    "{list}: {name} and {original}"
                );
            }
        }
    }
}
