use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kurbo::{Affine, BezPath, Shape};
use serde::{Deserialize, Serialize};
use skrifa::FontRef;
use skrifa::raw::TableProvider;
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{GlyfLocaBuilder, Glyph, SimpleGlyph};
use write_fonts::tables::head::{Head, MacStyle};
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::Hmtx;
use write_fonts::tables::loca::LocaFormat;
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::{Os2, SelectionFlags};
use write_fonts::tables::post::Post;
use write_fonts::tables::vmtx::LongMetric;
use write_fonts::types::{GlyphId, NameId, Tag};
use write_fonts::{FontBuilder, OffsetMarker};

use crate::drawing::Drawing;
use crate::outline::outline;

const UNITS_PER_EM: u16 = 1000;
const ASCENT: i16 = 950;
const DESCENT: i16 = -250;
const CAP_HEIGHT: i16 = 700;
const X_HEIGHT: i16 = 500;
const SIDE: f64 = 45.0;
const EMPTY_BOX_WIDTH: u16 = 500;
const USUAL_SPACE: f64 = 280.0;
const SPACES: [char; 2] = [' ', '\u{a0}'];
const BOLD: u16 = 700;
const REGULAR: u16 = 400;
const WINDOWS: u16 = 3;
const UNICODE: u16 = 1;
const ENGLISH: u16 = 0x409;

/// The table of ours that holds the drawing. Programs that show fonts skip tables they don't know.
const DRAWING: Tag = Tag::new(b"ASTR");

const WEIGHTS: [(&str, &str, u16); 5] = [
    ("normal", "Regular", 400),
    ("medium", "Medium", 500),
    ("semibold", "Semibold", 600),
    ("bold", "Bold", 700),
    ("extrabold", "Extrabold", 800),
];

#[derive(Debug, Clone, Deserialize)]
pub struct FontRequest {
    pub name: String,
    pub drawing: Drawing,
}

/// One weight of the drawn font.
#[derive(Debug, Clone, Serialize)]
pub struct DrawnFont {
    /// The face of a font pack it is for.
    pub face: String,
    /// The font file, as base64.
    pub file: String,
}

struct Letter {
    character: Option<char>,
    shape: BezPath,
    width: u16,
}

fn pen(drawing: &Drawing, weight: u16) -> f64 {
    let heavier = (f64::from(weight) - f64::from(REGULAR)) / f64::from(BOLD - REGULAR);

    f64::from(drawing.pen) * (1.0 + heavier * f64::from(drawing.bold) / 100.0)
}

/// Puts the shape a fixed distance from the letter before it, wherever on the page it was drawn.
fn spaced(character: char, shape: BezPath) -> Letter {
    let bounds = shape.bounding_box();

    Letter {
        character: Some(character),
        shape: Affine::translate((SIDE - bounds.x0, 0.0)) * shape,
        width: (bounds.width() + 2.0 * SIDE).round() as u16,
    }
}

fn space_width(letters: &[Letter]) -> u16 {
    let widths: Vec<f64> = letters
        .iter()
        .filter(|letter| {
            letter
                .character
                .is_some_and(|letter| letter.is_alphabetic())
        })
        .map(|letter| f64::from(letter.width))
        .collect();

    if widths.is_empty() {
        return USUAL_SPACE as u16;
    }

    let average = widths.iter().sum::<f64>() / widths.len() as f64;

    (average / 2.0).round() as u16
}

fn letters(drawing: &Drawing, weight: u16) -> Vec<Letter> {
    let pen = pen(drawing, weight);

    let drawn: Vec<Letter> = drawing
        .drawn()
        .filter(|(character, _)| !SPACES.contains(character))
        .map(|(character, strokes)| spaced(character, outline(strokes, pen)))
        .collect();

    let space = space_width(&drawn);

    let missing = Letter {
        character: None,
        shape: BezPath::new(),
        width: EMPTY_BOX_WIDTH,
    };

    let spaces = SPACES.map(|character| Letter {
        character: Some(character),
        shape: BezPath::new(),
        width: space,
    });

    std::iter::once(missing)
        .chain(spaces)
        .chain(drawn)
        .collect()
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("the font could not be made: {error}")
}

fn glyph(letter: &Letter) -> Result<Glyph, String> {
    if letter.shape.elements().is_empty() {
        return Ok(Glyph::Empty);
    }

    SimpleGlyph::from_bezpath(&letter.shape)
        .map(Glyph::Simple)
        .map_err(|error| failed(format!("{error:?}")))
}

fn identifier(name: &str) -> String {
    let kept: String = name.chars().filter(char::is_ascii_alphanumeric).collect();

    if kept.is_empty() {
        "Handwriting".to_owned()
    } else {
        kept
    }
}

fn names(name: &str, style: &str) -> Name {
    let postscript = format!("{}-{style}", identifier(name));

    let records = [
        (NameId::FAMILY_NAME, format!("{name} {style}")),
        (NameId::SUBFAMILY_NAME, "Regular".to_owned()),
        (NameId::UNIQUE_ID, postscript.clone()),
        (NameId::FULL_NAME, format!("{name} {style}")),
        (NameId::VERSION_STRING, "Version 1.0".to_owned()),
        (NameId::POSTSCRIPT_NAME, postscript),
        (NameId::TYPOGRAPHIC_FAMILY_NAME, name.to_owned()),
        (NameId::TYPOGRAPHIC_SUBFAMILY_NAME, style.to_owned()),
    ];

    Name::new(
        records
            .into_iter()
            .map(|(id, text)| {
                NameRecord::new(WINDOWS, UNICODE, ENGLISH, id, OffsetMarker::new(text))
            })
            .collect(),
    )
}

