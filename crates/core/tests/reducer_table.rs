use astral_core::diagnostics::locate::{AstralImageView, VIA_DATA_SHAPE, located_reducer_table};

#[test]
fn the_gateway_reducer_table_is_found_by_its_shape() {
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

    let (located, domains) = located_reducer_table(&view);
    assert_ne!(located.offset, 0);
    assert_eq!(located.via, Some(VIA_DATA_SHAPE));
    assert!(domains.len() >= 30, "{} domains", domains.len());

    let pins = domains
        .iter()
        .find(|(name, _)| name == "pins")
        .expect("pins domain");
    assert_eq!(pins.1, ["CHANNEL_PINS_UPDATE"]);
}
