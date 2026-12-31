use crate::support;

use std::path::Path;

use astral_tools::ipa;
use astral_tools::ipa_archive::{self as archive};
use astral_tools::ipa_groups::{self as groups, GROUP_REMAP_FRAMEWORK, GROUP_REMAP_INSTALL};
use astral_tools::macho;
use astral_tools::sideload;
use plist::Value;
use support::{bundle_binary, extension_info, group_dylib, plist, read_zip, temporary, write_zip};

const APP: &str = "Payload/Discord.app/";

fn entry(path: &str) -> String {
    format!("{APP}{path}")
}

#[test]
fn adds_weak_dylib_idempotently() {
    let original = bundle_binary();
    let patched = macho::add_weak_dylib(&original, GROUP_REMAP_INSTALL).expect("patched");
    assert!(macho::loads_dylib(&patched, GROUP_REMAP_INSTALL));
    assert_eq!(
        macho::add_weak_dylib(&patched, GROUP_REMAP_INSTALL).expect("second"),
        patched
    );
    assert!(macho::add_weak_dylib(&original[..32], GROUP_REMAP_INSTALL).is_err());
}

#[test]
fn group_remap_wires_discord_extensions_only() {
    let directory = temporary("groups");
    let ipa = directory.0.join("Discord.ipa");
    let names = [
        ("Share", "com.hammerandchisel.discord.Share"),
        (
            "BroadcastUpload",
            "com.hammerandchisel.discord.BroadcastUpload",
        ),
        (
            "NotificationService",
            "com.hammerandchisel.discord.NotificationService",
        ),
        ("OpenInAstral", "com.hammerandchisel.discord.OpenInAstral"),
    ];
    let mut entries = vec![
        (
            entry("Info.plist"),
            plist(&[
                (
                    "CFBundleIdentifier",
                    Value::String("com.hammerandchisel.discord".into()),
                ),
                ("CFBundleExecutable", Value::String("Discord".into())),
            ]),
        ),
        (entry("Discord"), bundle_binary()),
        (
            entry("PlugIns/OpenInAstral.appex/manifest.json"),
            b"{\"manifest_version\":3}".to_vec(),
        ),
    ];

    for (name, identifier) in names {
        entries.push((
            entry(&format!("PlugIns/{name}.appex/Info.plist")),
            extension_info(identifier, name),
        ));
        entries.push((
            entry(&format!("PlugIns/{name}.appex/{name}")),
            bundle_binary(),
        ));
    }

    let borrowed: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(&ipa, &borrowed);
    let library = directory.0.join("AstralGroups.dylib");
    std::fs::write(&library, group_dylib(GROUP_REMAP_INSTALL)).expect("library");
    groups::add_group_remap(&ipa, &library, |data, _| Ok(data.to_vec())).expect("remap");
    let patched = read_zip(&ipa);
    groups::validate_group_remap_library(&patched[&entry(GROUP_REMAP_FRAMEWORK)])
        .expect("embedded library");

    for name in ["Share", "BroadcastUpload", "NotificationService"] {
        let binary = &patched[&entry(&format!("PlugIns/{name}.appex/{name}"))];
        assert!(macho::loads_dylib(binary, GROUP_REMAP_INSTALL), "{name}");
    }

    assert!(!macho::loads_dylib(
        &patched[&entry("PlugIns/OpenInAstral.appex/OpenInAstral")],
        GROUP_REMAP_INSTALL
    ));
    groups::validate_ipa_group_wiring(&ipa).expect("wiring");
}

