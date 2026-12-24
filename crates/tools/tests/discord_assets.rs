use std::io::Write;

use astral_tools::discord_assets::{
    Assets, Kind, already_known, asset_name, keep_sounds, lottie_json,
};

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
    let mut assets = Assets::new();
    assets.insert((Kind::Rive, "rive_checkpoint_character".into()), Vec::new());
    assets.insert((Kind::Svg, "conjure_home_trivia".into()), Vec::new());

    assert!(already_known(
        &assets,
        Kind::Rive,
        "rive__discord_common_js_packages_design_components_rive_native_generated_rives_checkpointcharacter"
    ));
    assert!(already_known(
        &assets,
        Kind::Svg,
        "modules_conjure_home_images_conjurehometrivia"
    ));
    assert!(!already_known(&assets, Kind::Svg, "img_bungie_dark"));
}

#[test]
fn sounds_match_by_their_whole_name_and_stay_when_a_build_drops_them() {
    let folder = std::env::temp_dir().join(format!("astral-sounds-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["mute", "user_join"] {
        std::fs::write(folder.join(format!("{name}.mp3")), b"old").unwrap();
    }
    let mut assets = Assets::new();
    assets.insert((Kind::Sound, "mute".into()), b"new".to_vec());

    assert!(!already_known(&assets, Kind::Sound, "unmute"));
    assert_eq!(keep_sounds(&mut assets, &folder), ["user_join"]);
    assert_eq!(assets[&(Kind::Sound, "mute".into())], b"new");
    assert_eq!(assets[&(Kind::Sound, "user_join".into())], b"old");
    std::fs::remove_dir_all(&folder).unwrap();
}
