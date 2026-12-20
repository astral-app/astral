use astral_core::plugins::backup_signature::{Checked, check, sign, signing_key};

fn body() -> &'static str {
    "format = 1\nastral = \"0.32.0\"\n\n[plugins.\"astral.example\"]\nenabled = true\n"
}

#[test]
fn a_signed_backup_checks_out_and_keeps_its_body() {
    let state = crate::support::work("backup-signed");
    let key = signing_key(&state).unwrap();
    let signed = sign(body(), &key).unwrap();

    assert!(signed.starts_with(body().trim_end()));
    assert!(matches!(check(&signed), Checked::Signed { .. }));
    assert_eq!(signing_key(&state).unwrap(), key);
    let parsed = astral_core::support::toml_json::parse(&signed).unwrap();
    assert_eq!(parsed["plugins"]["astral.example"]["enabled"], true);
}

#[test]
fn an_edited_backup_is_caught_and_an_unsigned_one_is_flagged() {
    let state = crate::support::work("backup-edited");
    let key = signing_key(&state).unwrap();
    let signed = sign(body(), &key).unwrap();
    let edited = signed.replace("enabled = true", "enabled = false");

    assert_eq!(check(&edited), Checked::Changed);
    assert_eq!(check(body()), Checked::Unsigned);
    assert_eq!(
        check(&signed.replace("value = \"", "value = \"AAAA")),
        Checked::Changed
    );
}