#[test]
fn open_in_astral_replaces_the_existing_extension() {
    let directory = temporary("extension");
    let ipa = directory.0.join("Discord.ipa");
    write_zip(
        &ipa,
        &[
            (
                &entry("Info.plist"),
                plist(&[(
                    "CFBundleIdentifier",
                    Value::String("com.hammerandchisel.discord".into()),
                )]),
            ),
            (&entry("PlugIns/OpenInAstral.appex/old"), b"old".to_vec()),
        ],
    );
    let extension = directory.0.join("OpenInAstral.appex");
    std::fs::create_dir_all(&extension).expect("extension");
    std::fs::write(
        extension.join("Info.plist"),
        extension_info("com.hammerandchisel.discord.OpenInAstral", "OpenInAstral"),
    )
    .expect("info");
    std::fs::write(extension.join("OpenInAstral"), bundle_binary()).expect("binary");
    std::fs::write(extension.join("manifest.json"), b"{\"manifest_version\":3}").expect("manifest");
    groups::add_open_in_astral(&ipa, &extension).expect("added");
    let entries = read_zip(&ipa);
    assert!(!entries.contains_key(&entry("PlugIns/OpenInAstral.appex/old")));
    assert_eq!(
        entries[&entry("PlugIns/OpenInAstral.appex/manifest.json")],
        b"{\"manifest_version\":3}"
    );
}

fn scheme_counts(info: &plist::Dictionary) -> std::collections::BTreeMap<String, usize> {
    let mut counts = std::collections::BTreeMap::new();

    for kind in info["CFBundleURLTypes"].as_array().expect("types") {
        for scheme in kind
            .as_dictionary()
            .and_then(|kind| kind.get("CFBundleURLSchemes"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            *counts
                .entry(scheme.as_string().unwrap_or_default().to_owned())
                .or_default() += 1;
        }
    }

    counts
}

#[test]
fn url_scheme_is_added_once() {
    let directory = temporary("scheme");
    let ipa = directory.0.join("Discord.ipa");
    let mut existing = plist::Dictionary::new();
    existing.insert(
        "CFBundleURLName".into(),
        Value::String("com.hammerandchisel.discord".into()),
    );
    existing.insert(
        "CFBundleURLSchemes".into(),
        Value::Array(vec![
            Value::String("discord".into()),
            Value::String("com.hammerandchisel.discord".into()),
        ]),
    );
    write_zip(
        &ipa,
        &[(
            &entry("Info.plist"),
            plist(&[
                (
                    "CFBundleIdentifier",
                    Value::String("com.hammerandchisel.discord".into()),
                ),
                (
                    "CFBundleURLTypes",
                    Value::Array(vec![Value::Dictionary(existing)]),
                ),
            ]),
        )],
    );
    ipa::add_url_scheme(&ipa, ipa::URL_SCHEME).expect("first");
    ipa::add_url_scheme(&ipa, ipa::URL_SCHEME).expect("second");
    let info = archive::read_plist(&read_zip(&ipa)[&entry("Info.plist")]).expect("info");
    let counts = scheme_counts(&info);
    assert_eq!(counts.get("discord"), Some(&1));
    assert_eq!(counts.get("com.hammerandchisel.discord"), Some(&1));
    assert_eq!(counts.get(ipa::URL_SCHEME), Some(&1));
}

#[test]
fn info_entries_are_declared_once() {
    let directory = temporary("background");
    let ipa = directory.0.join("Discord.ipa");
    write_zip(
        &ipa,
        &[(
            &entry("Info.plist"),
            plist(&[
                (
                    "CFBundleIdentifier",
                    Value::String("com.hammerandchisel.discord".into()),
                ),
                (
                    "UIBackgroundModes",
                    Value::Array(vec![Value::String("audio".into())]),
                ),
            ]),
        )],
    );
    ipa::add_info_entries(&ipa).expect("first");
    ipa::add_info_entries(&ipa).expect("second");
    let info = archive::read_plist(&read_zip(&ipa)[&entry("Info.plist")]).expect("info");

    let strings = |key: &str| -> Vec<String> {
        info[key]
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|value| value.as_string().map(str::to_owned))
            .collect()
    };

    assert_eq!(strings("UIBackgroundModes"), ["audio", "fetch"]);
    assert_eq!(
        strings("BGTaskSchedulerPermittedIdentifiers"),
        [ipa::BACKGROUND_TASK, ipa::CONTINUED_TASK]
    );
    assert_eq!(
        strings("NSBonjourServices"),
        [astral_tools::bonjour::BRIDGE_SERVICE]
    );
    assert!(info["NSLocalNetworkUsageDescription"].as_string().is_some());
    assert_eq!(strings(ipa::INTENTS_SUPPORTED), [ipa::NOTIFICATION_INTENT]);
}

