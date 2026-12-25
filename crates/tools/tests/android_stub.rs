use astral_tools::android_module::{manifest, version_code};
use astral_tools::android_stub::{LoaderConfig, dex};
use astral_tools::axml;

#[test]
fn writes_the_stub_dex() {
    let bytes = dex(&LoaderConfig {
        factory: Some("com.discord.TTIComponentFactory"),
        signature: "abcd",
    })
    .expect("dex");
    assert_eq!(&bytes[0..8], b"dex\n039\0");

    if let Ok(path) = std::env::var("ASTRAL_STUB_DEX_OUT") {
        std::fs::write(path, &bytes).expect("write");
    }
}

#[test]
fn writes_a_manifest_the_patcher_can_read() {
    let written = manifest("1.2.3").expect("manifest");
    assert_eq!(
        axml::integer_attribute(&written, "uses-sdk", "minSdkVersion").expect("sdk"),
        Some(28)
    );
    assert_eq!(
        axml::attribute_values(&written, "meta-data", "value").expect("value"),
        ["astral for Discord"]
    );
    assert_eq!(
        axml::attribute_values(&written, "manifest", "versionName").expect("version"),
        ["1.2.3"]
    );
    assert_eq!(
        axml::integer_attribute(&written, "manifest", "versionCode").expect("code"),
        Some(1_002_003)
    );
    assert_eq!(
        axml::attribute_values(&written, "package", "name").expect("query"),
        ["com.discord"]
    );
    assert_eq!(
        axml::attribute_values(&written, "activity", "name").expect("activity"),
        ["app.astral.android.LinkActivity"]
    );
    assert_eq!(
        axml::attribute_values(&written, "data", "scheme").expect("scheme"),
        ["astral"]
    );

    if let Ok(path) = std::env::var("ASTRAL_MODULE_MANIFEST_OUT") {
        std::fs::write(path, &written).expect("write");
    }
}

#[test]
fn version_codes_rise_with_every_release() {
    let codes: Vec<u32> = ["0.9.12", "0.50.0", "0.50.1", "0.51.0", "1.0.0"]
        .iter()
        .map(|version| version_code(version).expect(version))
        .collect();
    assert!(codes.is_sorted_by(|earlier, later| earlier < later));
    assert!(codes[0] > 1);
    assert!(version_code("0.50").is_err());
    assert!(version_code("0.1000.0").is_err());
}
