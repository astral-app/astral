use std::collections::BTreeMap;

use astral_core::app::fonts::{FACES, Face, Family, Loaded, faces_of, pick, requested_font};
use serde_json::json;

fn face(name: &str) -> Face {
    Face {
        name: name.to_owned(),
        file: String::new(),
    }
}

#[test]
fn ios_names_and_android_asset_paths_resolve_to_the_same_style() {
    assert_eq!(
        requested_font("ggsans-SemiboldItalic"),
        Some((Family::Text, "SemiboldItalic"))
    );
    assert_eq!(
        requested_font("fonts/ggsans-SemiboldItalic.ttf"),
        Some((Family::Text, "SemiboldItalic"))
    );
    assert_eq!(requested_font("Helvetica-Bold"), None);
}

#[test]
fn a_missing_weight_falls_back_to_the_normal_face() {
    let faces = BTreeMap::from([
        ("normal".to_owned(), face("Pack-Regular")),
        ("bold".to_owned(), face("Pack-Bold")),
    ]);
    let bold = pick(&faces, "ggsans-BoldItalic").unwrap();
    assert_eq!(
        (bold.face.name.as_str(), bold.weight, bold.italic),
        ("Pack-Bold", 700, true)
    );
    let semibold = pick(&faces, "fonts/ggsans-Semibold.ttf").unwrap();
    assert_eq!(
        (
            semibold.face.name.as_str(),
            semibold.weight,
            semibold.italic
        ),
        ("Pack-Regular", 600, false)
    );
    assert!(pick(&BTreeMap::new(), "ggsans-Medium").is_none());
}

#[test]
fn faces_without_a_file_keep_their_system_font_name() {
    let faces = faces_of(
        &json!({ "id": "pack", "faces": { "normal": { "name": "Avenir-Book" }, "bold": { "file": "/missing.ttf" } } }),
    );
    assert_eq!(faces["normal"], face("Avenir-Book"));
    assert_eq!(faces["bold"].file, "/missing.ttf");
}

#[test]
fn an_updated_pack_is_read_again_under_the_same_id() {
    let mut loaded = Loaded::nothing();
    let pack = |installed: u64, name: &str| json!({ "id": "pack", "installed": installed, "faces": { "normal": { "name": name } } });
    assert_eq!(loaded.read(pack(1, "Old"))["normal"], face("Old"));
    assert_eq!(loaded.read(pack(2, "New"))["normal"], face("New"));
    assert!(loaded.read(json!({ "ready": true })).is_empty());
}

#[test]
fn code_and_heading_fonts_are_told_apart_from_text() {
    assert_eq!(
        requested_font("ggmono-Normal"),
        Some((Family::Code, "Normal"))
    );
    assert_eq!(
        requested_font("fonts/SourceCodePro-Bold.ttf"),
        Some((Family::Code, "Bold"))
    );
    assert_eq!(
        requested_font("ABCGintoNord-ExtraBold"),
        Some((Family::Heading, "ExtraBold"))
    );
    assert_eq!(
        requested_font("ABCGintoDiscordNord-BlackItalic"),
        Some((Family::Heading, "BlackItalic"))
    );
    assert_eq!(requested_font("\u{e9}"), None);
}

fn picked(faces: &[&str], requested: &str) -> Option<String> {
    let faces = faces
        .iter()
        .map(|name| ((*name).to_owned(), face(name)))
        .collect();

    pick(&faces, requested).map(|found| found.face.name)
}

#[test]
fn a_pack_without_a_code_or_heading_face_leaves_discords() {
    let text = ["normal", "bold"];

    assert_eq!(picked(&text, "ggmono-Bold"), None);
    assert_eq!(picked(&text, "ABCGintoNord-ExtraBold"), None);
    assert_eq!(picked(&["code"], "ggsans-Normal"), None);
}

#[test]
fn code_headings_and_italics_use_their_own_faces() {
    let faces = [
        "normal",
        "bold",
        "normal_italic",
        "code",
        "code_bold",
        "heading",
    ];

    assert_eq!(picked(&faces, "ggmono-Normal").as_deref(), Some("code"));
    assert_eq!(picked(&faces, "ggmono-Semibold").as_deref(), Some("code"));
    assert_eq!(picked(&faces, "ggmono-Bold").as_deref(), Some("code_bold"));
    assert_eq!(
        picked(&faces, "ABCGintoDiscordNord-BlackItalic").as_deref(),
        Some("heading")
    );
    assert_eq!(
        picked(&faces, "ggsans-NormalItalic").as_deref(),
        Some("normal_italic")
    );
    assert_eq!(picked(&faces, "ggsans-BoldItalic").as_deref(), Some("bold"));
    assert_eq!(
        picked(&faces, "ggsans-MediumItalic").as_deref(),
        Some("normal_italic")
    );
    assert!(faces.iter().all(|name| FACES.contains(name)));
}
