use astral_text::{FIELD_SPREAD, FieldRequest, GlyphRequest, field_of, glyph_field, shape_piece};

fn at(field: &astral_text::GlyphField, x: f32, y: f32) -> u8 {
    let column = (x - field.left) as u32;
    let row = (field.top - y) as u32;
    field.field[(row * field.width + column) as usize]
}

#[test]
fn a_square_field_is_inside_above_half_and_outside_below() {
    let square = [
        [0.0, 0.0, 20.0, 0.0],
        [20.0, 0.0, 20.0, 20.0],
        [20.0, 20.0, 0.0, 20.0],
        [0.0, 20.0, 0.0, 0.0],
    ];
    let field = field_of(&square);

    assert_eq!(field.width, (20.0 + 2.0 * FIELD_SPREAD) as u32);
    assert_eq!(at(&field, 10.5, 10.5), 255);
    assert!(at(&field, -5.5, 10.5) < 16);
    assert!(at(&field, 0.5, 10.5).abs_diff(128) < 16);
}

#[test]
fn gg_sans_letters_shape_and_draw_fields() {
    let piece = shape_piece(&GlyphRequest {
        text: "Hi".to_owned(),
        weight: 500.0,
        italic: false,
        size: 16.0,
    })
    .expect("gg sans covers latin");

    assert_eq!(piece.face, "500");
    assert_eq!(piece.glyphs.len(), 2);
    assert!(piece.glyphs[1].x > 8.0);
    assert!(piece.ascent > 12.0 && piece.descent > 2.0);

    let field = glyph_field(&FieldRequest {
        weight: 500.0,
        italic: false,
        glyph: piece.glyphs[0].glyph,
    })
    .expect("H has an outline");

    assert!(field.width > 20 && field.height > 40);
    assert!(field.field.iter().any(|value| *value > 170));
    assert!(field.field.iter().filter(|value| **value > 128).count() > 100);
}

#[test]
fn uncovered_text_falls_back() {
    let piece = shape_piece(&GlyphRequest {
        text: "漢".to_owned(),
        weight: 400.0,
        italic: false,
        size: 16.0,
    });

    assert!(piece.is_none());
}
