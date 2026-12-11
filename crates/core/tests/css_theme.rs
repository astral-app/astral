use astral_core::plugins::css_theme::{as_unbound_theme, colours, is_css, remote_imports};

const THEME: &str = r#"/**
 * @name Midnight Teal
 * @description Dark teal everywhere
 * @author someone
 */
@import url("https://example.com/base.css");

:root {
	--accent-hue: 174;
	--accent: hsl(var(--accent-hue) 72% 40%);
	--background-primary: #0b2a2a;
	--background-secondary: rgb(6 24 24);
	--text-normal: rgba(204, 251, 241, 0.5);
	--brand-500: var(--accent);
	--interactive-normal: var(--missing, #abc);
	--font-primary: "gg sans";
	/* --header-primary: #ff0000; */
}

.theme-dark {
	--background-primary: #061818 !important;
}
"#;

#[test]
fn custom_properties_resolve_to_discord_tokens() {
    let found = colours(THEME);

    assert_eq!(found["BACKGROUND_PRIMARY"], "#061818");
    assert_eq!(found["BACKGROUND_SECONDARY"], "#061818");
    assert_eq!(found["TEXT_NORMAL"], "#CCFBF180");
    assert_eq!(found["BRAND_500"], "#1DAFA1");
    assert_eq!(found["INTERACTIVE_NORMAL"], "#AABBCC");
    assert!(!found.contains_key("FONT_PRIMARY"));
    assert!(!found.contains_key("HEADER_PRIMARY"));
}

#[test]
fn the_header_names_the_theme() {
    let theme = as_unbound_theme(THEME);

    assert_eq!(theme["name"], "Midnight Teal");
    assert_eq!(theme["description"], "Dark teal everywhere");
    assert_eq!(theme["format"], "css");
    assert_eq!(theme["semantic"]["BACKGROUND_PRIMARY"], "#061818");
}

#[test]
fn json_is_not_css_and_imports_are_counted() {
    assert!(!is_css("  {\"name\": \"x\"}"));
    assert!(is_css(THEME));
    assert_eq!(remote_imports(THEME), 1);
}