#[test]
fn adds_the_shortcut_action_that_the_app_declares() {
    let directory = temporary("ipa-intent");
    let ipa = directory.0.join("Discord.ipa");
    write_zip(&ipa, &[(&entry("Info.plist"), plist(&[]))]);
    ipa::add_intent_definition(&ipa).expect("first");
    ipa::add_intent_definition(&ipa).expect("second");
    let files = read_zip(&ipa);
    let definition =
        archive::read_plist(&files[&entry(ipa::INTENT_DEFINITION)]).expect("definition");
    let intents = definition["INIntents"].as_array().expect("intents");
    let intent = intents[0].as_dictionary().expect("intent");
    let parameters: Vec<_> = intent["INIntentParameters"]
        .as_array()
        .expect("parameters")
        .iter()
        .filter_map(|parameter| parameter.as_dictionary()?["INIntentParameterName"].as_string())
        .collect();

    assert_eq!(
        intent["INIntentClassName"].as_string(),
        Some(ipa::NOTIFICATION_INTENT)
    );
    assert_eq!(parameters, ["heading", "subheading", "message"]);
}

#[test]
fn validates_extension_sets() {
    let source = vec![
        entry("PlugIns/BroadcastUpload.appex/Info.plist"),
        entry("PlugIns/Share.appex/Info.plist"),
    ];
    let mut complete = source.clone();
    complete.push(entry("PlugIns/OpenInAstral.appex/Info.plist"));
    groups::validate_ipa_extensions(&source, &complete, &["OpenInAstral.appex"]).expect("complete");
    let dropped = groups::validate_ipa_extensions(&source, &source[..1], &[]).expect_err("dropped");
    assert!(dropped.contains("Share.appex"));
    let omitted = groups::validate_ipa_extensions(&source, &source, &["OpenInAstral.appex"])
        .expect_err("omitted");
    assert!(omitted.contains("OpenInAstral.appex"));
}

#[test]
fn manifest_records_source_and_astral_extensions() {
    let directory = temporary("manifest");
    let ipa = directory.0.join("Discord.ipa");
    let extensions = ["Share", "BroadcastUpload", "NotificationService"];
    let mut source = vec![entry("Info.plist")];
    let mut entries = vec![(
        entry("Info.plist"),
        plist(&[(
            "CFBundleIdentifier",
            Value::String("com.hammerandchisel.discord".into()),
        )]),
    )];

    for name in extensions {
        let path = entry(&format!("PlugIns/{name}.appex/Info.plist"));
        source.push(path.clone());
        entries.push((
            path,
            extension_info(&format!("com.hammerandchisel.discord.{name}"), name),
        ));
    }

    let borrowed: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(&ipa, &borrowed);
    groups::add_extension_manifest(&ipa, &source, &groups::REQUIRED_EXTENSIONS).expect("manifest");
    let manifest: toml::Table =
        String::from_utf8(read_zip(&ipa)[&entry("AstralExtensions.toml")].clone())
            .expect("utf-8")
            .parse()
            .expect("toml");
    let listed: Vec<String> = manifest["extensions"]
        .clone()
        .try_into()
        .expect("extensions");
    assert_eq!(
        listed,
        [
            "BroadcastUpload.appex",
            "NotificationService.appex",
            "OpenInAstral.appex",
            "Share.appex"
        ]
    );
}

#[test]
fn leaves_out_only_the_push_extension() {
    let directory = temporary("push-extension");
    let ipa = directory.0.join("Discord.ipa");
    let mut entries = vec![(
        entry("Info.plist"),
        plist(&[(
            "CFBundleIdentifier",
            Value::String("com.hammerandchisel.discord".into()),
        )]),
    )];

    for name in ["Share", "NotificationService"] {
        entries.push((
            entry(&format!("PlugIns/{name}.appex/Info.plist")),
            extension_info(&format!("com.hammerandchisel.discord.{name}"), name),
        ));
        entries.push((
            entry(&format!("PlugIns/{name}.appex/{name}")),
            bundle_binary(),
        ));
    }

    let borrowed: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(&ipa, &borrowed);
    let kept = groups::drop_push_extension(&ipa).expect("dropped");

    assert_eq!(
        read_zip(&ipa).keys().cloned().collect::<Vec<_>>(),
        [
            entry("Info.plist"),
            entry("PlugIns/Share.appex/Info.plist"),
            entry("PlugIns/Share.appex/Share"),
        ]
    );
    let manifest =
        groups::extension_manifest(&kept, &groups::REQUIRED_EXTENSIONS).expect("manifest");
    assert!(
        !String::from_utf8(manifest)
            .expect("utf-8")
            .contains("NotificationService")
    );
}

