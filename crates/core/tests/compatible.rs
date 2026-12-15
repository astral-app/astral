use astral_core::plugins::compatible::{runs_on, version_for};
use astral_core::plugins::package::ApiVersion;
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
    let chosen = version_for(listed(), ApiVersion::new(0, 2, 0), "ios").unwrap();
    assert_eq!(chosen["version"], "0.0.13");
}

#[test]
fn an_older_client_gets_the_newest_version_it_can_run() {
    let chosen = version_for(listed(), RELEASED, "ios").unwrap();
    assert_eq!(chosen["version"], "0.0.12");
    assert_eq!(chosen["base"], "plugins/astral.example@0.0.12/");
    assert_eq!(chosen["permissions"], json!(["net.discord"]));
    assert!(chosen.get("previous").is_none());
}

#[test]
fn a_client_older_than_every_version_gets_none() {
    assert!(version_for(listed(), ApiVersion::new(0, 1, 0), "ios").is_none());
}

#[test]
fn third_party_entries_never_fall_back() {
    let mut entry = listed();
    entry["repository"] = json!("https://example.com/index.toml");
    assert!(version_for(entry, RELEASED, "ios").is_none());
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
    assert!(version_for(package.clone(), ApiVersion::new(0, 2, 0), "android").is_none());
    assert_eq!(
        version_for(package, ApiVersion::new(0, 2, 0), "ios").unwrap()["version"],
        "0.0.13"
    );
}
