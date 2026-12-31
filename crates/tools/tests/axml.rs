use std::io::Write;

use astral_tools::arsc;
use astral_tools::axml::{add_scheme_filter, add_web_links, attribute_values};
use astral_tools::axml_writer::{Attribute, Element, Value, android, element, write};
use astral_tools::launcher_icons::{Patched, add, patched};
use astral_tools::web_links::{self, addon_patterns};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::support::temporary;

#[test]
fn patches_a_manifest_from_the_environment() {
    let Ok(path) = std::env::var("ASTRAL_TEST_MANIFEST") else {
        return;
    };

    let manifest = std::fs::read(&path).expect("manifest");
    let patched = add_scheme_filter(&manifest, "com.discord.main.MainActivity", "astral")
        .expect("patch")
        .expect("changed");
    assert!(
        add_scheme_filter(&patched, "com.discord.main.MainActivity", "astral")
            .expect("repatch")
            .is_none()
    );
    std::fs::write(format!("{path}.patched"), patched).expect("write");
}

#[test]
fn refuses_text_that_is_not_a_binary_manifest() {
    assert!(add_scheme_filter(b"<manifest/>", "a", "astral").is_err());
}

#[test]
fn adds_astral_icons_to_an_apk_from_the_environment() {
    let Ok(path) = std::env::var("ASTRAL_TEST_APK") else {
        return;
    };

    let pictures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/android/app-icons");
    assert!(add(std::path::Path::new(&path), &pictures).expect("icons"));
}

fn text(name: &str, value: &str) -> Attribute {
    android(name, Value::Text(value.to_owned()))
}

fn launcher_entry(name: &str, own_icon: bool) -> Element {
    let mut attributes = vec![
        text("name", name),
        text("targetActivity", "com.discord.main.MainActivity"),
        android("enabled", Value::Flag(true)),
    ];

    if own_icon {
        attributes.push(android("icon", Value::Reference(0x7f10_000e)));
    }

    let launcher = element(
        "category",
        vec![text("name", "android.intent.category.LAUNCHER")],
        Vec::new(),
    );

    element(
        "activity-alias",
        attributes,
        vec![element("intent-filter", Vec::new(), vec![launcher])],
    )
}

fn manifest_with(entries: Vec<Element>) -> Vec<u8> {
    let application = element("application", Vec::new(), entries);

    write(&element("manifest", Vec::new(), vec![application])).expect("manifest")
}

fn empty_table() -> Vec<u8> {
    let mut table = vec![2, 0, 12, 0, 40, 0, 0, 0, 0, 0, 0, 0];
    table.extend([1, 0, 28, 0, 28, 0, 0, 0]);
    table.extend([0; 8]);
    table.extend([0, 1, 0, 0, 28, 0, 0, 0, 0, 0, 0, 0]);
    table
}

#[test]
fn adds_a_launcher_entry_for_each_astral_icon() {
    let manifest = manifest_with(vec![
        launcher_entry("com.discord.main.MainDefault", false),
        launcher_entry("com.discord.main.MainPastel", true),
    ]);
    let Patched { manifest, table } = patched(&manifest, &empty_table())
        .expect("patch")
        .expect("icons");
    assert_eq!(
        attribute_values(&manifest, "activity-alias", "name").expect("names"),
        [
            "com.discord.main.MainDefault",
            "com.discord.main.MainPastel",
            "app.astral.icon.AstralIcon",
            "app.astral.icon.AstralMidnightIcon"
        ]
    );
    let size = u32::from_le_bytes(table[4..8].try_into().expect("size")) as usize;
    assert_eq!(size, table.len());
    assert_eq!(table[8], 1);
    assert!(patched(&manifest, &table).is_err());
}

#[test]
fn leaves_an_app_without_its_own_launcher_icons_alone() {
    let manifest = manifest_with(vec![launcher_entry("com.discord.main.MainDefault", false)]);
    assert!(patched(&manifest, &empty_table()).expect("patch").is_none());
}