#[test]
fn signed_app_reports_missing_manifest_extensions() {
    let directory = temporary("signed-manifest");
    let app = &directory.0;
    std::fs::write(
        app.join("AstralExtensions.toml"),
        "extensions = [\"BroadcastUpload.appex\", \"OpenInAstral.appex\", \"Share.appex\"]\n",
    )
    .expect("manifest");

    for extension in ["OpenInAstral.appex", "Share.appex"] {
        std::fs::create_dir_all(app.join("PlugIns").join(extension)).expect("bundle");
    }

    assert!(
        groups::validate_signed_extensions(app)
            .expect_err("missing")
            .contains("BroadcastUpload.appex")
    );
    std::fs::create_dir_all(app.join("PlugIns/BroadcastUpload.appex")).expect("bundle");
    groups::validate_signed_extensions(app).expect("complete");
}

fn write_signed_extension(app: &Path, name: &str, identifier: &str, binary: Vec<u8>) {
    let bundle = app.join("PlugIns").join(format!("{name}.appex"));
    std::fs::create_dir_all(&bundle).expect("bundle");
    std::fs::write(bundle.join("Info.plist"), extension_info(identifier, name)).expect("info");
    std::fs::write(bundle.join(name), binary).expect("binary");
}

#[test]
fn signed_app_rejects_unwired_discord_extension() {
    let directory = temporary("signed-groups");
    let app = &directory.0;
    let app_id = "com.astral.client";
    std::fs::write(
        app.join("Info.plist"),
        plist(&[
            ("CFBundleIdentifier", Value::String(app_id.into())),
            ("CFBundleExecutable", Value::String("Discord".into())),
        ]),
    )
    .expect("info");
    std::fs::write(app.join("Discord"), bundle_binary()).expect("binary");
    std::fs::create_dir_all(app.join("Frameworks")).expect("frameworks");
    std::fs::write(
        app.join(GROUP_REMAP_FRAMEWORK),
        group_dylib(GROUP_REMAP_INSTALL),
    )
    .expect("library");
    let wired = || macho::add_weak_dylib(&bundle_binary(), GROUP_REMAP_INSTALL).expect("wired");
    write_signed_extension(app, "Share", &format!("{app_id}.Share"), bundle_binary());
    write_signed_extension(
        app,
        "BroadcastUpload",
        &format!("{app_id}.BroadcastUpload"),
        wired(),
    );
    write_signed_extension(
        app,
        "OpenInAstral",
        &format!("{app_id}.OpenInAstral"),
        bundle_binary(),
    );
    assert!(
        groups::validate_signed_group_wiring(app)
            .expect_err("unwired")
            .contains("Share.appex")
    );
    write_signed_extension(app, "Share", &format!("{app_id}.Share"), wired());
    groups::validate_signed_group_wiring(app).expect("wired");
}

#[test]
fn extension_bundle_id_uses_the_parent_identifier() {
    assert_eq!(
        sideload::extension_bundle_id("com.discord", "app.astral.discord", "com.discord.Share")
            .expect("mapped"),
        "app.astral.discord.Share"
    );
    assert!(
        sideload::extension_bundle_id("com.discord", "app.astral.discord", "com.other.Share")
            .is_err()
    );
}

#[test]
fn stamps_the_host_versions_into_the_extension() {
    let host = astral_tools::ipa::HostApp {
        identifier: "com.hammerandchisel.discord".into(),
        version: "357.0".into(),
        build: "124951".into(),
    };

    let mut info = plist::Dictionary::new();
    astral_tools::ipa::stamp_extension_info(&mut info, &host);
    assert_eq!(
        info.get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string),
        Some("357.0")
    );
    assert_eq!(
        info.get("CFBundleVersion")
            .and_then(plist::Value::as_string),
        Some("124951")
    );
}

