use astral_core::app::own_themes::{addresses, link, parse_link};
use astral_core::app::theme_editor::{draft, field, value, with_value};
use serde_json::json;

fn imported() -> serde_json::Value {
    json!({
        "id": "soft",
        "name": "Soft",
        "version": "0.0.2",
        "description": "Rounder corners",
        "path": "/themes/soft.toml",
        "bundled": true,
        "colors": { "FF5865F2": "FF7C83F7" },
        "radius": { "scale": 1.6 },
        "tint": { "color": "#7C83F7", "saturation": 0.2 }
    })
}

fn ember() -> serde_json::Value {
    json!({ "id": "ember", "name": "Ember", "version": "0.0.2", "bundled": false, "colors": {} })
}

fn saved() -> serde_json::Value {
    json!({
        "id": "custom",
        "name": "My theme",
        "version": "0.0.1",
        "path": "/themes/custom.toml",
        "bundled": false,
        "colors": { "FF5865F2": "FF112233" }
    })
}

#[test]
fn an_edit_of_a_catalog_theme_becomes_a_new_theme() {
    let tint = field("tint-color").expect("tint field");
    let edited = with_value(
        draft(imported(), &[imported()], "My theme"),
        tint,
        Some(json!("#FF8800")),
    );
    assert_eq!(edited["id"], "custom");
    assert_eq!(edited["name"], "My theme");
    assert_eq!(edited["colors"]["FF5865F2"], "FF7C83F7");
    assert_eq!(edited["radius"]["scale"], 1.6);
    assert_eq!(value(&edited, tint), Some(&json!("#FF8800")));
    assert!(
        edited.get("path").is_none()
            && edited.get("bundled").is_none()
            && edited.get("description").is_none()
    );
}

#[test]
fn editing_another_theme_never_goes_back_to_an_older_own_theme() {
    let started = draft(ember(), &[ember(), saved()], "My theme");
    assert_eq!(started["id"], "custom-2");
    assert_eq!(started["name"], "My theme 2");
    assert_eq!(started["colors"], json!({}));

    let again = draft(saved(), &[ember(), saved()], "My theme");
    assert_eq!(again["id"], "custom");
    assert_eq!(again["colors"]["FF5865F2"], "FF112233");
    assert!(again.get("path").is_none());
}

#[test]
fn clearing_the_last_value_of_a_section_drops_the_section() {
    let radius = field("radius-scale").expect("radius field");
    let edited = with_value(imported(), radius, None);
    assert!(edited.get("radius").is_none());
}

#[test]
fn a_shared_theme_reads_back_without_the_senders_id() {
    let mut theme = imported();
    theme["background"] = json!({ "image": "https://example.com/a.png", "opacity": 0.45 });
    let shared = parse_link(&link(&theme).expect("link")).expect("theme");

    assert_eq!(shared["name"], "Soft");
    assert_eq!(shared["colors"], theme["colors"]);
    assert_eq!(shared["background"], theme["background"]);
    assert!(shared.get("id").is_none() && shared.get("path").is_none());
    assert_eq!(addresses(&shared), ["https://example.com/a.png"]);
}

#[test]
fn a_broken_or_oversized_theme_link_is_refused() {
    assert_eq!(parse_link("astral://theme?data=AAAA"), None);
    assert_eq!(parse_link("astral://theme?data=!"), None);
    assert_eq!(parse_link("astral://setup?addons=theme:ember"), None);

    let mut bomb = imported();
    bomb["colors"]["FF5865F2"] = json!("0".repeat(1 << 20));
    let shared = link(&bomb).expect("a repetitive theme packs small");
    assert_eq!(parse_link(&shared), None);
}
