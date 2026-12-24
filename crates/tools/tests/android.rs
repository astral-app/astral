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
