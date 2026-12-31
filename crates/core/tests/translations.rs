use astral_core::support::locale_format::plural_category;
use astral_core::support::translations::{choose, locales, tr, tr_with};

const PLURAL: &str = "{count, plural,";
const HIGHEST_COUNT_CHECKED: u32 = 200;
const SAME_NOUN_FOR_EVERY_COUNT: [&str; 3] = ["hu", "tr", "vi"];

const NEVER_ONE: [&str; 4] = [
    "ASTRAL_CAUSE_OFFER",
    "ASTRAL_LAUNCH_RECOVERY",
    "ASTRAL_LAUNCH_ROLLED_BACK",
    "ASTRAL_PLUGIN_PART_TURNED_OFF_DETAIL",
];

fn keys_of(locale: &str) -> Vec<String> {
    messages_of(locale).keys().cloned().collect()
}

fn messages_of(locale: &str) -> toml::Table {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../base/i18n/{locale}.toml"));

    std::fs::read_to_string(path)
        .expect("locale file")
        .parse()
        .expect("locale toml")
}

fn counts_a_noun(text: &str) -> bool {
    text.split("{count} ")
        .skip(1)
        .any(|rest| rest.starts_with(char::is_alphabetic) && !rest.starts_with("more"))
}

fn categories(locale: &str) -> impl Iterator<Item = &'static str> {
    (0..=HIGHEST_COUNT_CHECKED).map(move |count| plural_category(locale, f64::from(count)))
}

fn lacks_a_form(locale: &str, text: &str) -> Option<&'static str> {
    categories(locale).find(|category| {
        let selector = if *category == "many" {
            "other"
        } else {
            category
        };

        !text.contains(&format!(" {selector} {{"))
    })
}

fn grammar_problem(locale: &str, key: &str, text: &str) -> Option<String> {
    if text.contains(PLURAL) {
        return lacks_a_form(locale, text).map(|category| format!("has no \"{category}\" form"));
    }

    let invariant = SAME_NOUN_FOR_EVERY_COUNT.contains(&locale)
        || NEVER_ONE.contains(&key)
        || categories(locale).all(|category| category == "other");

    (!invariant && counts_a_noun(text)).then(|| "needs plural forms".to_owned())
}

#[test]
fn every_counted_noun_has_the_forms_its_language_needs() {
    let mut problems = Vec::new();

    for locale in locales() {
        for (key, text) in messages_of(&locale) {
            if let Some(problem) = grammar_problem(&locale, &key, text.as_str().expect("text")) {
                problems.push(format!("{locale} {key} {problem}"));
            }
        }
    }

    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn update_counts_use_the_form_of_the_chosen_language() {
    let shown = |locale: &str, count: u32| {
        choose(&[locale.to_owned()]);
        tr_with("ASTRAL_UPDATE_COUNT", &[("count", count.to_string())])
    };

    assert_eq!(shown("fr", 3), "3 mises à jour disponibles");
    assert_eq!(shown("ru", 1), "Доступно 1 обновление");
    assert_eq!(shown("ru", 3), "Доступно 3 обновления");
    assert_eq!(shown("ru", 5), "Доступно 5 обновлений");
    assert_eq!(shown("ru", 21), "Доступно 21 обновление");
    assert_eq!(shown("cs", 5), "Je dostupných 5 aktualizací");
    assert_eq!(shown("en-US", 1), "1 Update Available");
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
