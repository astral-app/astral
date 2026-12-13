use astral_core::support::translations::{choose, locales, tr, tr_with};

fn keys_of(locale: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../base/i18n/{locale}.toml"));
    let table: toml::Table = std::fs::read_to_string(path)
        .expect("locale file")
        .parse()
        .expect("locale toml");

    table.keys().cloned().collect()
}

#[test]
fn every_locale_uses_only_english_keys() {
    let english = keys_of("en-US");

    for locale in locales() {
        for key in keys_of(&locale) {
            assert!(
                english.contains(&key),
                "{locale} has {key}, which en-US lacks"
            );
        }
    }
}

#[test]
fn picks_the_preferred_locale_falls_back_to_english_and_offers_a_pseudo_locale() {
    assert_eq!(choose(&["de-AT".to_owned()]), Some("de"));
    assert_eq!(tr("ASTRAL_SETTINGS"), "Einstellungen");
    assert_eq!(tr("ASTRAL_NOT_A_KEY"), "ASTRAL_NOT_A_KEY");
    assert_eq!(choose(&["xx".to_owned()]), Some("en-US"));
    assert_eq!(
        tr_with("ASTRAL_FILTER_ALL", &[("count", "3".to_owned())]),
        "All 3"
    );
    assert_eq!(choose(&["en-XA".to_owned()]), Some("en-XA"));
    assert_eq!(tr("ASTRAL_SETTINGS"), "[Séttíñgs~~~~]");
    assert_eq!(
        tr_with("ASTRAL_FILTER_ALL", &[("count", "3".to_owned())]),
        "[Åll 3~~]"
    );
    assert_eq!(choose(&["en-US".to_owned()]), Some("en-US"));
}

#[test]
fn a_saved_locale_override_comes_back_until_it_is_cleared() {
    use astral_core::support::pseudo_locale::{
        clear_locale_override, restore_locale_override, save_locale_override, with_locale_override,
    };

    let state = std::env::temp_dir().join(format!("astral-locale-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();

    save_locale_override(&state, "en-XA").unwrap();
    assert_eq!(restore_locale_override(&state).as_deref(), Some("en-XA"));
    assert_eq!(with_locale_override(&["de".to_owned()]), ["en-XA", "de"]);

    clear_locale_override(&state).unwrap();
    assert_eq!(restore_locale_override(&state), None);
    assert_eq!(with_locale_override(&["de".to_owned()]), ["de"]);
    let _ = std::fs::remove_dir_all(state);
}

#[test]
fn every_machine_translation_awaiting_review_exists_in_its_locale() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../base/i18n/review.toml");
    let review: toml::Table = std::fs::read_to_string(path)
        .expect("review list")
        .parse()
        .expect("review toml");

    for (locale, keys) in review {
        let present = keys_of(&locale);

        for key in keys.as_array().expect("key list") {
            let key = key.as_str().expect("key");
            assert!(
                present.iter().any(|existing| existing == key),
                "{locale} lists {key} for review but lacks it"
            );
        }
    }
}
