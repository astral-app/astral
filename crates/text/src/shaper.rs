use std::collections::HashMap;

use crate::faces::face;
use crate::label::{Label, Run, css_font_in};
use crate::wrap::Measure;

const CACHE_LIMIT: usize = 20_000;

pub struct Shaper<F> {
    fallback: F,
    widths: HashMap<(String, String), f64>,
    pack: Option<String>,
}

impl<F: FnMut(&str, &str) -> f64> Shaper<F> {
    pub fn new(fallback: F) -> Self {
        Self {
            fallback,
            widths: HashMap::new(),
            pack: None,
        }
    }

    pub fn set_pack(&mut self, pack: Option<String>) {
        if self.pack != pack {
            self.pack = pack;
            self.widths.clear();
        }
    }

    fn shaped(&mut self, text: &str, label: &Label, run: &Run, font: &str) -> f64 {
        let size = label.size * run.scale;
        let Some(face) = face(run.weight.unwrap_or(label.weight), run.italic) else {
            return (self.fallback)(text, font);
        };

        if run.monospace {
            return (self.fallback)(text, font);
        }

        let mut width = 0.0;
        let mut start = 0;
        let mut covered = true;

        for (index, character) in text.char_indices() {
            let covers = face.covers(character);

            if covers != covered && index > start {
                width += self.chunk(&text[start..index], covered, &face, size, font);
                start = index;
            }

            covered = covers;
        }

        width + self.chunk(&text[start..], covered, &face, size, font)
    }

    fn chunk(
        &mut self,
        text: &str,
        covered: bool,
        face: &crate::faces::Face,
        size: f64,
        font: &str,
    ) -> f64 {
        if text.is_empty() {
            0.0
        } else if covered {
            face.advance(text, size)
        } else {
            (self.fallback)(text, font)
        }
    }
}

impl<F: FnMut(&str, &str) -> f64> Measure for Shaper<F> {
    fn width(&mut self, text: &str, label: &Label, run: &Run) -> f64 {
        if text.is_empty() {
            return 0.0;
        }

        let font = css_font_in(label, run, self.pack.as_deref());
        let key = (text.to_owned(), font);

        if let Some(width) = self.widths.get(&key) {
            return *width;
        }

        if self.widths.len() > CACHE_LIMIT {
            self.widths.clear();
        }

        let width = if self.pack.is_some() {
            (self.fallback)(text, &key.1)
        } else {
            self.shaped(text, label, run, &key.1)
        };
        self.widths.insert(key, width);
        width
    }
}
