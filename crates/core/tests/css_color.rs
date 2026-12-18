use astral_core::plugins::css_color::parse;

#[test]
fn hex_rgb_and_hsl_still_read() {
    assert_eq!(parse("#abc").as_deref(), Some("#AABBCC"));
    assert_eq!(parse("#11223380").as_deref(), Some("#11223380"));
    assert_eq!(parse("rgb(255 0 0 / 50%)").as_deref(), Some("#FF000080"));
    assert_eq!(parse("hsl(120deg 100% 50%)").as_deref(), Some("#00FF00"));
    assert_eq!(parse("hsl(0.5turn 100% 50%)").as_deref(), Some("#00FFFF"));
}

#[test]
fn oklch_and_oklab_convert_to_srgb() {
    assert_eq!(
        parse("oklch(62.8% 0.2577 29.23)").as_deref(),
        Some("#FF0000")
    );
    assert_eq!(parse("oklch(1 0 0)").as_deref(), Some("#FFFFFF"));
    assert_eq!(parse("oklab(0 0 0)").as_deref(), Some("#000000"));
    assert_eq!(
        parse("oklch(51.98% 0.1768 142.5 / 0.5)").as_deref(),
        Some("#00800080")
    );
}

#[test]
fn color_mix_blends_in_the_named_space() {
    assert_eq!(
        parse("color-mix(in srgb, #ff0000, #0000ff)").as_deref(),
        Some("#800080")
    );
    assert_eq!(parse("color-mix(in srgb, red 25%, blue)").as_deref(), None);
    assert_eq!(
        parse("color-mix(in srgb, #ff0000 25%, #0000ff)").as_deref(),
        Some("#4000BF")
    );
    assert_eq!(
        parse("color-mix(in srgb, #ffffff 20%, transparent 20%)").as_deref(),
        Some("#FFFFFF33")
    );
    assert_eq!(
        parse("color-mix(in oklab, #000000, #ffffff)").as_deref(),
        Some("#636363")
    );
    assert_eq!(
        parse("color-mix(in oklch, oklch(0.7 0.1 350), oklch(0.7 0.1 10))"),
        parse("oklch(0.7 0.1 0)")
    );
}

#[test]
fn nonsense_is_rejected() {
    assert_eq!(parse("oklch(1 2)"), None);
    assert_eq!(parse("color-mix(#fff, #000)"), None);
    assert_eq!(parse("lab(50 0 0)"), None);
}
