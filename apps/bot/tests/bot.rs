use astral_bot::catalog::{is_signed, parse, search};
use astral_bot::commands;
use astral_bot::eta::{SERVER, asks, deserves_answer};
use serde_json::json;
use serenity::all::Message;

fn message(content: &str, guild: u64, bot: bool, kind: u8) -> Message {
    serde_json::from_value(json!({
        "id": "3", "channel_id": "4", "guild_id": guild.to_string(), "content": content,
        "author": { "id": "5", "username": "someone", "discriminator": "0", "bot": bot, "avatar": null },
        "timestamp": "2026-12-25T00:00:00Z", "edited_timestamp": null, "tts": false,
        "mention_everyone": false, "mentions": [], "mention_roles": [], "attachments": [],
        "embeds": [], "pinned": false, "type": kind,
    }))
    .unwrap()
}

#[test]
fn eta_questions_are_found_in_any_spelling_but_not_in_links() {
    assert!(asks("ETA?"));
    assert!(asks("any etas, please"));
    assert!(!asks("a beta is out"));
    assert!(!asks("https://example.com/eta"));
}

#[test]
fn only_people_in_the_astral_server_get_an_answer() {
    assert!(deserves_answer(&message("eta?", SERVER.get(), false, 0)));
    assert!(deserves_answer(&message("eta?", SERVER.get(), false, 19)));
    assert!(!deserves_answer(&message("eta?", SERVER.get(), true, 0)));
    assert!(!deserves_answer(&message("eta?", SERVER.get(), false, 7)));
    assert!(!deserves_answer(&message("eta?", 1, false, 0)));
}

#[test]
fn the_published_catalog_can_be_searched_by_name() {
    let addons = parse(include_str!("../../../packages/catalog/index.toml")).unwrap();
    let found = search(&addons, "message log");

    assert_eq!(found[0].id, "astral.message-logger");
    assert_eq!(found[0].kind, "Plugin");
    assert_eq!(
        found[0].page(),
        "https://astral.llc/addons/astral.message-logger"
    );
    assert!(addons.iter().any(|addon| addon.kind == "Bundle"));
    assert!(search(&addons, "qqqq zzzz").is_empty());
}

#[test]
fn only_the_catalog_astral_signed_is_used() {
    let catalog = include_bytes!("../../../packages/catalog/index.toml");
    let signature = include_str!("../../../packages/catalog/index.toml.sig");
    let mut changed = catalog.to_vec();
    changed[0] ^= 1;

    assert!(is_signed(catalog, signature));
    assert!(!is_signed(&changed, signature));
    assert!(!is_signed(catalog, ""));
}

#[test]
fn an_id_picked_from_the_suggestions_finds_exactly_that_addon() {
    let addons = parse(include_str!("../../../packages/catalog/index.toml")).unwrap();

    for addon in &addons {
        assert_eq!(search(&addons, &addon.id)[0].id, addon.id);
    }
}

#[test]
fn every_command_has_a_description() {
    for command in commands::all() {
        assert!(command.description.is_some(), "{}", command.name);
    }
}
