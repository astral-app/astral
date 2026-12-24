use std::collections::BTreeSet;

use astral_core::app::cloud::merge::{Action, Strategy};
use astral_core::app::cloud::theme_merge::{LocalThemes, agreed_themes, plan_themes};
use astral_sync_format::{MAX_THEME_BYTES, Themes};
use serde_json::{Value, json};

fn theme(id: &str, tint: &str) -> Value {
    json!({ "id": id, "name": "My theme", "colors": {}, "tint": { "color": tint } })
}

fn themes(list: &[(&str, &str)]) -> Themes {
    list.iter()
        .map(|(id, tint)| ((*id).to_owned(), theme(id, tint)))
        .collect()
}

fn local(list: &[(&str, &str)]) -> LocalThemes {
    LocalThemes::new(themes(list), BTreeSet::new())
}

fn set(id: &str, theme: Option<Value>) -> Action {
    Action::SetTheme {
        id: id.to_owned(),
        theme,
    }
}

#[test]
fn a_new_phone_gets_the_themes_and_a_changed_one_is_sent() {
    let cloud = themes(&[("custom", "#111111")]);
    let fresh = plan_themes(Strategy::Merge, &Themes::new(), &local(&[]), &cloud);
    assert_eq!(fresh.themes, cloud);
    assert_eq!(
        fresh.actions,
        [set("custom", Some(theme("custom", "#111111")))]
    );

    let edited = plan_themes(
        Strategy::Merge,
        &cloud,
        &local(&[("custom", "#222222")]),
        &cloud,
    );
    assert_eq!(edited.themes, themes(&[("custom", "#222222")]));
    assert!(edited.actions.is_empty());
}

#[test]
fn a_theme_changed_on_two_devices_keeps_both() {
    let merged = plan_themes(
        Strategy::Merge,
        &Themes::new(),
        &local(&[("custom", "#222222")]),
        &themes(&[("custom", "#111111")]),
    );
    assert_eq!(merged.themes["custom"]["tint"]["color"], "#111111");
    assert_eq!(merged.themes["custom-2"]["tint"]["color"], "#222222");
    assert_eq!(merged.themes["custom-2"]["name"], "My theme 2");
    assert_eq!(merged.actions.len(), 2);
}

#[test]
fn only_a_deleted_theme_leaves_the_cloud() {
    let cloud = themes(&[("custom", "#111111")]);
    let vanished = plan_themes(Strategy::Merge, &cloud, &local(&[]), &cloud);
    assert_eq!(vanished.themes, cloud);
    assert_eq!(vanished.actions.len(), 1);

    let deleted = LocalThemes {
        removed: BTreeSet::from(["custom".to_owned()]),
        ..LocalThemes::default()
    };

    let gone = plan_themes(Strategy::Merge, &cloud, &deleted, &cloud);
    assert!(gone.themes.is_empty() && gone.actions.is_empty());

    let elsewhere = plan_themes(
        Strategy::Merge,
        &cloud,
        &local(&[("custom", "#111111")]),
        &Themes::new(),
    );
    assert_eq!(elsewhere.actions, [set("custom", None)]);
}

#[test]
fn a_download_keeps_themes_the_cloud_never_had() {
    let merged = plan_themes(
        Strategy::Pull,
        &Themes::new(),
        &local(&[("custom", "#222222"), ("custom-2", "#333333")]),
        &themes(&[("custom", "#111111")]),
    );
    assert_eq!(
        merged.actions,
        [set("custom", Some(theme("custom", "#111111")))]
    );
}

#[test]
fn a_theme_too_large_to_sync_stays_on_both_sides() {
    let mut large = theme("custom", "#222222");
    large["colors"] = json!({ "FF000000": "x".repeat(MAX_THEME_BYTES) });
    let mine = LocalThemes::new(
        Themes::from([("custom".to_owned(), large)]),
        BTreeSet::new(),
    );
    let cloud = themes(&[("custom", "#111111")]);
    let merged = plan_themes(Strategy::Merge, &cloud, &mine, &cloud);
    assert_eq!(merged.themes, cloud);
    assert!(merged.actions.is_empty());
}

#[test]
fn themes_beyond_the_limit_are_skipped_and_not_read_as_deleted_later() {
    let mine: Themes = (0..8)
        .map(|index| {
            let id = format!("custom-{index}");
            let mut theme = theme(&id, "#111111");
            theme["colors"] = json!({ "FF000000": "x".repeat(MAX_THEME_BYTES - 1000) });
            (id, theme)
        })
        .collect();
    let mine = LocalThemes::new(mine, BTreeSet::new());
    let merged = plan_themes(Strategy::Merge, &Themes::new(), &mine, &Themes::new());
    assert_eq!(merged.skipped.len() + merged.themes.len(), 8);
    assert!(!merged.skipped.is_empty() && !merged.themes.is_empty());

    let agreed = agreed_themes(&merged.themes, &Themes::new(), &merged.skipped, &[]);
    let next = plan_themes(Strategy::Merge, &agreed, &mine, &merged.themes);
    assert!(next.actions.is_empty());
}