#[test]
fn stamps_the_alpha_number_onto_the_build_and_keeps_discords() {
    let mut info = plist::Dictionary::new();
    info.insert("CFBundleVersion".into(), "124951".into());
    astral_tools::ipa::stamp_build_info(&mut info, "46");
    assert_eq!(
        info.get("CFBundleVersion")
            .and_then(plist::Value::as_string),
        Some("124951.46")
    );
    assert_eq!(
        info.get(astral_tools::ipa::ORIGINAL_BUILD_KEY)
            .and_then(plist::Value::as_string),
        Some("124951")
    );
    let mut untouched = plist::Dictionary::new();
    untouched.insert("CFBundleVersion".into(), "124951".into());
    astral_tools::ipa::stamp_build_info(&mut untouched, "");
    assert!(
        untouched
            .get(astral_tools::ipa::ORIGINAL_BUILD_KEY)
            .is_none()
    );
}

#[test]
fn adds_astral_icons_beside_discords_own() {
    use astral_tools::ipa::{ALTERNATE_ICONS, add_icon_entries};
    let mut info = plist::Dictionary::new();
    let mut existing = plist::Dictionary::new();
    existing.insert(
        "Nitro".into(),
        plist::Value::Dictionary(plist::Dictionary::new()),
    );
    let mut icons = plist::Dictionary::new();
    icons.insert(
        "CFBundleAlternateIcons".into(),
        plist::Value::Dictionary(existing),
    );
    info.insert("CFBundleIcons".into(), plist::Value::Dictionary(icons));
    add_icon_entries(&mut info);

    let alternates = |key: &str| {
        info.get(key)
            .and_then(plist::Value::as_dictionary)
            .and_then(|icons| icons.get("CFBundleAlternateIcons"))
            .and_then(plist::Value::as_dictionary)
            .cloned()
            .unwrap_or_default()
    };

    assert!(alternates("CFBundleIcons").contains_key("Nitro"));

    for name in ALTERNATE_ICONS {
        assert_eq!(
            alternates("CFBundleIcons")[name]
                .as_dictionary()
                .and_then(|icon| icon.get("CFBundleIconName"))
                .and_then(plist::Value::as_string),
            Some(name)
        );
        assert!(alternates("CFBundleIcons~ipad").contains_key(name));
    }
}

#[test]
fn names_astral_in_the_short_version_and_keeps_discords() {
    let mut info = plist::Dictionary::new();
    info.insert("CFBundleShortVersionString".into(), "359.0".into());
    astral_tools::ipa::stamp_version_info(&mut info, "0.10.0");
    assert_eq!(
        info.get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string),
        Some("359.0_0.10.0")
    );
    assert_eq!(
        info.get(astral_tools::ipa::ORIGINAL_VERSION_KEY)
            .and_then(plist::Value::as_string),
        Some("359.0")
    );
    astral_tools::ipa::stamp_version_info(&mut info, "0.11.0");
    assert_eq!(
        info.get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string),
        Some("359.0_0.10.0")
    );
}

#[test]
fn adds_the_layered_icons_to_discords_own_catalog() {
    use astral_tools_build::asset_catalog::AssetCatalog;
    let directory = temporary("icons");
    let ipa = directory.0.join("Discord.ipa");
    let icons =
        std::fs::read(astral_tools::repo::path(&["apps", "ios", "app-icons"]).join("AppIcons.car"))
            .expect("icons");
    write_zip(
        &ipa,
        &[
            (&entry("Info.plist"), plist(&[])),
            (&entry("Assets.car"), icons.clone()),
        ],
    );
    ipa::add_alternate_icons(&ipa).expect("icons");
    let entries = read_zip(&ipa);
    let names = |bytes: &[u8]| AssetCatalog::read(bytes.to_vec()).expect("catalog").names();

    assert_eq!(names(&entries[&entry("Assets.car")]), names(&icons));
    assert!(entries.contains_key(&entry("AstralIcon60x60@3x.png")));
}
