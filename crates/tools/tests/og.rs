use astral_tools::og::{catalog_cards, shortened, spec, studio_card};
use astral_tools::og_pictures::{theme_svg, tile_svg, tint_of};

#[test]
fn long_descriptions_stop_at_a_word() {
    assert_eq!(shortened("Short one.", 20), "Short one.");
    assert_eq!(
        shortened("Keeps deleted and edited messages around", 20),
        "Keeps deleted and\u{2026}"
    );
}

#[test]
fn every_catalog_addon_gets_a_card() {
    let catalog: toml::Table = r#"
        [[plugins]]
        id = "astral.logger"
        name = "Logger"
        description = "Keeps messages."

        [[plugins.authors]]
        name = "adrian"
        id = "1"

        [[themes]]
        id = "astral.midnight"
        name = "Midnight"
        description = "Dark."

        [[bundles]]
        id = "campfire"
        name = "Campfire"
        base = "bundles/campfire/"
    "#
    .parse()
    .expect("catalog");

    let cards = catalog_cards(&catalog);

    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0].file, "astral.logger.png");
    assert_eq!(cards[0].footer, "Plugin  \u{b7}  by adrian");
    assert_eq!(cards[1].footer, "Theme");
    assert_eq!(
        cards[2].footer,
        "Bundle  \u{b7}  theme, font pack, sound pack"
    );
}

#[test]
fn cards_are_link_preview_sized() {
    let card = spec(&studio_card());

    assert_eq!(card["width"], 600.0);
    assert_eq!(card["height"], 315.0);
    assert_eq!(card["children"][2]["text"], "addon studio");
}

#[test]
fn tiles_and_theme_previews_can_be_drawn() {
    let entry: toml::Value = toml::from_str("icon = \"LanguageIcon\"").expect("entry");
    let plugin = tile_svg("plugins", "astral.translate", &entry);
    assert!(plugin.contains(tint_of("astral.translate")));
    assert!(plugin.contains("data:image/png;base64,"));
    assert!(astral_graphics::svg::png(plugin.as_bytes(), 192, 192).is_some());

    let theme = theme_svg(&serde_json::json!({
        "accent": "#F97316",
        "gradient": ["#2A120B", "#1A0C08"],
        "swatches": ["#F97316", "#FFF4E6", "#FFE8D1"],
    }));
    assert!(theme.contains("#2A120B"));
    assert!(astral_graphics::svg::png(theme.as_bytes(), 1200, 420).is_some());
}
