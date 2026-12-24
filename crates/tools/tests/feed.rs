use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use astral_tools::feed::{self, IpaFacts, add_version, follow_daily};
use astral_tools::hex;
use plist::Value;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::support::{bundle_binary, entitled_binary, plist, temporary, write_zip};

fn facts(build: &str, entitlement: &str) -> IpaFacts {
    IpaFacts {
        version: "357.0".into(),
        minimum_os: "18.0".into(),
        size: 10,
        sha256: format!("sha-{build}"),
        entitlements: BTreeSet::from([entitlement.to_owned()]),
        privacy: BTreeMap::from([("NSCameraUsageDescription".to_owned(), "camera".to_owned())]),
    }
}

#[test]
fn lists_each_build_once_and_unions_permissions() {
    let mut source = json!({ "apps": [{ "versions": [], "appPermissions": { "entitlements": ["old"], "privacy": {} } }] });
    add_version(
        &mut source,
        &facts("1", "a"),
        "https://x/1.ipa",
        "2026-11-26",
        "one",
    )
    .unwrap();
    add_version(
        &mut source,
        &facts("2", "b"),
        "https://x/2.ipa",
        "2026-11-27",
        "two",
    )
    .unwrap();
    add_version(
        &mut source,
        &facts("2", "b"),
        "https://x/2.ipa",
        "2026-11-27",
        "two again",
    )
    .unwrap();
    let app = &source["apps"][0];
    assert_eq!(app["versions"].as_array().unwrap().len(), 2);
    assert_eq!(app["versions"][0]["sha256"], "sha-2");
    assert_eq!(app["versions"][1]["sha256"], "sha-1");
    assert!(app["versions"][0].get("buildVersion").is_none());
    assert_eq!(app["versions"][0]["localizedDescription"], "two again");
    assert_eq!(
        app["appPermissions"]["entitlements"],
        json!(["a", "b", "old"])
    );
    assert_eq!(
        app["appPermissions"]["privacy"]["NSCameraUsageDescription"],
        "camera"
    );
}

