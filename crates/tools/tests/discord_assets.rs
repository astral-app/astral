use std::io::Write;

use astral_tools::discord_assets::{Kind, asset_name, lottie_json};

#[test]
fn assets_keep_the_names_discord_gives_them() {
    let rives = "Payload/Discord.app/assets/_discord_common/js/packages/design/components/Rive/native/generated/rives";

    assert_eq!(
        asset_name(&format!("{rives}/CheckpointCharacter.riv")),
        Some((Kind::Rive, "rive_checkpoint_character".into()))
    );
    assert_eq!(
        asset_name(
            "Payload/Discord.app/assets/design/components/LottieIcon/native/generated/lotties/MessagesTab.lottie"
        ),
        Some((Kind::Lottie, "MessagesTab".into()))
    );
    assert_eq!(
        asset_name(
            "Payload/Discord.app/assets/modules/conjure/home/images/conjure-home-trivia.svg"
        ),
        Some((Kind::Svg, "conjure_home_trivia".into()))
    );
    assert_eq!(
        asset_name("res/raw/message1.mp3"),
        Some((Kind::Sound, "message1".into()))
    );
    assert_eq!(asset_name("Payload/Discord.app/Info.plist"), None);
}

#[test]
fn dot_lottie_yields_its_first_animation() {
    let mut buffer = std::io::Cursor::new(Vec::new());
    let mut archive = zip::ZipWriter::new(&mut buffer);
    let options = zip::write::SimpleFileOptions::default();
    archive.start_file("manifest.json", options).unwrap();
    archive.write_all(b"{}").unwrap();
    archive
        .start_file("animations/animation_1.json", options)
        .unwrap();
    archive.write_all(b"{\"v\":\"5\"}").unwrap();
    archive.finish().unwrap();

    assert_eq!(lottie_json(buffer.get_ref()).unwrap(), b"{\"v\":\"5\"}");
}

#[test]
fn flattened_android_names_match_the_ios_asset() {
    let mut assets = astral_tools::discord_assets::Assets::new();
    assets.insert((Kind::Rive, "rive_checkpoint_character".into()), Vec::new());
    assets.insert((Kind::Svg, "conjure_home_trivia".into()), Vec::new());

    assert!(astral_tools::discord_assets::already_known(
        &assets,
        Kind::Rive,
        "rive__discord_common_js_packages_design_components_rive_native_generated_rives_checkpointcharacter"
    ));
    assert!(astral_tools::discord_assets::already_known(
        &assets,
        Kind::Svg,
        "modules_conjure_home_images_conjurehometrivia"
    ));
    assert!(!astral_tools::discord_assets::already_known(
        &assets,
        Kind::Svg,
        "img_bungie_dark"
    ));
}
