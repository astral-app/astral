use std::path::Path;

use astral_tools::android_part::{
    BUNDLED_FILE, DESCRIPTION_ENTRY, DESCRIPTION_FILE, Foundation, PERMISSIONS, Part, RELEASED_FILE,
};

use astral_tools::apk_patcher::{Loader, Placement, embed_loader, loader};
use astral_tools::apk_signing::{sign_v2, verify};
use astral_tools::axml;
use astral_tools::axml_writer::{Element, Value, android, element, plain, write};

use crate::apk_patcher::{MANIFEST, archive, fixture_key};
use astral_tools::zip_align::align;

use crate::support::{read_zip, temporary};
use zip::CompressionMethod;

fn built_loader(directory: &Path) -> Loader {
    let library = directory.join("libastral.so");
    let resources = directory.join("resources");
    std::fs::create_dir_all(&resources).expect("resources");
    std::fs::write(&library, b"elf").expect("library");
    std::fs::write(resources.join("catalog.json"), b"{}").expect("resource");

    loader(&library, &resources, fixture_key()).expect("loader")
}

fn permission(name: &str) -> Element {
    element(
        "uses-permission",
        vec![android("name", Value::Text(name.to_owned()))],
        Vec::new(),
    )
}

fn discord_manifest() -> Vec<u8> {
    write(&element(
        "manifest",
        vec![
            android("versionCode", Value::Integer(361_205)),
            plain("package", Value::Text("com.discord".to_owned())),
        ],
        vec![
            element(
                "uses-sdk",
                vec![
                    android("minSdkVersion", Value::Integer(24)),
                    android("targetSdkVersion", Value::Integer(36)),
                ],
                Vec::new(),
            ),
            permission("android.permission.INTERNET"),
            permission(PERMISSIONS[0]),
            element(
                "application",
                vec![android(
                    "appComponentFactory",
                    Value::Text("app.astral.fixture.Factory".to_owned()),
                )],
                Vec::new(),
            ),
        ],
    ))
    .expect("manifest")
}

fn discord() -> Vec<u8> {
    let unsigned = archive(&[
        (
            "AndroidManifest.xml",
            &discord_manifest(),
            CompressionMethod::Deflated,
        ),
        ("classes.dex", b"first", CompressionMethod::Deflated),
    ]);

    sign_v2(&align(&unsigned).expect("align"), &fixture_key()).expect("sign")
}

#[test]
fn a_separate_part_leaves_only_the_loader_in_discord() {
    let directory = temporary("part-placement");
    let base = directory.0.join("base.apk");
    std::fs::write(&base, discord()).expect("apk");
    embed_loader(&base, &built_loader(&directory.0), Placement::SeparatePart).expect("embed");
    let entries = read_zip(&base);

    assert!(entries.contains_key("classes2.dex"));
    assert!(!entries.contains_key("lib/arm64-v8a/libastral.so"));
    assert!(
        !entries
            .keys()
            .any(|name| name.starts_with("assets/astral/"))
    );

    let requested =
        axml::attribute_values(&entries["AndroidManifest.xml"], "uses-permission", "name")
            .expect("permissions");

    for permission in PERMISSIONS {
        assert_eq!(
            requested.iter().filter(|name| *name == permission).count(),
            1
        );
    }
}

#[test]
fn the_part_is_a_signed_split_of_discord() {
    let directory = temporary("part-split");
    let loader = built_loader(&directory.0);
    Part {
        version: "0.90.0",
        discord_version_code: 361_205,
        foundation: "f1",
    }
    .write(&loader, &directory.0, &directory.0)
    .expect("write");
    let apk = directory.0.join(BUNDLED_FILE);
    let bytes = std::fs::read(&apk).expect("part");
    let entries = read_zip(&apk);
    let manifest = &entries["AndroidManifest.xml"];

    assert_eq!(verify(&bytes).expect("signature").len(), 1);
    assert_eq!(
        bytes,
        std::fs::read(directory.0.join(RELEASED_FILE)).expect("released")
    );
    assert_eq!(entries["lib/arm64-v8a/libastral.so"], b"elf");
    assert_eq!(entries["assets/astral/catalog.json"], b"{}");
    assert_eq!(
        axml::integer_attribute(manifest, "manifest", "versionCode").expect("code"),
        Some(361_205)
    );
    assert_eq!(
        axml::attribute_values(manifest, "manifest", "split").expect("split"),
        ["astral"]
    );

    let inside: serde_json::Value =
        serde_json::from_slice(&entries[DESCRIPTION_ENTRY]).expect("description");
    let released: serde_json::Value = serde_json::from_slice(
        &std::fs::read(directory.0.join(DESCRIPTION_FILE)).expect("released description"),
    )
    .expect("released json");
    assert_eq!(inside["foundation"], released["foundation"]);
    assert_eq!(released["size"], bytes.len());
}

#[test]
fn the_foundation_changes_with_discord_but_not_with_packing() {
    let directory = temporary("part-foundation");

    let foundation = |name: &str, code: &[u8], method: CompressionMethod| {
        let apk = directory.0.join(name);
        std::fs::write(
            &apk,
            archive(&[
                ("AndroidManifest.xml", MANIFEST, CompressionMethod::Deflated),
                ("classes.dex", code, method),
            ]),
        )
        .expect("apk");
        let mut foundation = Foundation::default();
        foundation.add("base.apk", &apk).expect("add");
        foundation.identifier()
    };

    let first = foundation("a.apk", b"first", CompressionMethod::Deflated);

    assert_eq!(
        first,
        foundation("b.apk", b"first", CompressionMethod::Stored)
    );
    assert_ne!(
        first,
        foundation("c.apk", b"other", CompressionMethod::Deflated)
    );
}
