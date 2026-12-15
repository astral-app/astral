use astral_core::diagnostics::locate::{AstralImageView, debug_struct, serde_struct, serde_tables};

const EMOJI_PICKER_PARAMS: [&str; 12] = [
    "channel",
    "intention",
    "columns",
    "query",
    "max_emoji_version",
    "web",
    "rn_order",
    "top",
    "icon",
    "pinned_packs",
    "unicode_order",
    "unicode_only",
];

#[test]
fn serde_structs_are_found_by_their_fields() {
    let Ok(path) = std::env::var("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let bytes = std::fs::read(&path).expect("read phoenix binary");

    let view = AstralImageView {
        image: bytes.as_ptr(),
        length: bytes.len(),
        slide: 0,
        file: 1,
    };

    let tables = serde_tables(&view);
    assert!(tables.len() > 100, "{} field tables", tables.len());

    let params = serde_struct(&view, &EMOJI_PICKER_PARAMS).expect("emoji picker params");
    assert!(tables.iter().any(|(address, _)| *address == params));
    assert!(serde_struct(&view, &EMOJI_PICKER_PARAMS[..11]).is_none());
}

#[test]
fn derived_debug_gives_field_offsets() {
    let Ok(path) = std::env::var("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let bytes = std::fs::read(&path).expect("read phoenix binary");
    let view = AstralImageView {
        image: bytes.as_ptr(),
        length: bytes.len(),
        slide: 0,
        file: 1,
    };

    let fields = debug_struct(&view, "EmojiPickerParams").expect("emoji picker params");
    let names: Vec<&str> = fields.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, EMOJI_PICKER_PARAMS);

    let mut offsets: Vec<u64> = fields.iter().map(|(_, offset)| *offset).collect();
    offsets.sort_unstable();
    offsets.dedup();
    assert_eq!(offsets.len(), EMOJI_PICKER_PARAMS.len());
    assert!(offsets.iter().all(|offset| *offset < 0x100), "{fields:?}");

    let unit = debug_struct(&view, "UnitConfig").expect("unit config");
    assert_eq!(unit.len(), 5);
    assert!(
        unit.iter()
            .any(|(name, offset)| name == "sample_rate" && *offset == 0)
    );

    let change = debug_struct(&view, "CategoryOptionsChange").expect("category options change");
    assert_eq!(change, [("add".to_owned(), 0), ("remove".to_owned(), 8)]);
}
