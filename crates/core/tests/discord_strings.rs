use std::path::PathBuf;

use astral_core::discord::strings::{Source, lookup, set_source};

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
}
