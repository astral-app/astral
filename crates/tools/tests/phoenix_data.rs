use astral_tools::phoenix_data::{Emoji, emoji, setting_labels, zones};

fn word_text(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend((text.len() as u32).to_le_bytes());
    bytes.extend(text.as_bytes());
}

fn emoji_entry(bytes: &mut Vec<u8>, surrogates: &str, names: &[&str], category: u8, diversity: u8) {
    word_text(bytes, surrogates);
    bytes.push(names.len() as u8);
    names.iter().for_each(|name| word_text(bytes, name));
    bytes.extend([category, diversity, 60, 0, 0, 0, 0, 0]);
}

#[test]
fn keeps_picker_emoji_and_drops_skin_tone_variants() {
    let mut bytes = b"LDEMOJI1".to_vec();
    bytes.extend(4u32.to_le_bytes());
    emoji_entry(&mut bytes, "😀", &["grinning", "grinning_face"], 0, 0);
    emoji_entry(&mut bytes, "👍", &["thumbsup", "+1"], 0, 1);
    emoji_entry(&mut bytes, "👍🏽", &["thumbsup_tone3"], 0, 2);
    emoji_entry(&mut bytes, "🏽", &["skin-tone-3"], 8, 2);

    assert_eq!(
        emoji(&bytes).expect("emoji"),
        vec![
            Emoji {
                surrogates: "😀".into(),
                names: vec!["grinning".into(), "grinning_face".into()],
                category: "people",
                skin_tones: false,
            },
            Emoji {
                surrogates: "👍".into(),
                names: vec!["thumbsup".into(), "+1".into()],
                category: "people",
                skin_tones: true,
            },
        ]
    );
}

#[test]
fn pairs_setting_keys_with_their_titles() {
    let mut bytes = b"LDSETT01".to_vec();
    let strings = [
        "$Root",
        "profile_panel",
        "USER_SETTINGS_AVATAR",
        "Avatar",
        "ACCOUNT",
        "account_panel",
    ];
    bytes.extend((strings.len() as u16).to_le_bytes());

    for text in strings {
        bytes.extend((text.len() as u16).to_le_bytes());
        bytes.extend(text.as_bytes());
    }

    let labels = setting_labels(&bytes).expect("labels");
    assert_eq!(labels.len(), 1);
    assert_eq!(
        (labels[0].key.as_str(), labels[0].title.as_str()),
        ("USER_SETTINGS_AVATAR", "Avatar")
    );
}

#[test]
fn lists_zone_names_and_rejects_other_files() {
    let mut bytes = b"LDTZDB01".to_vec();
    bytes.extend(2u32.to_le_bytes());

    for name in ["Africa/Abidjan", "Europe/Berlin"] {
        word_text(&mut bytes, name);
        bytes.extend([0; 8]);
    }

    assert_eq!(
        zones(&bytes).expect("zones"),
        vec!["Africa/Abidjan", "Europe/Berlin"]
    );
    assert!(zones(b"LDEMOJI1").is_err());
    assert!(zones(&bytes[..20]).is_err());
}
