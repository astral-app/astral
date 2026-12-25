use astral_core::plugins::listing_texts::{Update, description, name, offered, parse, searchable};
use astral_core::support::crypto::{hex, sha256};
use astral_core::support::translations::choose;
use serde_json::{Value, json};

const GERMAN: &[u8] = b"[\"a.one\"]\nname = \"Eins\"\ndescription = \"Der  erste\\nZusatz\"\n\n[\"a.two\"]\ndescription = \"Fremd\"\n";

fn catalog(ids: &[&str], contents: &[u8]) -> Value {
    let entries: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();

    json!({
        "astral": { "languages": { "de": hex(&sha256(contents)) } },
        "plugins": entries,
    })
}

#[test]
fn a_file_counts_only_with_the_digest_the_signed_index_gives() {
    let digest = hex(&sha256(GERMAN));
    let texts = parse(GERMAN, &digest).unwrap();

    assert_eq!(texts["a.one"].name, "Eins");
    assert_eq!(texts["a.one"].description, "Der erste Zusatz");
    assert!(parse(b"[\"a.one\"]\nname = \"Falsch\"\n", &digest).is_none());
}

#[test]
fn a_related_language_is_offered_and_english_needs_no_file() {
    let catalog = json!({ "astral": { "languages": { "es-ES": "aa", "../de": "bb" } } });

    assert_eq!(
        offered(&catalog, "es-419"),
        Some(("languages/es-ES.toml".to_owned(), "aa".to_owned()))
    );
    assert_eq!(offered(&catalog, "en-US"), None);
    assert_eq!(offered(&catalog, "fr"), None);
    assert_eq!(offered(&catalog, "de"), None);
}

#[test]
fn addons_show_their_translated_texts_and_a_source_names_only_its_own() {
    let state = std::env::temp_dir().join(format!("astral-listing-texts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    choose(&["de".to_owned()]);

    let one = json!({ "id": "a.one", "name": "One", "description": "The first addon" });
    let two = json!({ "id": "a.two", "name": "Two", "description": "The second addon" });
    let mut update = Update::begin(&state);
    update.add(
        "official",
        &catalog(&["a.one"], GERMAN),
        &["plugins"],
        |file| {
            assert_eq!(file, "languages/de.toml");
            Ok(GERMAN.to_vec())
        },
    );
    let theirs = b"[\"a.one\"]\nname = \"Gekapert\"\n";
    update.add(
        "theirs",
        &catalog(&["a.one", "a.three"], theirs),
        &["plugins"],
        |_| Ok(theirs.to_vec()),
    );
    update.finish();

    assert_eq!(name(&one), "Eins");
    assert_eq!(description(&one), "Der erste Zusatz");
    assert_eq!(searchable(&one), "Der erste Zusatz The first addon One");
    assert_eq!(name(&two), "Two");
    assert_eq!(description(&two), "The second addon");

    let mut unchanged = Update::begin(&state);
    unchanged.add(
        "official",
        &catalog(&["a.one"], GERMAN),
        &["plugins"],
        |_| panic!("an unchanged file is not downloaded again"),
    );
    unchanged.finish();
    assert_eq!(name(&one), "Eins");

    let mut offline = Update::begin(&state);
    offline.add(
        "official",
        &catalog(&["a.one"], b"changed"),
        &["plugins"],
        |_| Err("request failed".to_owned()),
    );
    offline.finish();
    assert_eq!(name(&one), "Eins");

    choose(&["en-US".to_owned()]);
    let _ = std::fs::remove_dir_all(&state);
}
