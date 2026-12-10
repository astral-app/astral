use astral_core::diagnostics::locate::{AstralImageView, serde_struct, serde_tables};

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
