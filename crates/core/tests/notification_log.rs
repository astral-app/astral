use std::collections::VecDeque;

use astral_core::app::notification_log::{Entry, Kind, clear, newest_first, read, record, write};

fn texts(value: &serde_json::Value, found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => found.push(text.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        serde_json::Value::Object(map) => map.values().for_each(|item| texts(item, found)),
        _ => {}
    }
}

#[test]
fn the_log_keeps_toasts_and_notifications_newest_first() {
    clear();
    record(Kind::Toast, "Saved", "Your settings were saved");
    record(Kind::Notification, "Mention", "adrian mentioned you");
    record(Kind::Toast, "", "");

    let entries = newest_first();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].kind, Kind::Notification);
    assert_eq!(entries[1].title, "Saved");

    let mut shown = Vec::new();
    texts(
        &serde_json::to_value(astral_core::settings::pages::model("notification-log")).unwrap(),
        &mut shown,
    );
    assert!(shown.iter().any(|text| text == "Mention"), "{shown:?}");
    assert!(
        shown
            .iter()
            .any(|text| text.starts_with("Your settings were saved")),
        "{shown:?}"
    );

    for _ in 0..150 {
        record(Kind::Toast, "Again", "");
    }

    assert_eq!(newest_first().len(), 100);
    clear();
    assert!(newest_first().is_empty());
}

#[test]
fn the_general_row_opens_the_log() {
    let destination = astral_core::settings::pages::action(
        "general",
        "notification-log",
        std::sync::Arc::new(|| {}),
    );

    assert_eq!(destination.as_deref(), Some("notification-log"));
}

#[test]
fn the_log_survives_a_restart() {
    let file = std::env::temp_dir().join(format!("astral-log-{}.toml", std::process::id()));
    let entries = VecDeque::from([Entry {
        seconds: 1_800_000_000,
        kind: Kind::Notification,
        title: "Mention".to_owned(),
        body: "adrian said \"hi\"".to_owned(),
    }]);
    assert!(read(&file).is_empty());
    assert!(write(&file, &entries));
    assert_eq!(read(&file), entries);
    let _ = std::fs::remove_file(&file);
}
