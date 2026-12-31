use std::collections::BTreeMap;

use astral_handwriting::{Drawing, FontRequest, Stroke, drawing_in, font, fonts};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kurbo::{BezPath, Point, Shape};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

const REGULAR: u16 = 400;
const BOLD: u16 = 700;

#[derive(Default)]
struct Path(BezPath);

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x, y));
    }

    fn quad_to(&mut self, control_x: f32, control_y: f32, x: f32, y: f32) {
        self.0.quad_to((control_x, control_y), (x, y));
    }

    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        unreachable!("this kind of font has no such curves");
    }

    fn close(&mut self) {
        self.0.close_path();
    }
}

fn drawing(letters: &[(char, &[&[i16]])]) -> Drawing {
    let letters: BTreeMap<char, Vec<Stroke>> = letters
        .iter()
        .map(|(letter, strokes)| {
            let strokes = strokes
                .iter()
                .map(|stroke| Stroke(stroke.to_vec()))
                .collect();
            (*letter, strokes)
        })
        .collect();

    Drawing {
        pen: 80,
        bold: 60,
        letters,
    }
}

fn built(drawing: &Drawing, weight: u16) -> Vec<u8> {
    font("My Hand", drawing, "Regular", weight).expect("the font is built")
}

fn shape(file: &[u8], letter: char) -> BezPath {
    let font = FontRef::new(file).expect("the font is readable");
    let glyph = font.charmap().map(letter).expect("the letter is there");
    let mut path = Path::default();

    font.outline_glyphs()
        .get(glyph)
        .expect("the letter has a shape")
        .draw(
            DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
            &mut path,
        )
        .expect("the shape is readable");

    path.0
}

fn has_ink(shape: &BezPath, x: f64, y: f64) -> bool {
    shape.winding(Point::new(x, y)) != 0
}

fn width(file: &[u8], letter: char) -> f32 {
    let font = FontRef::new(file).expect("the font is readable");
    let glyph = font.charmap().map(letter).expect("the letter is there");

    font.glyph_metrics(Size::unscaled(), LocationRef::default())
        .advance_width(glyph)
        .expect("the letter has a width")
}

#[test]
fn a_line_becomes_a_shape_as_thick_as_the_pen() {
    let file = built(&drawing(&[('l', &[&[400, 0, 400, 700]])]), REGULAR);
    let bounds = shape(&file, 'l').bounding_box();

    assert!((bounds.width() - 80.0).abs() < 3.0, "{bounds:?}");
    assert!((bounds.y0 + 40.0).abs() < 3.0, "{bounds:?}");
    assert!((bounds.y1 - 740.0).abs() < 3.0, "{bounds:?}");
}

#[test]
fn a_sharp_tip_is_as_high_as_it_was_drawn() {
    let letters = drawing(&[('A', &[&[100, 0, 300, 700, 500, 0]])]);
    let shape = shape(&built(&letters, REGULAR), 'A');

    assert!(
        shape.bounding_box().y1 >= 700.0,
        "{:?}",
        shape.bounding_box()
    );
}

#[test]
fn a_line_that_crosses_itself_has_no_holes_where_it_crosses() {
    let loops: &[i16] = &[0, 0, 300, 400, 200, 600, 100, 400, 400, 0, 100, 0, 300, 200];
    let shape = shape(&built(&drawing(&[('l', &[loops])]), REGULAR), 'l');
    let left = shape.bounding_box().x0 + 40.0;

    for pair in [[0.0, 0.0], [100.0, 133.0]] {
        assert!(has_ink(&shape, left + pair[0], pair[1]), "{pair:?}");
    }
}

#[test]
fn a_tap_becomes_a_dot() {
    let file = built(
        &drawing(&[('i', &[&[200, 0, 200, 450], &[200, 650]])]),
        REGULAR,
    );
    let shape = shape(&file, 'i');
    let middle = shape.bounding_box().center().x;

    assert!(has_ink(&shape, middle, 650.0));
    assert!(!has_ink(&shape, middle, 550.0));
}

#[test]
fn letters_stand_as_far_apart_wherever_they_were_drawn() {
    let file = built(
        &drawing(&[('a', &[&[100, 0, 100, 500]]), ('b', &[&[700, 0, 700, 500]])]),
        REGULAR,
    );

    assert_eq!(width(&file, 'a'), width(&file, 'b'));
    assert_eq!(
        shape(&file, 'a').bounding_box().x0,
        shape(&file, 'b').bounding_box().x0
    );
}

#[test]
fn a_heavier_weight_uses_a_thicker_pen() {
    let drawing = drawing(&[('l', &[&[400, 0, 400, 700]])]);
    let regular = shape(&built(&drawing, REGULAR), 'l').bounding_box();
    let bold = shape(&built(&drawing, BOLD), 'l').bounding_box();

    assert!((bold.width() / regular.width() - 1.6).abs() < 0.05);
}

#[test]
fn skipped_letters_are_left_to_the_phone() {
    let file = built(
        &drawing(&[('a', &[&[100, 0, 100, 500]]), ('b', &[])]),
        REGULAR,
    );
    let font = FontRef::new(&file).expect("the font is readable");

    assert!(font.charmap().map('a').is_some());
    assert!(font.charmap().map(' ').is_some());

    for skipped in ['b', 'z', 'я', '😀'] {
        assert!(font.charmap().map(skipped).is_none(), "{skipped}");
    }
}

#[test]
fn the_font_keeps_the_drawing() {
    let drawing = drawing(&[('é', &[&[100, 0, 100, 500], &[120, 600, 160, 700]])]);

    assert_eq!(drawing_in(&built(&drawing, REGULAR)), Some(drawing));
    assert_eq!(drawing_in(b"not a font"), None);
}

#[test]
fn every_weight_gets_a_file_with_a_name_of_its_own() {
    let request = FontRequest {
        name: "My Hand".to_owned(),
        drawing: drawing(&[('a', &[&[100, 0, 100, 500]])]),
    };

    let names: Vec<(String, String)> = fonts(&request)
        .expect("the fonts are built")
        .into_iter()
        .map(|drawn| {
            let file = STANDARD.decode(drawn.file).expect("the file is base64");
            let font = FontRef::new(&file).expect("the font is readable");
            let name = font
                .localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
                .next()
                .expect("the font has a name")
                .to_string();
            (drawn.face, name)
        })
        .collect();

    assert_eq!(names[0], ("normal".to_owned(), "MyHand-Regular".to_owned()));
    assert_eq!(names[3], ("bold".to_owned(), "MyHand-Bold".to_owned()));
    assert_eq!(names.len(), 5);
}

#[test]
fn a_font_with_nothing_drawn_still_opens() {
    let file = built(&Drawing::default(), REGULAR);

    assert!(FontRef::new(&file).is_ok());
}
