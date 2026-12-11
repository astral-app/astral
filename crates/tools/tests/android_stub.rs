use astral_tools::android_module::manifest;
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
        axml::attribute_values(&written, "package", "name").expect("query"),
        ["com.discord"]
    );
}
