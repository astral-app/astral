use serde::{Deserialize, Serialize};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::faces::face;

pub const FIELD_EM: f32 = 48.0;
pub const FIELD_SPREAD: f32 = 6.0;
const CURVE_STEPS: usize = 8;

#[derive(Deserialize)]
pub struct GlyphRequest {
    pub text: String,
    pub weight: f64,
    pub italic: bool,
    pub size: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ShapedGlyph {
    pub glyph: u32,
    pub x: f64,
    pub y: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ShapedPiece {
    pub face: String,
    pub glyphs: Vec<ShapedGlyph>,
    pub ascent: f64,
    pub descent: f64,
}

#[derive(Deserialize)]
pub struct FieldRequest {
    pub weight: f64,
    pub italic: bool,
    pub glyph: u32,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct GlyphField {
    pub width: u32,
    pub height: u32,
    pub left: f32,
    pub top: f32,
    pub em: f32,
    pub field: Vec<u8>,
}

pub fn face_key(weight: f64, italic: bool) -> String {
    format!(
        "{}{}",
        crate::faces::closest(weight),
        if italic { "i" } else { "" }
    )
}

pub fn shape_piece(request: &GlyphRequest) -> Option<ShapedPiece> {
    let face = face(request.weight, request.italic)?;

    if !request
        .text
        .chars()
        .all(|character| character.is_whitespace() || face.covers(character))
    {
        return None;
    }

    let font = FontRef::new(&face.data).ok()?;
    let metrics = font.metrics(Size::new(request.size as f32), LocationRef::default());
    let glyphs = face
        .glyphs(&request.text, request.size)?
        .into_iter()
        .map(|(glyph, x, y)| ShapedGlyph { glyph, x, y })
        .collect();

    Some(ShapedPiece {
        face: face_key(request.weight, request.italic),
        glyphs,
        ascent: f64::from(metrics.ascent),
        descent: f64::from(-metrics.descent),
    })
}

#[derive(Default)]
struct Segments {
    lines: Vec<[f32; 4]>,
    start: (f32, f32),
    at: (f32, f32),
}

impl Segments {
    fn to(&mut self, x: f32, y: f32) {
        if (x, y) != self.at {
            self.lines.push([self.at.0, self.at.1, x, y]);
        }
        self.at = (x, y);
    }
}

impl OutlinePen for Segments {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.start = (x, y);
        self.at = (x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.to(x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (sx, sy) = self.at;
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.to(
                u * u * sx + 2.0 * u * t * cx + t * t * x,
                u * u * sy + 2.0 * u * t * cy + t * t * y,
            );
        }
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (sx, sy) = self.at;
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.to(
                a * sx + b * cx0 + c * cx1 + d * x,
                a * sy + b * cy0 + c * cy1 + d * y,
            );
        }
    }

    fn close(&mut self) {
        let (x, y) = self.start;
        self.to(x, y);
    }
}

fn distance_to_segment(px: f32, py: f32, [ax, ay, bx, by]: [f32; 4]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (nx, ny) = (ax + t * dx - px, ay + t * dy - py);
    (nx * nx + ny * ny).sqrt()
}

fn winding(px: f32, py: f32, lines: &[[f32; 4]]) -> i32 {
    lines.iter().fold(0, |turns, &[ax, ay, bx, by]| {
        let crosses = (ay <= py) != (by <= py);
        if !crosses {
            return turns;
        }
        let x = ax + (py - ay) / (by - ay) * (bx - ax);
        match (x > px, by > ay) {
            (true, true) => turns + 1,
            (true, false) => turns - 1,
            _ => turns,
        }
    })
}

pub fn field_of(lines: &[[f32; 4]]) -> GlyphField {
    if lines.is_empty() {
        return GlyphField {
            em: FIELD_EM,
            ..GlyphField::default()
        };
    }

    let (mut left, mut right, mut bottom, mut top) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for &[ax, ay, bx, by] in lines {
        left = left.min(ax).min(bx);
        right = right.max(ax).max(bx);
        bottom = bottom.min(ay).min(by);
        top = top.max(ay).max(by);
    }

    let left = (left - FIELD_SPREAD).floor();
    let top = (top + FIELD_SPREAD).ceil();
    let width = ((right + FIELD_SPREAD).ceil() - left) as u32;
    let height = (top - (bottom - FIELD_SPREAD).floor()) as u32;
    let mut field = Vec::with_capacity((width * height) as usize);

    for row in 0..height {
        let py = top - row as f32 - 0.5;
        for column in 0..width {
            let px = left + column as f32 + 0.5;
            let nearest = lines
                .iter()
                .map(|&line| distance_to_segment(px, py, line))
                .fold(f32::MAX, f32::min);
            let signed = if winding(px, py, lines) != 0 {
                nearest
            } else {
                -nearest
            };
            let value = (0.5 + signed / (2.0 * FIELD_SPREAD)).clamp(0.0, 1.0);
            field.push((value * 255.0).round() as u8);
        }
    }

    GlyphField {
        width,
        height,
        left,
        top,
        em: FIELD_EM,
        field,
    }
}

pub(crate) fn outline_of(data: &[u8], glyph: u32) -> Option<Vec<[f32; 4]>> {
    let font = FontRef::from_index(data, 0).ok()?;
    let outline = font.outline_glyphs().get(GlyphId::new(glyph))?;
    let mut segments = Segments::default();

    outline
        .draw(
            DrawSettings::unhinted(Size::new(FIELD_EM), LocationRef::default()),
            &mut segments,
        )
        .ok()?;
    segments.close();

    Some(segments.lines)
}

pub fn glyph_lines(request: &FieldRequest) -> Option<Vec<[f32; 4]>> {
    outline_of(&face(request.weight, request.italic)?.data, request.glyph)
}

pub fn glyph_field(request: &FieldRequest) -> Option<GlyphField> {
    glyph_lines(request).map(|lines| field_of(&lines))
}
