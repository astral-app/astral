use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use harfrust::{Buffer, Font, ShapeOptions, ShaperFont, shape};

/// Gives the font file of a weight, in italics or not.
pub type FaceSource = fn(u16, bool) -> Option<Vec<u8>>;

#[cfg(not(target_os = "wasi"))]
macro_rules! face {
    ($weight:literal, $italic:literal, $file:literal) => {
        (
            $weight,
            $italic,
            include_bytes!(concat!("../../../apps/web/public/discord-fonts/", $file)).as_slice(),
        )
    };
}

#[cfg(not(target_os = "wasi"))]
const FACES: [(u16, bool, &[u8]); 10] = [
    face!(400, false, "ggsans-Normal.woff2"),
    face!(400, true, "ggsans-NormalItalic.woff2"),
    face!(500, false, "ggsans-Medium.woff2"),
    face!(500, true, "ggsans-MediumItalic.woff2"),
    face!(600, false, "ggsans-Semibold.woff2"),
    face!(600, true, "ggsans-SemiboldItalic.woff2"),
    face!(700, false, "ggsans-Bold.woff2"),
    face!(700, true, "ggsans-BoldItalic.woff2"),
    face!(800, false, "ggsans-ExtraBold.woff2"),
    face!(800, true, "ggsans-ExtraBoldItalic.woff2"),
];

const WOFF2: &[u8] = b"wOF2";
const WEIGHTS: [u16; 5] = [400, 500, 600, 700, 800];

pub(crate) struct Face {
    font: Font,
    units: f64,
    pub(crate) data: Vec<u8>,
}

type Loaded = HashMap<(u16, bool), Option<Rc<Face>>>;

thread_local! {
    static LOADED: RefCell<Loaded> = RefCell::new(HashMap::new());
    static SOURCE: Cell<FaceSource> = const { Cell::new(built_in) };
}

/// The studio's engine holds no fonts, because its page has loaded the same files already.
#[cfg(target_os = "wasi")]
fn built_in(_weight: u16, _italic: bool) -> Option<Vec<u8>> {
    None
}

#[cfg(not(target_os = "wasi"))]
fn built_in(weight: u16, italic: bool) -> Option<Vec<u8>> {
    let (_, _, file) = FACES
        .iter()
        .find(|(face_weight, face_italic, _)| *face_weight == weight && *face_italic == italic)?;

    Some(file.to_vec())
}

pub fn faces_from(source: FaceSource) {
    SOURCE.set(source);
    LOADED.with_borrow_mut(HashMap::clear);
}

pub(crate) fn closest(weight: f64) -> u16 {
    closest_weight(weight)
}

fn closest_weight(weight: f64) -> u16 {
    let tie_goes_up = weight > 500.0;

    WEIGHTS
        .into_iter()
        .min_by(|left, right| {
            let distance = |candidate: u16| (f64::from(candidate) - weight).abs();
            distance(*left)
                .total_cmp(&distance(*right))
                .then(if tie_goes_up {
                    right.cmp(left)
                } else {
                    left.cmp(right)
                })
        })
        .unwrap_or(400)
}

fn load(weight: u16, italic: bool) -> Option<Rc<Face>> {
    let file = SOURCE.get()(weight, italic).or_else(|| built_in(weight, italic))?;

    let font = if file.starts_with(WOFF2) {
        wuff::decompress_woff2(&file).ok()?
    } else {
        file
    };

    Face::new(font).map(Rc::new)
}

pub(crate) fn face(weight: f64, italic: bool) -> Option<Rc<Face>> {
    let key = (closest_weight(weight), italic);

    LOADED.with(|loaded| {
        loaded
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| load(key.0, key.1))
            .clone()
    })
}

impl Face {
    pub(crate) fn new(data: Vec<u8>) -> Option<Self> {
        let font = Font::new(data.clone(), 0)?;
        let units = f64::from(font.units_per_em());

        Some(Self { font, units, data })
    }

    pub(crate) fn covers(&self, character: char) -> bool {
        self.font
            .charmap()
            .map_unicode(character)
            .is_some_and(|glyph| glyph.to_u32() != 0)
    }

    pub(crate) fn glyphs(&self, text: &str, size: f64) -> Option<Vec<(u32, f64, f64)>> {
        let shaper = ShaperFont::new(&self.font);
        let mut buffer = Buffer::new();

        buffer.push_str(text);
        buffer.guess_segment_properties();
        shape(&shaper, &mut buffer, ShapeOptions::new()).ok()?;
        let per_unit = size / self.units;
        let mut pen = 0.0;

        Some(
            buffer
                .glyph_infos()
                .iter()
                .zip(buffer.glyph_positions())
                .map(|(info, position)| {
                    let placed = (
                        info.glyph_id,
                        pen + f64::from(position.x_offset) * per_unit,
                        -f64::from(position.y_offset) * per_unit,
                    );
                    pen += f64::from(position.x_advance) * per_unit;
                    placed
                })
                .collect(),
        )
    }

    pub(crate) fn advance(&self, text: &str, size: f64) -> f64 {
        let shaper = ShaperFont::new(&self.font);
        let mut buffer = Buffer::new();

        buffer.push_str(text);
        buffer.guess_segment_properties();

        if shape(&shaper, &mut buffer, ShapeOptions::new()).is_err() {
            return 0.0;
        }

        let units: i64 = buffer
            .glyph_positions()
            .iter()
            .map(|position| i64::from(position.x_advance))
            .sum();

        units as f64 * size / self.units
    }
}
