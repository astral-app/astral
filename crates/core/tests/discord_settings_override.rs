use astral_core::discord::settings_override;
use astral_core::lua::host::install::{decode_base64, encode_base64};
use serde_json::json;

#[test]
fn overrides_apply_to_incoming_settings_and_record_the_original() {
    let original = encode_base64(&[0x6a, 0x02, 0x70, 0x01]);
    assert!(settings_override::set("astral.test", vec![6, 11, 1], 1).unwrap());
    assert!(settings_override::active());
    let mut ready = json!({ "user_settings_proto": original });
    assert!(settings_override::rewrite_event("READY", &mut ready));
    let applied = decode_base64(ready["user_settings_proto"].as_str().unwrap()).unwrap();
    assert!(
        applied
            .windows(4)
            .any(|window| window == [0x5a, 0x02, 0x08, 0x01])
    );

    let mut partial = json!({ "partial": true, "settings": { "type": 2, "proto": original } });
    assert!(!settings_override::rewrite_event(
        "USER_SETTINGS_PROTO_UPDATE",
        &mut partial
    ));

    assert!(settings_override::set("astral.test", vec![0], 1).is_err());
    assert!(settings_override::clear_plugin("astral.test"));
    assert!(!settings_override::active());
    let mut untouched = json!({ "user_settings_proto": original });
    assert!(!settings_override::rewrite_event("READY", &mut untouched));
}

#[test]
fn the_account_language_comes_from_the_settings_proto() {
    let proto = encode_base64(&[0x62, 6, 0x0A, 4, 0x0A, 2, b'd', b'e']);
    let mut ready = json!({ "user_settings_proto": proto });
    assert_eq!(
        settings_override::account_locale("READY", &mut ready).as_deref(),
        Some("de")
    );

    let mut empty = json!({ "user_settings_proto": "" });
    assert_eq!(settings_override::account_locale("READY", &mut empty), None);
}

#[test]
fn the_discord_language_leads_the_preferred_list() {
    use astral_core::support::discord_locale;

    let state = std::env::temp_dir().join(format!("discord-locale-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();
    assert_eq!(discord_locale::restore(&state), None);
    assert!(discord_locale::remember("en-US"));
    assert!(!discord_locale::remember("en-US"));
    assert_eq!(
        discord_locale::ahead_of(&["de".to_owned()]),
        ["en-US", "de"]
    );
    assert_eq!(discord_locale::restore(&state).as_deref(), Some("en-US"));
    std::fs::remove_dir_all(&state).unwrap();
}

#[test]
fn saved_settings_answer_until_discord_sends_the_account_s_own() {
    const THEME: [u32; 2] = [13, 1];
    const ASH: u8 = 3;
    const ONYX: u8 = 4;

    settings_override::start_from(&[0x6A, 2, 8, ASH]);
    assert_eq!(settings_override::current_varint(&THEME), Some(ASH.into()));
    assert!(!settings_override::redispatch());

    let mut ready = json!({ "user_settings_proto": encode_base64(&[0x6A, 2, 8, ONYX]) });
    assert!(!settings_override::rewrite_event("READY", &mut ready));
    assert_eq!(settings_override::current_varint(&THEME), Some(ONYX.into()));

    settings_override::start_from(&[0x6A, 2, 8, ASH]);
    assert_eq!(settings_override::current_varint(&THEME), Some(ONYX.into()));
}
