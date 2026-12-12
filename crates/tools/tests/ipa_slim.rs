use crate::support;

use astral_tools::ipa_slim;
use plist::Value;

use support::{plist, read_zip, temporary, write_zip};

const APP: &str = "Payload/Discord.app/";

fn entry(path: &str) -> String {
    format!("{APP}{path}")
}

fn fonts(names: &[&str]) -> Value {
    Value::Array(
        names
            .iter()
            .map(|name| Value::String((*name).into()))
            .collect(),
    )
}

#[test]
fn a_slim_ipa_keeps_only_what_phoenix_loads() {
    let directory = temporary("ipa-slim");
    let ipa = directory.0.join("discord.ipa");
    let info = plist(&[
        ("CFBundleExecutable", Value::String("Discord".into())),
        (
            "UIAppFonts",
            fonts(&["ggsans-400-normal.ttf", "ggmono-400-normal.ttf"]),
        ),
    ]);
    let entries = [
        (entry("Info.plist"), info),
        (
            entry("Discord"),
            b"binary names checkpoint_intro here".to_vec(),
        ),
        (entry("main.jsbundle"), b"js".to_vec()),
        (entry("metro_deflated_assets.pack"), b"pack".to_vec()),
        (entry("ggsans-400-normal.ttf"), b"font".to_vec()),
        (entry("ggmono-400-normal.ttf"), b"font".to_vec()),
        (
            entry("Frameworks/PhoenixFatClient.framework/rn_shared_images.txt"),
            b"icon\tassets/images/icon\t2,3\n".to_vec(),
        ),
        (
            entry("Frameworks/PhoenixFatClient.framework/PhoenixFatClient"),
            b"phoenix loads CheckpointCharacter".to_vec(),
        ),
        (entry("assets/images/icon@2x.png"), b"png".to_vec()),
        (
            entry("assets/images/checkpoint_intro@3x.webp"),
            b"webp".to_vec(),
        ),
        (
            entry("assets/rives/CheckpointCharacter.riv"),
            b"riv".to_vec(),
        ),
        (
            entry("assets/images/welcome-bg@3x.webp"),
            b"unused".to_vec(),
        ),
    ];
    let borrowed: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(&ipa, &borrowed);

    let slimmed = ipa_slim::slim(&ipa).expect("slim");

    let kept = read_zip(&ipa);
    assert_eq!(slimmed.dropped, 4);
    for gone in [
        "main.jsbundle",
        "metro_deflated_assets.pack",
        "ggmono-400-normal.ttf",
        "assets/images/welcome-bg@3x.webp",
    ] {
        assert!(!kept.contains_key(&entry(gone)), "{gone} stayed");
    }
    for stays in [
        "ggsans-400-normal.ttf",
        "assets/images/icon@2x.png",
        "assets/images/checkpoint_intro@3x.webp",
        "assets/rives/CheckpointCharacter.riv",
    ] {
        assert!(kept.contains_key(&entry(stays)), "{stays} was dropped");
    }
    let info =
        plist::Value::from_reader(std::io::Cursor::new(&kept[&entry("Info.plist")])).expect("info");
    assert_eq!(
        info.as_dictionary().and_then(|info| info.get("UIAppFonts")),
        Some(&fonts(&["ggsans-400-normal.ttf"]))
    );
}
