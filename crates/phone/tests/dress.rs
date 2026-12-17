use serde_json::{Value, json};

use astral_core::wire::capture::{CapturedScreen, decode};
use astral_guest::Tree;
use astral_phone::{ANDROID, Captured, IPHONE, Phone, Start, property_names};

const HOME: usize = 14;
const ANDROID_SETTINGS: usize = 13;
const ANDROID_PRIVACY: usize = 19;

fn captured(name: &str) -> CapturedScreen {
    let path = format!(
        "{}/../../apps/web/public/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    decode(&std::fs::read(path).expect("a capture")).expect("a capture astral can read")
}

fn shown(name: &str, cut: usize, from: Captured, device: &Value) -> String {
    let session = captured(name);
    let mut tree = Tree::default();

    for batch in &session.batches[..cut] {
        tree.apply(batch);
    }

    let root = std::env::temp_dir().join(format!("astral-dress-{}", std::process::id()));
    let start: Start = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "device": device,
    }))
    .expect("a start");
    let mut phone = Phone::start(start, &property_names(), |_| Value::Null);
    phone.show(&tree, &session.properties, from);
    let drawn = phone.tree().expect("a tree").to_string();
    let _ = std::fs::remove_dir_all(root);

    drawn
}

#[test]
fn a_recorded_page_wears_the_chosen_theme() {
    let recorded = shown("flow", HOME, IPHONE, &json!({}));
    let dark = shown("flow", HOME, IPHONE, &json!({ "theme": "dark" }));
    let light = shown("flow", HOME, IPHONE, &json!({ "theme": "light" }));

    assert!(recorded.contains("#0d2b53ff"));
    assert!(!dark.contains("#0d2b53ff"));
    assert!(dark.contains("#121214ff"));
    assert!(light.contains("#f3f3f4ff"));
    assert!(!light.contains("#121214ff"));
}

#[test]
fn an_iphone_page_becomes_an_android_one() {
    let iphone = shown("flow", HOME, IPHONE, &json!({ "theme": "dark" }));
    let android = shown(
        "flow",
        HOME,
        IPHONE,
        &json!({ "theme": "dark", "android": true }),
    );

    assert!(iphone.contains("pressDelay"));
    assert!(!android.contains("pressDelay"));
    assert!(android.contains("includeFontPadding"));
}

#[test]
fn a_page_recorded_on_android_turns_dark() {
    let device = |theme: &str| json!({ "theme": theme, "android": true });
    let light = shown("android", ANDROID_PRIVACY, ANDROID, &device("light"));
    let onyx = shown("android", ANDROID_PRIVACY, ANDROID, &device("onyx"));

    assert!(light.contains("#f3f3f4ff") || light.contains("#fbfbfbff"));
    assert!(!onyx.contains("#f3f3f4ff") && !onyx.contains("#fbfbfbff"));
}

#[test]
fn astral_rows_show_once() {
    let settings = shown(
        "android",
        ANDROID_SETTINGS,
        ANDROID,
        &json!({ "android": true, "theme": "light" }),
    );

    assert_eq!(settings.matches("settings.row.astral.plugins").count(), 1);
}
