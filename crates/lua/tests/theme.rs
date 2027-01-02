use astral_lua::host::theme::{drawn_scheme, hex_color, resolve, scheme_of};

fn colors(file: &str) -> toml::Table {
    let path = format!(
        "{}/../../docs/themes/palettes/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut parsed: toml::Table =
        toml::from_str(&std::fs::read_to_string(path).expect("palette")).expect("palette toml");

    match parsed.remove("colors") {
        Some(toml::Value::Table(colors)) => colors,
        _ => panic!("palette has no colors"),
    }
}

fn hex_of(file: &str, name: &str) -> u32 {
    hex_color(colors(file)[name].as_str().expect("hex")).expect("colour")
}

#[test]
fn tokens_resolve_through_the_raw_palette_per_scheme() {
    let (raw, semantic) = (colors("discord-raw.toml"), colors("discord-semantic.toml"));
    let dark = resolve(&raw, &semantic, "dark");
    let light = resolve(&raw, &semantic, "light");

    assert_eq!(
        dark["BACKGROUND_BASE_LOWEST"],
        hex_of("discord-raw.toml", "NEUTRAL_92")
    );
    assert_eq!(
        light["BACKGROUND_BASE_LOWEST"],
        hex_of("discord-raw.toml", "NEUTRAL_4")
    );
    assert_eq!(dark["ANDROID_NAVIGATION_SCRIM_BACKGROUND"] >> 24, 0x80);
    assert!(dark.len() > 400);
}

#[test]
fn hex_colours_become_argb() {
    assert_eq!(hex_color("#313338"), Some(0xFF31_3338));
    assert_eq!(hex_color("#31333880"), Some(0x8031_3338));
    assert_eq!(hex_color("#xyz"), None);
}

#[test]
fn discord_setting_wins_over_the_system_appearance() {
    assert_eq!(scheme_of(Some(3), "light"), "ash");
    assert_eq!(scheme_of(Some(4), "light"), "onyx");
    assert_eq!(scheme_of(Some(2), "dark"), "light");
    assert_eq!(scheme_of(None, "light"), "light");
    assert_eq!(scheme_of(Some(0), "dark"), "dark");
}

#[test]
fn nested_varints_read_by_path() {
    let proto = [0x6a, 0x04, 0x08, 0x03, 0x10, 0x01];

    assert_eq!(
        astral_discord::protobuf::varint_at_path(&proto, &[13, 1]),
        Some(3)
    );
    assert_eq!(
        astral_discord::protobuf::varint_at_path(&proto, &[13, 2]),
        Some(1)
    );
    assert_eq!(
        astral_discord::protobuf::varint_at_path(&proto, &[12, 1]),
        None
    );
}

#[test]
fn an_element_drawn_dark_over_a_light_setting_gets_dark_colors() {
    let (dark, light) = (Some(0xFF11_1214), Some(0xFFFB_FBFB));
    assert_eq!(drawn_scheme("light", dark), "dark");
    assert_eq!(drawn_scheme("light", light), "light");
    assert_eq!(drawn_scheme("onyx", dark), "onyx");
    assert_eq!(drawn_scheme("ash", light), "light");
    assert_eq!(drawn_scheme("light", None), "light");
}
