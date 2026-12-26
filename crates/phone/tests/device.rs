use astral_phone::Device;
use serde_json::{Value, json};

fn device(shape: Value) -> Device {
    serde_json::from_value(shape).expect("a device")
}

#[test]
fn a_turned_phone_says_so_and_keeps_its_side_insets() {
    let turned = device(json!({
        "width": 852, "height": 393, "top": 0, "bottom": 21, "left": 59, "right": 59,
    }));
    let screen = turned.screen();

    assert_eq!(screen["orientation"], "landscape");
    assert_eq!(screen["orientation_locked"], false);
    assert_eq!(
        screen["insets"],
        json!({ "top": 0.0, "left": 59.0, "bottom": 21.0, "right": 59.0 })
    );
    assert_eq!(device(json!({})).screen()["orientation"], "portrait");
}

#[test]
fn a_foldable_reports_its_hinge_and_model() {
    let duo = device(json!({
        "width": 669, "height": 951, "model": "iPhone19,4", "system": "iOS 27.1",
        "fold": { "state": "half_opened", "angle": 90 },
    }));

    assert_eq!(
        duo.screen()["fold"],
        json!({ "state": "half_opened", "angle": 90.0 })
    );
    assert_eq!(duo.environment()["device"], "iPhone19,4");
    assert_eq!(duo.environment()["system"], "iOS 27.1");
    assert!(device(json!({})).screen()["fold"].is_null());
}

#[test]
fn links_open_in_the_apps_the_phone_has() {
    let phone = device(json!({
        "apps": [{ "name": "Spotify", "opens": ["spotify:", "https://open.spotify.com/"] }],
    }));

    assert!(phone.can_open("spotify://track/1"));
    assert!(phone.can_open("https://astral.llc"));
    assert!(!phone.can_open("tidal://track/1"));
    assert_eq!(
        phone
            .app_for("https://open.spotify.com/track/1")
            .map(|app| app.name.as_str()),
        Some("Spotify")
    );
    assert!(phone.app_for("https://astral.llc").is_none());
}
