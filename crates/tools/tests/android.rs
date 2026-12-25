#[test]
fn recognises_config_splits_by_name() {
    use astral_tools::android::is_config_split;
    assert!(is_config_split("config.arm64_v8a.apk"));
    assert!(!is_config_split("base.apk"));
}

#[test]
fn releases_refuse_an_apk_signed_with_another_key() {
    let work = crate::support::temporary("android-verify");
    let apk = work.0.join("astral-module.apk");
    crate::support::write_zip(&apk, &[("classes.dex", vec![7; 64])]);
    let key = astral_tools::apk_signing::debug_key_in(&work.0).expect("key");
    let signed = astral_tools::apk_signing::sign_v2(&std::fs::read(&apk).expect("apk"), &key)
        .expect("signed");
    std::fs::write(&apk, signed).expect("write");
    let refusal = astral_tools::android::verify_release(&[apk.display().to_string()]).unwrap_err();
    assert!(
        refusal.contains("not signed by astral's release key"),
        "{refusal}"
    );
}

const PIN: &str = "channel = \"alpha\"\nversion = 361203\n";

fn pinned_after(channel: &str, version: i64, supported: bool) -> Option<String> {
    let scan =
        format!("channel = \"{channel}\"\nversionCode = {version}\nsupported = {supported}\n");
    astral_tools::android::pin_after_scan(PIN, &scan).expect("pin")
}

#[test]
fn releases_stay_on_the_last_discord_build_that_passed_the_scan() {
    assert_eq!(pinned_after("alpha", 361_204, false), None);
    assert_eq!(pinned_after("alpha", 361_202, true), None);
    assert_eq!(pinned_after("beta", 370_000, true), None);
    assert_eq!(
        pinned_after("alpha", 361_205, true).as_deref(),
        Some("channel = \"alpha\"\nversion = 361205\n")
    );
}

#[test]
fn the_pinned_channel_names_the_recorded_build() {
    let pinned = astral_tools::android::version_code("pinned").expect("pinned build");
    assert!(pinned >= 361_203, "{pinned}");
}
