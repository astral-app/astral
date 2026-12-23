use std::collections::HashMap;

use astral_layout::Frame;
use astral_layout::draw::{Label, Run};
use astral_paint::renderer::Renderer;
use astral_paint::scene::PlacedGlyph;
use serde::Deserialize;
use serde_json::json;

use crate::tool::Page;

const PAGE_SIZE: u32 = 2048;
const GAP: u32 = 1;
const CHANNELS: usize = 4;
const SHAPED_LIMIT: usize = 8000;

#[derive(Clone, Deserialize)]
struct ShapedGlyph {
    glyph: u32,
    x: f32,
    y: f32,
}

#[derive(Clone, Deserialize)]
struct ShapedPiece {
    face: String,
    glyphs: Vec<ShapedGlyph>,
    ascent: f32,
    descent: f32,
}

#[derive(Deserialize)]
struct GlyphField {
    width: u32,
    height: u32,
    left: f32,
    top: f32,
    em: f32,
    field: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Slot {
    uv: Frame,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    em: f32,
}

const EMPTY: Slot = Slot {
    uv: [0.0; 4],
    left: 0.0,
    top: 0.0,
    width: 0.0,
    height: 0.0,
    em: 1.0,
};

#[derive(Clone, Copy)]
struct Style {
    weight: f32,
    italic: bool,
}

#[derive(Default)]
struct Shelf {
    x: u32,
    y: u32,
    row: u32,
}

pub struct GlyphAtlas {
    texture: wgpu::Texture,
    pub group: wgpu::BindGroup,
    slots: HashMap<(String, u32), Slot>,
    shaped: HashMap<String, Option<ShapedPiece>>,
    shelf: Shelf,
    full: bool,
}

fn is_plain(run: &Run) -> bool {
    run.emoji.is_none()
        && run.image.is_none()
        && run.chip.is_none()
        && run.background.is_none()
        && !run.underline
        && !run.strike
        && !run.monospace
        && run.advance.is_none()
}

fn expanded(field: &[u8]) -> Vec<u8> {
    field.iter().flat_map(|value| [*value; CHANNELS]).collect()
}

impl GlyphAtlas {
    pub fn new(renderer: &Renderer) -> Self {
        let texture = renderer.picture_texture(PAGE_SIZE, PAGE_SIZE);

        Self {
            group: renderer.picture_group(&texture),
            texture,
            slots: HashMap::new(),
            shaped: HashMap::new(),
            shelf: Shelf::default(),
            full: false,
        }
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.shaped.clear();
        self.shelf = Shelf::default();
        self.full = false;
    }

    pub fn trim(&mut self) {
        if self.full {
            self.clear();
        }
    }

    fn shape(&mut self, page: &Page, text: &str, style: Style, size: f32) -> Option<ShapedPiece> {
        let key = json!({
            "text": text, "weight": style.weight, "italic": style.italic, "size": size,
        })
        .to_string();

        if self.shaped.len() > SHAPED_LIMIT {
            self.shaped.clear();
        }

        if let Some(known) = self.shaped.get(&key) {
            return known.clone();
        }

        let piece: Option<ShapedPiece> = page.ask("text_glyphs", &key);

        self.shaped.insert(key, piece.clone());
        piece
    }

    fn store(&mut self, renderer: &Renderer, field: &GlyphField) -> Option<Slot> {
        if self.shelf.x + field.width + GAP > PAGE_SIZE {
            self.shelf = Shelf {
                x: 0,
                y: self.shelf.y + self.shelf.row,
                row: 0,
            };
        }

        if self.shelf.y + field.height + GAP > PAGE_SIZE {
            self.full = true;

            return None;
        }

        let Shelf { x, y, row } = self.shelf;

        if field.width > 0 && field.height > 0 {
            renderer.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..self.texture.as_image_copy()
                },
                &expanded(&field.field),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(field.width * CHANNELS as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: field.width,
                    height: field.height,
                    depth_or_array_layers: 1,
                },
            );
        }

        let (width, height) = (field.width as f32, field.height as f32);
        let side = PAGE_SIZE as f32;

        self.shelf = Shelf {
            x: x + field.width + GAP,
            y,
            row: row.max(field.height + GAP),
        };

        Some(Slot {
            uv: [
                x as f32 / side,
                y as f32 / side,
                width / side,
                height / side,
            ],
            left: field.left,
            top: field.top,
            width,
            height,
            em: field.em,
        })
    }

    fn slot(
        &mut self,
        renderer: &Renderer,
        page: &Page,
        face: &str,
        style: Style,
        glyph: u32,
    ) -> Option<Slot> {
        let key = (face.to_owned(), glyph);

        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }

        let request =
            json!({ "weight": style.weight, "italic": style.italic, "glyph": glyph }).to_string();
        let slot = match page.ask::<GlyphField>("glyph_field", &request) {
            Some(field) => self.store(renderer, &field)?,
            None => EMPTY,
        };

        self.slots.insert(key, slot);
        Some(slot)
    }

    pub fn layout(
        &mut self,
        renderer: &Renderer,
        page: &Page,
        label: &Label,
        [left, top, width, _]: Frame,
    ) -> Option<Vec<PlacedGlyph>> {
        if !label.runs.iter().all(is_plain) {
            return None;
        }

        let upright = Style {
            weight: label.weight,
            italic: false,
        };
        let base = self.shape(page, "", upright, label.size)?;
        let rise = (base.ascent - base.descent) / 2.0;
        let mut placed = Vec::new();
        let mut line_top = 0.0;

        for line in page.lines(label, width, false) {
            let baseline = top + line_top + line.height / 2.0 + rise;

            for piece in &line.pieces {
                let run = label.runs.get(piece.run)?;
                let size = label.size * run.scale;
                let style = Style {
                    weight: run.weight.unwrap_or(label.weight),
                    italic: run.italic,
                };
                let shaped = self.shape(page, &piece.text, style, size)?;

                for glyph in &shaped.glyphs {
                    let slot = self.slot(renderer, page, &shaped.face, style, glyph.glyph)?;

                    if slot.width == 0.0 {
                        continue;
                    }

                    let ratio = size / slot.em;

                    placed.push(PlacedGlyph {
                        frame: [
                            left + line.left + piece.x + glyph.x + slot.left * ratio,
                            baseline + glyph.y - slot.top * ratio,
                            slot.width * ratio,
                            slot.height * ratio,
                        ],
                        uv: slot.uv,
                        color: run.color.unwrap_or(label.color),
                    });
                }
            }

            line_top += line.height;
        }

        Some(placed)
    }
}
