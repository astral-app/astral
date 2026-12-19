use astral_core::plugins::compatible::{
    discord_release, mark_withdrawn, replaces_installed, runs_on, runs_on_discord, version_for,
};
use astral_core::plugins::package::ApiVersion;
use astral_core::settings::pages::version_is_newer as newer;
use serde_json::json;

const RELEASED: ApiVersion = ApiVersion::new(0, 1, 54);

fn listed() -> serde_json::Value {
    json!({
        "id": "astral.example",
        "version": "0.0.13",
        "min_api_version": "0.2.0",
        "base": "plugins/astral.example/",
        "permissions": ["net.discord", "ui.patch"],
        "previous": [
            { "version": "0.0.12", "min_api_version": "0.1.43", "base": "plugins/astral.example@0.0.12/", "permissions": ["net.discord"] },
            { "version": "0.0.9", "min_api_version": "0.1.5", "base": "plugins/astral.example@0.0.9/", "permissions": [] },
        ],
    })
}

#[test]
fn a_current_client_gets_the_newest_version() {
    let chosen = version_for(listed(), ApiVersion::new(0, 2, 0), "ios", "").unwrap();
    assert_eq!(chosen["version"], "0.0.13");
}

#[test]
fn an_older_client_gets_the_newest_version_it_can_run() {
    let chosen = version_for(listed(), RELEASED, "ios", "").unwrap();
    assert_eq!(chosen["version"], "0.0.12");
    assert_eq!(chosen["base"], "plugins/astral.example@0.0.12/");
    assert_eq!(chosen["permissions"], json!(["net.discord"]));
    assert!(chosen.get("previous").is_none());
}

#[test]
fn a_client_older_than_every_version_gets_none() {
    assert!(version_for(listed(), ApiVersion::new(0, 1, 0), "ios", "").is_none());
}

#[test]
fn third_party_entries_never_fall_back() {
    let mut entry = listed();
    entry["repository"] = json!("https://example.com/index.toml");
    assert!(version_for(entry, RELEASED, "ios", "").is_none());
}

#[test]
fn a_package_without_platforms_runs_everywhere() {
    assert!(runs_on(&listed(), "android"));
    assert!(runs_on(&listed(), "ios"));
}

#[test]
fn a_package_listing_platforms_is_offered_only_there() {
    let mut package = listed();
    package["platforms"] = json!(["ios"]);

    assert!(runs_on(&package, "ios"));
    assert!(!runs_on(&package, "android"));
    assert!(version_for(package.clone(), ApiVersion::new(0, 2, 0), "android", "").is_none());
    assert_eq!(
        version_for(package, ApiVersion::new(0, 2, 0), "ios", "").unwrap()["version"],
        "0.0.13"
    );
}

#[test]
fn discord_releases_read_from_both_platforms_labels() {
    assert_eq!(discord_release("358.0 (126234)"), Some((358, 0)));
    assert_eq!(discord_release("359.11 - Stable · 359211"), Some((359, 11)));
    assert_eq!(discord_release("360"), Some((360, 0)));
    assert_eq!(discord_release("?"), None);
}

#[test]
fn a_package_needing_newer_discord_falls_back_or_hides() {
    let mut package = listed();
    package["min_discord"] = json!("359.0");
    package["previous"][0]["min_discord"] = json!("358.0");

    assert!(!runs_on_discord(&package, "358.0 (126234)"));
    assert!(runs_on_discord(&package, "359.11 - Stable · 359211"));
    assert!(runs_on_discord(&package, ""));

    let older = version_for(
        package.clone(),
        ApiVersion::new(0, 2, 0),
        "ios",
        "358.0 (126234)",
    )
    .unwrap();
    assert_eq!(older["version"], "0.0.12");
    assert_eq!(older["min_discord"], "358.0");

    let newest = version_for(package, ApiVersion::new(0, 2, 0), "ios", "359.0 (126900)").unwrap();
    assert_eq!(newest["version"], "0.0.13");
}

#[test]
fn a_withdrawn_version_is_never_offered() {
    let mut packages = json!([listed()]);
    mark_withdrawn(
        &mut packages,
        &json!({"withdrawn": [
            {"id": "astral.example", "versions": ["0.0.13", "0.0.12"]},
            {"id": "astral.other", "versions": ["0.0.9"]},
        ]}),
    );
    assert!(packages[0]["previous"][1].get("withdrawn").is_none());

    let chosen = version_for(packages[0].take(), ApiVersion::new(0, 2, 0), "ios", "").unwrap();
    assert_eq!(chosen["version"], "0.0.9");
    assert!(chosen.get("withdrawn").is_none());
    assert_eq!(chosen["withdrawn_versions"], json!(["0.0.13", "0.0.12"]));
}

#[test]
fn devices_on_a_withdrawn_version_move_to_the_offered_one() {
    let mut package = listed();
    package["withdrawn"] = json!(true);

    let chosen = version_for(package, ApiVersion::new(0, 2, 0), "ios", "").unwrap();
    assert_eq!(chosen["version"], "0.0.12");
    assert!(replaces_installed(&chosen, "0.0.13", newer));
    assert!(!replaces_installed(&chosen, "0.0.12", newer));
    assert!(replaces_installed(&chosen, "0.0.9", newer));

    let current = version_for(listed(), ApiVersion::new(0, 2, 0), "ios", "").unwrap();
    assert!(!replaces_installed(&current, "0.0.13", newer));
}
