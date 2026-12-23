use skrifa::bitmap::BitmapData;
use skrifa::instance::Size;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::faces::Face;
use crate::glyphs::outline_of;

pub struct SpareFont(Face);

impl SpareFont {
    pub fn new(data: Vec<u8>) -> Option<Self> {
        Face::new(data).map(Self)
    }

    pub fn covers(&self, character: char) -> bool {
        self.0.covers(character)
    }

    pub fn advance(&self, text: &str, size: f64) -> f64 {
        self.0.advance(text, size)
    }

    pub fn glyphs(&self, text: &str, size: f64) -> Vec<(u32, f64, f64)> {
        self.0.glyphs(text, size).unwrap_or_default()
    }

    pub fn lines(&self, glyph: u32) -> Option<Vec<[f32; 4]>> {
        outline_of(&self.0.data, glyph)
    }

    pub fn picture(&self, glyph: u32, size: f32) -> Option<Vec<u8>> {
        let font = FontRef::from_index(&self.0.data, 0).ok()?;
        let strikes = font.bitmap_strikes();
        let bitmap = strikes.glyph_for_size(Size::new(size), GlyphId::new(glyph))?;

        match bitmap.data {
            BitmapData::Png(png) => Some(png.to_vec()),
            _ => None,
        }
    }
}
