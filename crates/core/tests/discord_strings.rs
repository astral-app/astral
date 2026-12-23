use std::collections::BTreeSet;
use std::io::{Cursor, Write};
use std::path::PathBuf;

use astral_core::discord::strings::{
    Source, android_resource, ending, lookup, missing_from_archive, set_source, shared_id, shown,
};
use astral_core::discord::xxh64;
use zip::write::SimpleFileOptions;

const ANDROID_APK: &str = "Developer/astral-work/discord-android-alpha/base.apk";

#[test]
#[ignore = "reads a Discord APK from the developer's machine"]
fn archive_strings_resolve_in_the_users_locale_with_english_fallback() {
    let apk = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(ANDROID_APK);
    set_source(Source::Archive(apk));

    let german = lookup(&["de-AT".to_owned()], "CROP").expect("German string");
    let english = lookup(&["en-US".to_owned()], "CROP").expect("English fallback");

    assert_ne!(german, english);
    assert_eq!(lookup(&["de".to_owned()], "ASTRAL_NOT_A_DISCORD_KEY"), None);
    assert_eq!(shown(&["en-US".to_owned()], "FORM_LABEL_REASON_BAN"), None);
    assert_eq!(
        shown(&["de".to_owned()], "FORM_LABEL_REASON_BAN").as_deref(),
        Some("Begründung für Ban")
    );
}

#[test]
fn hashes_match_the_xxh64_reference() {
    assert_eq!(xxh64::hash(b""), 0xef46_db37_51d8_e999);
    assert_eq!(xxh64::hash(b"a"), 0xd24e_c4f1_a98c_6e5b);
    assert_eq!(
        xxh64::hash(b"BADGE_DIRECTORY_CTA_GET_NITRO_WITH_LONG_NAME"),
        0x577f_0845_b695_37d9
    );
}

pub fn german_archive() -> Vec<u8> {
    let path = "a/Messages/de.jsona";
    let messages = serde_json::json!({
        shared_id("QUESTS"): ["Aufgaben"],
        shared_id("BALANCE"): [[1, "balance"], " Kugeln"],
        shared_id("COUNT"): ["Orbs ", [1, "count"], "x"],
    });
    let entries = [
        (
            "assets/data/zstd-dict-1.zdict".to_owned(),
            "astral".to_owned(),
        ),
        (
            "assets/data/rn-strings.json".to_owned(),
            serde_json::json!({"locales": {"de": [path], "en-GB": [path]}}).to_string(),
        ),
        (android_resource(path), messages.to_string()),
    ];
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

    for (name, contents) in entries {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(contents.as_bytes()).unwrap();
    }

    writer.finish().unwrap().into_inner()
}

#[test]
fn an_archive_reports_the_keys_it_no_longer_has() {
    let mut archive = zip::ZipArchive::new(Cursor::new(german_archive())).unwrap();
    let wanted = BTreeSet::from(["QUESTS".to_owned(), "GONE".to_owned()]);

    assert_eq!(
        missing_from_archive(&mut archive, &wanted),
        Ok(vec!["GONE".to_owned()])
    );
}

#[test]
fn an_ending_follows_the_last_placeholder_unless_it_is_too_short_to_tell_apart() {
    assert_eq!(ending("Reason for Ban"), Some("Reason for Ban"));
    assert_eq!(ending("{balance}\u{a0}Orbs"), Some("\u{a0}Orbs"));
    assert_eq!(ending("Orbs {balance}개"), None);
}