#[test]
fn drops_builds_without_phoenix() {
    let mut source = json!({ "apps": [{ "versions": [{ "version": "355.0", "downloadURL": "https://x/old.ipa" }] }] });
    let mut old = facts("1", "a");
    old.version = "356.7".into();
    assert!(add_version(&mut source, &old, "https://x/356.ipa", "2026-11-27", "old").is_err());
    add_version(
        &mut source,
        &facts("2", "b"),
        "https://x/2.ipa",
        "2026-11-27",
        "two",
    )
    .unwrap();
    let versions = source["apps"][0]["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["version"], "357.0");
}

fn empty_source() -> serde_json::Value {
    json!({ "apps": [{ "versions": [] }] })
}

fn release(source: &mut serde_json::Value, build: &str, date: &str) {
    let url = format!("https://x/{build}.ipa");
    add_version(source, &facts(build, build), &url, date, "").unwrap();
}

fn listed_builds(source: &serde_json::Value) -> Vec<&str> {
    source["apps"][0]["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|version| version["sha256"].as_str().unwrap())
        .map(|hash| hash.strip_prefix("sha-").unwrap())
        .collect()
}

#[test]
fn the_every_source_keeps_the_last_five_builds() {
    let mut every = empty_source();

    for build in ["0", "1", "2", "3", "4", "5", "6"] {
        release(&mut every, build, "2026-12-23T10:00:00Z");
    }

    assert_eq!(listed_builds(&every), ["6", "5", "4", "3", "2"]);
}

#[test]
fn the_daily_source_offers_the_last_build_of_each_finished_day() {
    let (mut every, mut daily) = (empty_source(), empty_source());

    for (build, date) in [
        ("0", "2026-12-22T09:00:00Z"),
        ("1", "2026-12-23T03:14:00Z"),
        ("2", "2026-12-23T14:05:00Z"),
        ("3", "2026-12-24T00:01:00Z"),
        ("4", "2026-12-24T08:00:00Z"),
    ] {
        release(&mut every, build, date);
        follow_daily(&mut daily, &mut every, date).unwrap();
    }

    assert_eq!(listed_builds(&daily), ["2", "0"]);
    assert_eq!(
        daily["apps"][0]["appPermissions"]["entitlements"],
        json!(["0", "1", "2", "3", "4"])
    );
    assert!(follow_daily(&mut daily, &mut every, "2026-12-25T00:30:00Z").unwrap());
    assert_eq!(listed_builds(&daily), ["4", "2", "0"]);
    assert!(!follow_daily(&mut daily, &mut every, "2026-12-25T01:00:00Z").unwrap());
}

fn write_release_ipa(directory: &Path, name: &str) -> String {
    let path = directory.join(name);
    let info = plist(&[
        ("CFBundleExecutable", Value::String("Discord".into())),
        (
            "CFBundleShortVersionString",
            Value::String("360.0_0.48.0".into()),
        ),
        ("CFBundleVersion", Value::String("1".into())),
    ]);
    write_zip(
        &path,
        &[
            ("Payload/Discord.app/Info.plist", info),
            ("Payload/Discord.app/Discord", bundle_binary()),
            ("Payload/Discord.app/name", name.into()),
        ],
    );

    path.display().to_string()
}

#[test]
fn writes_every_feed_the_template_names() {
    let site = temporary("feeds");
    let ipa = write_release_ipa(&site.0, "astral-0.48.0.ipa");
    let slim = write_release_ipa(&site.0, "astral-0.48.0-slim.ipa");
    let template = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/release/app-repo.toml"
    );
    let arguments = [
        "app-sources",
        "--site",
        &site.0.display().to_string(),
        "--template",
        template,
        "--ipa",
        &ipa,
        "--slim",
        &slim,
        "--url",
        "https://x/v0.48.0",
        "--date",
        "2026-12-23T03:14:00Z",
    ]
    .map(str::to_owned);
    feed::run(&arguments).unwrap();

    for (file, identifier, download) in [
        ("app-repo.json", "app.astral.ios.repo", "astral-0.48.0.ipa"),
        (
            "repo/app-repo-slim.json",
            "app.astral.ios.repo.slim",
            "astral-0.48.0-slim.ipa",
        ),
        (
            "repo/app-repo-daily.json",
            "app.astral.ios.repo.daily",
            "astral-0.48.0.ipa",
        ),
        (
            "repo/app-repo-daily-slim.json",
            "app.astral.ios.repo.daily.slim",
            "astral-0.48.0-slim.ipa",
        ),
    ] {
        let text = std::fs::read_to_string(site.0.join(file)).unwrap();
        let source: serde_json::Value = serde_json::from_str(&text).unwrap();
        let version = &source["apps"][0]["versions"][0];
        let bytes = std::fs::read(site.0.join(download)).unwrap();
        assert_eq!(source["identifier"], identifier);
        assert!(source.get("feeds").is_none());
        assert_eq!(
            version["downloadURL"],
            format!("https://x/v0.48.0/{download}")
        );
        assert_eq!(version["sha256"], hex::lower(&Sha256::digest(bytes)));
    }
}

#[test]
fn permissions_cover_the_app_and_its_extensions() {
    let directory = temporary("feed-permissions");
    let path = directory.0.join("astral.ipa");

    let info = |executable: &str, privacy: (&str, &str)| {
        plist(&[
            ("CFBundleExecutable", Value::String(executable.into())),
            (privacy.0, Value::String(privacy.1.into())),
        ])
    };

    write_zip(
        &path,
        &[
            (
                "Payload/Discord.app/Info.plist",
                info("Discord", ("NSCameraUsageDescription", "video calls")),
            ),
            (
                "Payload/Discord.app/Discord",
                entitled_binary(&["aps-environment"]),
            ),
            (
                "Payload/Discord.app/PlugIns/BroadcastUpload.appex/Info.plist",
                info(
                    "BroadcastUpload",
                    ("NSMicrophoneUsageDescription", "screen share"),
                ),
            ),
            (
                "Payload/Discord.app/PlugIns/BroadcastUpload.appex/BroadcastUpload",
                entitled_binary(&["com.apple.developer.kernel.increased-memory-limit"]),
            ),
        ],
    );
    let facts = feed::ipa_facts(&path).unwrap();
    assert_eq!(
        facts.entitlements,
        BTreeSet::from([
            "aps-environment".to_owned(),
            "com.apple.developer.kernel.increased-memory-limit".to_owned(),
        ])
    );
    assert_eq!(
        facts.privacy.keys().collect::<Vec<_>>(),
        ["NSCameraUsageDescription", "NSMicrophoneUsageDescription"]
    );
}
