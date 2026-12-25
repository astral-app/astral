use std::io::Write;

use astral_tools::axml::{add_scheme_filter, attribute_values};
use astral_tools::axml_writer::{Attribute, Element, Value, android, element, write};
use astral_tools::launcher_icons::{Patched, add, patched};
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
