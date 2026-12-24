use astral_core::plugins::css_theme::{as_unbound_theme, colours, is_css, remote_imports};
use serde_json::json;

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

#[test]
fn a_file_with_both_sets_keeps_each_for_its_appearance() {
    let theme = as_unbound_theme(
        ".theme-dark{--background-primary:#111111;--text-normal:var(--ink);--ink:#eeeeee}
         .theme-light{--background-primary:#ffffff;--ink:#222222}
         :root{--brand-500:#5865f2;--text-normal:var(--ink)}",
    );
    let tokens = &theme["semantic"];

    assert_eq!(tokens["BACKGROUND_PRIMARY"], json!(["#111111", "#FFFFFF"]));
    assert_eq!(tokens["TEXT_NORMAL"], json!(["#EEEEEE", "#222222"]));
    assert_eq!(tokens["BRAND_500"], "#5865F2");
    assert_eq!(theme["raw"]["BACKGROUND_PRIMARY"], "#111111");
}

#[test]
fn a_light_set_over_shared_defaults_leaves_the_dark_colours_alone() {
    let theme = as_unbound_theme(
        ":root{--background-primary:#111111}
         @media (prefers-color-scheme: light){:root{--background-primary:#ffffff}}
         html:not(.theme-dark){--text-normal:#000000}",
    );

    assert_eq!(
        theme["semantic"]["BACKGROUND_PRIMARY"],
        json!(["#111111", "#FFFFFF"])
    );
    assert_eq!(theme["semantic"]["TEXT_NORMAL"], json!([null, "#000000"]));
}

#[test]
fn midnight_only_fills_what_the_dark_set_lacks() {
    let theme = as_unbound_theme(
        ".theme-dark{--background-primary:#111111}
         .theme-midnight{--background-primary:#000000;--header-primary:#fefefe}
         .theme-light{--background-primary:#ffffff}",
    );

    assert_eq!(
        theme["semantic"]["BACKGROUND_PRIMARY"],
        json!(["#111111", "#FFFFFF"])
    );
    assert_eq!(
        theme["semantic"]["HEADER_PRIMARY"],
        json!(["#FEFEFE", null])
    );
}

#[test]
fn selectors_without_a_light_set_colour_every_appearance() {
    let shared = as_unbound_theme(
        ".theme-dark, .theme-light{--background-primary:#111111} .app{--text-normal:#eeeeee}",
    );
    let only_light = as_unbound_theme(".theme-light{--background-primary:#ffffff}");

    assert_eq!(shared["semantic"]["BACKGROUND_PRIMARY"], "#111111");
    assert_eq!(shared["semantic"]["TEXT_NORMAL"], "#EEEEEE");
    assert_eq!(only_light["semantic"]["BACKGROUND_PRIMARY"], "#FFFFFF");
}

#[test]
fn a_fallback_inside_a_larger_colour_is_used() {
    let found = colours(
        ":root{--background-primary:hsl(var(--hue, 220) 50% 50%);
         --background-secondary:hsl(var(--hue, var(--other, 220)) 50% 50%);
         --brand-500:var(--missing, rgb(88 101 242));
         --text-normal:hsl(var(--missing) 50% 50%)}",
    );

    assert_eq!(found["BACKGROUND_PRIMARY"], "#406ABF");
    assert_eq!(found["BACKGROUND_SECONDARY"], "#406ABF");
    assert_eq!(found["BRAND_500"], "#5865F2");
    assert!(!found.contains_key("TEXT_NORMAL"));
}

#[test]
fn variables_that_multiply_give_up_at_once() {
    let mut css = String::from(":root{--background-primary:var(--v0);--v8:;--w8:#fff;");

    for level in 0..8 {
        let next = level + 1;
        let repeated = |name: &str| format!("var(--{name}{next}) ").repeat(20);
        css.push_str(&format!(
            "--v{level}:{};--w{level}:{};",
            repeated("v"),
            repeated("w")
        ));
    }

    css.push_str("--text-normal:#010203}");
    let started = std::time::Instant::now();
    let found = colours(&css);

    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(found["TEXT_NORMAL"], "#010203");
    assert!(!found.contains_key("BACKGROUND_PRIMARY"));
}
