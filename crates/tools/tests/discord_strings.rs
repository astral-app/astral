use astral_tools::discord_strings::{module_and_locale, unpack};

fn pack_with(name: &str, frame: &[u8]) -> Vec<u8> {
    let mut pack = b"LDP1".to_vec();
    pack.extend(1u32.to_le_bytes());
    pack.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
    pack.extend(name.as_bytes());
    let start = pack.len() + 8;
    pack.extend(u32::try_from(start).unwrap().to_le_bytes());
    pack.extend(u32::try_from(frame.len()).unwrap().to_le_bytes());
    pack.extend(frame);
    pack
}

#[test]
fn modules_are_named_by_module_then_locale() {
    assert_eq!(
        module_and_locale("strings-core_audit_log-pt-BR.json.zst"),
        Some(("core_audit_log", "pt-BR"))
    );
    assert_eq!(
        module_and_locale("strings-chat-de.json.zst"),
        Some(("chat", "de"))
    );
    assert_eq!(module_and_locale("emoji.bin"), None);
}

#[test]
fn packed_modules_merge_into_one_table_per_locale() {
    let dictionary = b"LOADING_MESSAGES_A11Y_LABEL Mehr Nachrichten werden geladen".repeat(8);
    let json = br##"{"#messages":"732","LOADING_MESSAGES_A11Y_LABEL":"Mehr Nachrichten werden geladen","COUNT#p1":"1C8q"}"##;
    let frame = zstd::bulk::Compressor::with_dictionary(3, &dictionary)
        .unwrap()
        .compress(json)
        .unwrap();
    let locales = unpack(&pack_with("strings-chat-de.json.zst", &frame), &dictionary).unwrap();

    assert_eq!(locales.len(), 1);
    assert_eq!(locales["de"].len(), 1);
    assert_eq!(
        locales["de"]["LOADING_MESSAGES_A11Y_LABEL"],
        "Mehr Nachrichten werden geladen"
    );
}

#[test]
fn a_pack_without_its_magic_is_refused() {
    assert!(unpack(b"nope", b"").is_err());
}