fn os2(letters: &[Letter], weight: u16) -> Os2 {
    let codes = || {
        letters
            .iter()
            .filter_map(|letter| letter.character)
            .map(|letter| u16::try_from(u32::from(letter)).unwrap_or(u16::MAX))
    };

    let total: u32 = letters.iter().map(|letter| u32::from(letter.width)).sum();

    Os2 {
        x_avg_char_width: i16::try_from(total / letters.len() as u32).unwrap_or(i16::MAX),
        us_weight_class: weight,
        fs_selection: SelectionFlags::REGULAR | SelectionFlags::USE_TYPO_METRICS,
        us_first_char_index: codes().min().unwrap_or_default(),
        us_last_char_index: codes().max().unwrap_or_default(),
        s_typo_ascender: ASCENT,
        s_typo_descender: DESCENT,
        us_win_ascent: ASCENT.unsigned_abs(),
        us_win_descent: DESCENT.unsigned_abs(),
        sx_height: Some(X_HEIGHT),
        s_cap_height: Some(CAP_HEIGHT),
        us_default_char: Some(0),
        us_break_char: Some(u16::from(b' ')),
        us_max_context: Some(1),
        ul_code_page_range_1: Some(1),
        ul_code_page_range_2: Some(0),
        ..Os2::default()
    }
}

/// Builds a font file with one weight of the drawing.
pub fn font(name: &str, drawing: &Drawing, style: &str, weight: u16) -> Result<Vec<u8>, String> {
    let letters = letters(drawing, weight);
    let mut shapes = GlyfLocaBuilder::new();
    let (mut most_points, mut most_contours) = (0, 0);
    let mut metrics = Vec::new();

    let whole = letters
        .iter()
        .filter(|letter| !letter.shape.elements().is_empty())
        .map(|letter| letter.shape.bounding_box())
        .reduce(|left, right| left.union(right))
        .unwrap_or_default();

    for letter in &letters {
        let glyph = glyph(letter)?;
        let mut side = 0;

        if let Glyph::Simple(simple) = &glyph {
            let points: usize = simple.contours.iter().map(|contour| contour.len()).sum();
            most_points = most_points.max(points);
            most_contours = most_contours.max(simple.contours.len());
            side = simple.bbox.x_min;
        }

        shapes.add_glyph(&glyph).map_err(failed)?;
        metrics.push(LongMetric::new(letter.width, side));
    }

    let (glyf, loca, format) = shapes.build();

    let characters = letters.iter().enumerate().filter_map(|(index, letter)| {
        Some((letter.character?, GlyphId::new(u32::try_from(index).ok()?)))
    });

    let count = u16::try_from(letters.len()).map_err(failed)?;
    let widest = letters.iter().map(|letter| letter.width).max();

    let head = Head {
        units_per_em: UNITS_PER_EM,
        x_min: whole.x0.floor() as i16,
        y_min: whole.y0.floor() as i16,
        x_max: whole.x1.ceil() as i16,
        y_max: whole.y1.ceil() as i16,
        mac_style: MacStyle::empty(),
        lowest_rec_ppem: 8,
        index_to_loc_format: i16::from(format == LocaFormat::Long),
        ..Head::default()
    };

    let hhea = Hhea {
        ascender: ASCENT.into(),
        descender: DESCENT.into(),
        advance_width_max: widest.unwrap_or_default().into(),
        x_max_extent: head.x_max.into(),
        caret_slope_rise: 1,
        number_of_h_metrics: count,
        ..Hhea::default()
    };

    let maxp = Maxp {
        num_glyphs: count,
        max_points: u16::try_from(most_points).ok(),
        max_contours: u16::try_from(most_contours).ok(),
        max_composite_points: Some(0),
        max_composite_contours: Some(0),
        max_zones: Some(1),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(0),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(0),
        max_component_depth: Some(0),
    };

    let mut builder = FontBuilder::new();

    builder
        .add_table(&head)
        .and_then(|builder| builder.add_table(&hhea))
        .and_then(|builder| builder.add_table(&maxp))
        .and_then(|builder| builder.add_table(&os2(&letters, weight)))
        .and_then(|builder| builder.add_table(&Hmtx::new(metrics, Vec::new())))
        .and_then(|builder| builder.add_table(&glyf))
        .and_then(|builder| builder.add_table(&loca))
        .and_then(|builder| builder.add_table(&names(name, style)))
        .and_then(|builder| builder.add_table(&Post::default()))
        .map_err(failed)?;

    builder
        .add_table(&Cmap::from_mappings(characters).map_err(failed)?)
        .map_err(failed)?;

    if weight == REGULAR {
        builder.add_raw(DRAWING, serde_json::to_vec(drawing).map_err(failed)?);
    }

    Ok(builder.build())
}

/// Builds every weight of the drawing.
pub fn fonts(request: &FontRequest) -> Result<Vec<DrawnFont>, String> {
    WEIGHTS
        .iter()
        .map(|(face, style, weight)| {
            Ok(DrawnFont {
                face: (*face).to_owned(),
                file: STANDARD.encode(font(&request.name, &request.drawing, style, *weight)?),
            })
        })
        .collect()
}

/// The drawing that a font made here keeps, or nothing for any other font.
pub fn drawing_in(file: &[u8]) -> Option<Drawing> {
    let font = FontRef::new(file).ok()?;
    let table = font.data_for_tag(DRAWING)?;

    serde_json::from_slice(table.as_bytes()).ok()
}
