use skrifa::instance::{Location, Size};
use skrifa::metrics::{GlyphMetrics, Metrics};
use skrifa::outline::DrawSettings;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

pub use skrifa::outline::OutlinePen;
pub use skrifa::{GlyphId, Tag};

pub struct Typeface<'a> {
    font: FontRef<'a>,
    location: Location,
}

impl<'a> Typeface<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        let font = FontRef::from_index(data, 0).ok()?;

        Some(Self {
            font,
            location: Location::default(),
        })
    }

    pub fn has_axis(&self, tag: Tag) -> bool {
        self.font.axes().get_by_tag(tag).is_some()
    }

    #[must_use]
    pub fn varied(self, settings: &[(Tag, f32)]) -> Self {
        let location = self.font.axes().location(settings.iter().copied());

        Self { location, ..self }
    }

    fn metrics(&self) -> Metrics {
        self.font.metrics(Size::unscaled(), &self.location)
    }

    pub fn units_per_em(&self) -> f32 {
        f32::from(self.metrics().units_per_em)
    }

    pub fn ascender(&self) -> f32 {
        self.metrics().ascent.round()
    }

    pub fn glyph(&self, character: char) -> Option<GlyphId> {
        self.font
            .charmap()
            .map(character)
            .filter(|glyph| *glyph != GlyphId::NOTDEF)
    }

    pub fn advance(&self, glyph: GlyphId) -> Option<f32> {
        GlyphMetrics::new(&self.font, Size::unscaled(), &self.location)
            .advance_width(glyph)
            .map(f32::round)
    }

    pub fn outline(&self, glyph: GlyphId, pen: &mut impl OutlinePen) -> bool {
        let settings = DrawSettings::unhinted(Size::unscaled(), &self.location);

        self.font
            .outline_glyphs()
            .get(glyph)
            .is_some_and(|outline| outline.draw(settings, pen).is_ok())
    }

    pub fn postscript_name(&self) -> Option<String> {
        self.font
            .localized_strings(StringId::POSTSCRIPT_NAME)
            .english_or_first()
            .map(|name| name.chars().collect())
    }
}
