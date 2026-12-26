use std::collections::BTreeMap;

use astral_addon_rules::bundle::{part_of, problems};

const MANIFEST: &str = "id = \"campfire\"\nname = \"Campfire\"\n";
const THEME: &str = "id = \"campfire\"\nname = \"Campfire\"\n[colors]\n";

fn checked(files: &[(&str, &str)]) -> Vec<String> {
    let texts: BTreeMap<&str, &str> = files.iter().copied().collect();
    let names: Vec<&str> = texts.keys().copied().collect();

    problems("campfire", &names, &|path| {
        texts.get(path).map(|text| (*text).to_owned())
    })
}

#[test]
fn any_mix_of_parts_passes() {
    assert_eq!(
        checked(&[("manifest.toml", MANIFEST), ("theme.toml", THEME)]),
        Vec::<String>::new()
    );
    assert_eq!(
        checked(&[
            ("manifest.toml", MANIFEST),
            ("icon-pack/manifest.toml", MANIFEST),
            ("icon-pack/icons/ic_mana_bell@3x.png", ""),
            ("emoji-pack/manifest.toml", MANIFEST),
            ("emoji-pack/animated/1f600.webp", ""),
            ("sound-pack/manifest.toml", MANIFEST),
            ("sound-pack/sounds/mute.m4a", ""),
            ("shader/manifest.toml", MANIFEST),
            ("shader/shader.wgsl", ""),
        ]),
        Vec::<String>::new()
    );
}

#[test]
fn code_is_refused_wherever_it_sits() {
    for file in [
        "main.lua",
        "sound-pack/main.lua",
        "shader/main.lua",
        "sound-pack/shader.wgsl",
        "sound-pack/sounds/mute.lua",
        "icon-pack/icons/nested/ic_mana_bell.png",
        "plugin/manifest.toml",
        "second/theme.toml",
    ] {
        let found = checked(&[
            ("manifest.toml", MANIFEST),
            ("theme.toml", THEME),
            (file, ""),
        ]);
        assert_eq!(found.len(), 1, "{file}: {found:?}");
        assert!(part_of(file).is_none());
    }

    let plugin = format!("{MANIFEST}main = \"main.lua\"\n");
    assert_eq!(
        checked(&[("manifest.toml", &plugin), ("theme.toml", THEME)]).len(),
        1
    );
}

#[test]
fn ids_of_the_users_own_themes_are_refused() {
    let own = |text: &str| text.replace("campfire", "custom-glow");
    let (manifest, theme) = (own(MANIFEST), own(THEME));
    let found = problems("custom-glow", &["manifest.toml", "theme.toml"], &|path| {
        Some(match path {
            "theme.toml" => theme.clone(),
            _ => manifest.clone(),
        })
    });
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn parts_carry_the_bundles_id_and_an_empty_bundle_is_refused() {
    let other = THEME.replace("campfire", "ember");
    assert_eq!(
        checked(&[("manifest.toml", MANIFEST), ("theme.toml", &other)]).len(),
        1
    );
    assert_eq!(checked(&[("manifest.toml", MANIFEST)]).len(), 1);
    assert_eq!(
        checked(&[
            ("manifest.toml", MANIFEST),
            ("sound-pack/sounds/mute.m4a", "")
        ])
        .len(),
        1
    );
}
