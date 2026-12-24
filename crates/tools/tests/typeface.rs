use astral_graphics::typeface::{Tag, Typeface};

const OPEN_SANS: &[u8] = include_bytes!("fixtures/fonts/OpenSans-Regular.ttf");
const UNMAPPED: char = '\u{4f60}';

#[test]
fn a_font_names_and_measures_its_glyphs() {
    let face = Typeface::parse(OPEN_SANS).expect("font");
    let narrow = face.glyph('i').and_then(|glyph| face.advance(glyph));
    let wide = face.glyph('W').and_then(|glyph| face.advance(glyph));

    assert_eq!(face.postscript_name().as_deref(), Some("OpenSans-Regular"));
    assert!(narrow.expect("narrow") < wide.expect("wide"));
    assert!(face.glyph(UNMAPPED).is_none());
}

#[test]
fn a_fixed_weight_font_ignores_the_weight_axis() {
    let weight = Tag::new(b"wght");
    let plain = Typeface::parse(OPEN_SANS).expect("font");
    let bold = Typeface::parse(OPEN_SANS)
        .expect("font")
        .varied(&[(weight, 700.0)]);
    let glyph = plain.glyph('W').expect("glyph");

    assert!(!plain.has_axis(weight));
    assert_eq!(plain.advance(glyph), bold.advance(glyph));
}

#[test]
fn bytes_that_are_no_font_are_refused() {
    assert!(Typeface::parse(b"not a font").is_none());
}