#[test]
fn keeps_the_resource_table_stored_so_android_installs_it() {
    let directory = temporary("launcher-icons");
    let apk = directory.0.join("base.apk");
    let manifest = manifest_with(vec![launcher_entry("com.discord.main.MainPastel", true)]);
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&apk).expect("apk"));

    for (name, data) in [
        ("AndroidManifest.xml", manifest),
        ("resources.arsc", empty_table()),
    ] {
        writer
            .start_file(name, SimpleFileOptions::default())
            .expect("entry");
        writer.write_all(&data).expect("data");
    }

    writer.finish().expect("finish");
    let pictures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/android/app-icons");
    assert!(add(&apk, &pictures).expect("icons"));
    let mut patched =
        zip::ZipArchive::new(std::fs::File::open(&apk).expect("open")).expect("archive");
    assert_eq!(patched.len(), 9);
    assert_eq!(
        patched
            .by_name("resources.arsc")
            .expect("table")
            .compression(),
        CompressionMethod::Stored
    );
}

fn web_link(host: &str, pattern: &str) -> Element {
    element(
        "data",
        vec![
            text("scheme", "https"),
            text("host", host),
            text("pathPattern", pattern),
        ],
        Vec::new(),
    )
}

fn manifest_with_web_links() -> Vec<u8> {
    let filter = element(
        "intent-filter",
        vec![android("autoVerify", Value::Flag(true))],
        vec![
            element(
                "action",
                vec![text("name", "android.intent.action.VIEW")],
                Vec::new(),
            ),
            web_link("discord.com", "/app"),
            web_link("*.discord.com", "/invite/.*"),
        ],
    );

    manifest_with(vec![element(
        "activity",
        vec![text("name", "com.discord.main.MainActivity")],
        vec![filter],
    )])
}

#[test]
fn addon_pages_open_in_the_app_and_the_lists_beside_them_do_not() {
    let catalog = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/catalog/index.toml"),
    )
    .expect("catalog");
    let patterns = addon_patterns(&catalog).expect("patterns");

    let opens = |path: &str| {
        patterns.iter().any(|pattern| {
            regex::Regex::new(&format!("^{pattern}$"))
                .expect("pattern")
                .is_match(path)
        })
    };

    for addon in ["astral.translate", "aurora-veil", "campfire"] {
        assert!(opens(&format!("/addons/{addon}")), "{addon}");
    }

    for list in ["", "plugins", "themes", "packs", "shaders", "bundles"] {
        assert!(!opens(&format!("/addons/{list}")), "{list}");
    }

    let manifest = add_web_links(&manifest_with_web_links(), "astral.llc", &patterns)
        .expect("patch")
        .expect("links");
    let hosts = attribute_values(&manifest, "data", "host").expect("hosts");
    assert_eq!(hosts[..2], ["discord.com", "*.discord.com"]);
    assert_eq!(hosts[2..], vec!["astral.llc"; patterns.len()]);
    assert_eq!(
        attribute_values(&manifest, "data", "pathPattern").expect("paths")[2..],
        patterns
    );
    assert_eq!(
        attribute_values(&manifest, "action", "name").expect("actions"),
        ["android.intent.action.VIEW"; 2]
    );
    assert!(
        add_web_links(&manifest, "astral.llc", &patterns)
            .expect("again")
            .is_none()
    );
}

#[test]
fn an_app_without_verified_links_gets_none() {
    let manifest = manifest_with(vec![launcher_entry("com.discord.main.MainDefault", false)]);
    assert!(
        add_web_links(&manifest, "astral.llc", &[])
            .expect("patch")
            .is_none()
    );
}

#[test]
fn a_text_changes_where_the_table_already_uses_it() {
    let discord = r#"[{"include": "https://discord.com/.well-known/assetlinks.json"}]"#;
    let table = arsc::add_package(
        &empty_table(),
        "app.astral.test",
        &[arsc::Kind {
            name: "string",
            density: 0,
            files: vec![
                ("before", "one".to_owned()),
                ("statements", discord.to_owned()),
            ],
        }],
    )
    .expect("table");
    let changed = web_links::patched(&manifest_with_web_links(), &table, &[])
        .expect("patch")
        .expect("links")
        .table;
    let size = u32::from_le_bytes(changed[4..8].try_into().expect("size")) as usize;
    assert_eq!(size, changed.len());
    let text = arsc::texts(&changed).expect("texts");
    assert_eq!(text[0], "one");
    let statements: serde_json::Value = serde_json::from_str(&text[1]).expect("json");
    assert_eq!(statements[0]["target"]["site"], "https://astral.llc");
    assert_eq!(
        statements[1]["include"],
        "https://discord.com/.well-known/assetlinks.json"
    );
}
