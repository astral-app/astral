use astral_core::app::theme_editor::{CUSTOM_THEME, field, to_toml, value, with_value};
use astral_core::support::toml_json;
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

#[test]
fn an_edit_keeps_the_starting_theme_and_becomes_the_custom_theme() {
    let tint = field("tint-color").expect("tint field");
    let edited = with_value(imported(), tint, Some(json!("#FF8800")), "My theme");
    assert_eq!(edited["id"], CUSTOM_THEME);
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
fn clearing_the_last_value_of_a_section_drops_the_section() {
    let radius = field("radius-scale").expect("radius field");
    let edited = with_value(imported(), radius, None, "My theme");
    assert!(edited.get("radius").is_none());
}

#[test]
fn the_written_toml_reads_back_as_the_same_theme() {
    let opacity = field("background-opacity").expect("opacity field");
    let edited = with_value(imported(), opacity, Some(json!(0.45)), "My theme");
    let text = to_toml(&edited).expect("toml");
    let parsed = toml_json::parse(&text).expect("parses");
    assert_eq!(parsed["id"], CUSTOM_THEME);
    assert_eq!(parsed["background"]["opacity"], 0.45);
    assert_eq!(parsed["tint"]["saturation"], 0.2);
}
