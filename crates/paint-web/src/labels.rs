use std::collections::HashMap;

use astral_layout::Frame;
use astral_layout::draw::{Label, Run};
use astral_paint::renderer::Renderer;
use astral_paint::scene::{LabelImage, PlacedLabel};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{OffscreenCanvas, OffscreenCanvasRenderingContext2d};

use crate::tool::{Line, Page, Piece};
use crate::upload;

const PAGE_SIZE: u32 = 2048;
const MAX_PAGES: usize = 6;
const PADDING: u32 = 1;
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', sans-serif";
const PLAIN_RADIUS: f32 = 3.0;
const TEXT_HEIGHT: f32 = 1.26;
const STROKE_PART: f32 = 16.0;
const UNDERLINE_DROP: f32 = 0.12;
const STRIKE_RISE: f32 = 0.28;
const FULL: f32 = 255.0;

struct AtlasPage {
    canvas: OffscreenCanvas,
    context: OffscreenCanvasRenderingContext2d,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    x: u32,
    y: u32,
    row: u32,
    dirty: Option<(u32, u32)>,
}

#[derive(Default)]
pub struct LabelAtlas {
    pages: Vec<AtlasPage>,
    placed: HashMap<String, PlacedLabel>,
}

pub struct Setting<'a> {
    pub page: &'a Page,
    pub right_to_left: bool,
    pub pack: Option<&'a str>,
}

struct Pen<'a> {
    context: &'a OffscreenCanvasRenderingContext2d,
    label: &'a Label,
    fonts: astral_text::Label,
    pack: Option<&'a str>,
}

fn css_color([red, green, blue, alpha]: [f32; 4]) -> String {
    let [red, green, blue] = [red, green, blue].map(|channel| (channel * FULL).round());

    format!("rgba({red}, {green}, {blue}, {alpha})")
}

fn chips_join(run: &Run, next: &Run) -> bool {
    run.chip.is_some() && next.chip.is_some() && run.background == next.background
}

impl Pen<'_> {
    fn font_of(&self, piece: &Piece) -> String {
        astral_text::css_font_in(&self.fonts, &self.fonts.runs[piece.run], self.pack)
    }

    fn width_of(&self, text: &str) -> f32 {
        self.context
            .measure_text(text)
            .map_or(0.0, |metrics| metrics.width() as f32)
    }

    fn turn(&self, right_to_left: bool) {
        let direction = if right_to_left { "rtl" } else { "ltr" };

        self.set("direction", direction);
    }

    fn set(&self, name: &str, value: &str) {
        let _ = js_sys::Reflect::set(
            self.context,
            &JsValue::from_str(name),
            &JsValue::from_str(value),
        );
    }

    fn rise(&self) -> f32 {
        self.context.measure_text("").map_or(0.0, |metrics| {
            ((metrics.font_bounding_box_ascent() - metrics.font_bounding_box_descent()) / 2.0)
                as f32
        })
    }

    fn write(&self, text: &str, x: f32, y: f32) {
        let _ = self.context.fill_text(text, f64::from(x), f64::from(y));
    }

    fn chips(&self, line: &Line, middle: f32) {
        let runs = &self.label.runs;
        let mut first = 0;

        while let Some(piece) = line.pieces.get(first) {
            let run = &runs[piece.run];
            let mut last = first;

            while line
                .pieces
                .get(last + 1)
                .is_some_and(|next| chips_join(run, &runs[next.run]))
            {
                last += 1;
            }

            if let Some(background) = run.background {
                let end = &line.pieces[last];
                let fitted = self.label.size * run.scale * TEXT_HEIGHT;
                let height = run.chip.as_ref().map_or_else(
                    || astral_text::line_height(&self.fonts) as f32,
                    |chip| chip.height.unwrap_or(fitted),
                );
                let radius = run.chip.as_ref().map_or(PLAIN_RADIUS, |chip| chip.radius);

                self.context.set_fill_style_str(&css_color(background));
                self.context.begin_path();
                let _ = self.context.round_rect_with_f64(
                    f64::from(line.left + piece.x),
                    f64::from(middle - height / 2.0),
                    f64::from(end.x + end.width - piece.x),
                    f64::from(height),
                    f64::from(radius),
                );
                self.context.fill();
            }

            first = last + 1;
        }
    }

    fn emoji(&self, text: &str, center: f32, middle: f32, size: f32) {
        self.context.set_font(&format!("{size}px {EMOJI_FONT}"));

        let fitted = size * size / self.width_of(text).max(1.0);

        self.context.set_font(&format!("{fitted}px {EMOJI_FONT}"));

        let Ok(metrics) = self.context.measure_text(text) else {
            return;
        };

        let rise =
            (metrics.actual_bounding_box_ascent() - metrics.actual_bounding_box_descent()) as f32;

        self.write(
            text,
            center - metrics.width() as f32 / 2.0,
            middle + rise / 2.0,
        );
    }

    fn stroke(&self, x: f32, y: f32, width: f32, size: f32) {
        self.context.fill_rect(
            f64::from(x),
            f64::from(y),
            f64::from(width),
            f64::from((size / STROKE_PART).max(1.0)),
        );
    }

    fn words(&self, piece: &Piece, left: f32, middle: f32, rise: f32) {
        let run = &self.label.runs[piece.run];

        self.context.set_font(&self.font_of(piece));
        self.context
            .set_fill_style_str(&css_color(run.color.unwrap_or(self.label.color)));

        let baseline = middle
            + if run.chip.is_some() {
                self.rise()
            } else {
                rise
            };
        let size = self.label.size * run.scale;

        self.turn(piece.right_to_left);
        self.write(&piece.text, left, baseline);
        self.turn(false);

        if run.underline {
            self.stroke(left, baseline + size * UNDERLINE_DROP, piece.width, size);
        }

        if run.strike {
            self.stroke(left, baseline - size * STRIKE_RISE, piece.width, size);
        }
    }

    fn draw(&self, lines: &[Line], width: f32, height: f32) -> Vec<LabelImage> {
        let mut images = Vec::new();
        let mut top = 0.0;

        self.context.begin_path();
        self.context
            .rect(0.0, 0.0, f64::from(width), f64::from(height));
        self.context.clip();
        self.context.set_text_baseline("alphabetic");
        self.context.set_text_align("left");
        self.set("fontKerning", "normal");
        self.context.set_font(&astral_text::css_font_in(
            &self.fonts,
            &astral_text::Run::plain(""),
            self.pack,
        ));

        let rise = self.rise();

        for line in lines {
            let middle = top + line.height / 2.0;

            self.chips(line, middle);

            for piece in &line.pieces {
                let run = &self.label.runs[piece.run];
                let left = line.left + piece.x;
                let emoji = run.emoji.as_ref().filter(|_| !piece.ending);

                match run.image.as_ref().filter(|_| !piece.ending) {
                    Some(image) => {
                        let side = emoji.map_or(piece.width, |emoji| emoji.size);

                        images.push(LabelImage {
                            uri: image.uri.clone(),
                            tint: image.tint,
                            frame: [
                                left + (piece.width - side) / 2.0,
                                middle - side / 2.0,
                                side,
                                side,
                            ],
                        });
                    }
                    None => match emoji {
                        Some(emoji) => {
                            self.emoji(&piece.text, left + piece.width / 2.0, middle, emoji.size);
                        }
                        None => self.words(piece, left, middle, rise),
                    },
                }
            }

            top += line.height;
        }

        images
    }
}

impl AtlasPage {
    fn new(renderer: &Renderer, width: u32, height: u32) -> Option<Self> {
        let limit = renderer.device.limits().max_texture_dimension_2d;
        let [width, height] = [width, height].map(|side| side.max(PAGE_SIZE).min(limit));
        let canvas = OffscreenCanvas::new(width, height).ok()?;
        let context = canvas.get_context("2d").ok()??.dyn_into().ok()?;
        let texture = renderer.picture_texture(width, height);

        Some(Self {
            group: renderer.picture_group(&texture),
            canvas,
            context,
            texture,
            x: 0,
            y: 0,
            row: 0,
            dirty: None,
        })
    }

    fn fits(&mut self, width: u32, height: u32) -> bool {
        if self.x + width > self.canvas.width() {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }

        self.y + height <= self.canvas.height()
    }

    fn take(&mut self, width: u32, height: u32) {
        let (top, end) = self.dirty.unwrap_or((self.y, 0));

        self.x += width;
        self.row = self.row.max(height);
        self.dirty = Some((top.min(self.y), end.max(self.y + height)));
    }
}

impl LabelAtlas {
    pub fn group(&self, page: usize) -> Option<&wgpu::BindGroup> {
        self.pages.get(page).map(|page| &page.group)
    }

    pub fn clear(&mut self) {
        self.pages.clear();
        self.placed.clear();
    }

    pub fn trim(&mut self) {
        if self.pages.len() > MAX_PAGES {
            self.clear();
        }
    }

    fn page_for(&mut self, renderer: &Renderer, width: u32, height: u32) -> Option<usize> {
        let fits = self
            .pages
            .last_mut()
            .is_some_and(|page| page.fits(width, height));

        if !fits {
            self.pages.push(AtlasPage::new(renderer, width, height)?);
        }

        self.pages.len().checked_sub(1)
    }

    pub fn place(
        &mut self,
        renderer: &Renderer,
        setting: &Setting<'_>,
        label: &Label,
        [_, _, width, height]: Frame,
        scale: f32,
    ) -> Option<PlacedLabel> {
        let words = serde_json::to_string(label).ok()?;
        let key = format!(
            "{words}{width},{height},{scale},{},{:?}",
            setting.right_to_left, setting.pack
        );

        if let Some(known) = self.placed.get(&key) {
            return Some(known.clone());
        }

        let pixel_width = (width * scale).ceil() as u32;
        let pixel_height = (height * scale).ceil() as u32;

        if pixel_width == 0 || pixel_height == 0 {
            return None;
        }

        let (slot_width, slot_height) = (pixel_width + PADDING, pixel_height + PADDING);
        let index = self.page_for(renderer, slot_width, slot_height)?;
        let page = &mut self.pages[index];
        let (x, y) = (page.x, page.y);
        let zoom = f64::from(scale);

        let pen = Pen {
            context: &page.context,
            label,
            fonts: serde_json::from_str(&words).ok()?,
            pack: setting.pack,
        };

        let lines = setting.page.lines(label, width, setting.right_to_left);

        page.context.save();
        let _ = page
            .context
            .set_transform(zoom, 0.0, 0.0, zoom, f64::from(x), f64::from(y));
        let images = pen.draw(&lines, width, height);
        page.context.restore();
        page.take(slot_width, slot_height);

        let [across, down] = [page.canvas.width(), page.canvas.height()].map(|side| side as f32);
        let [drawn_width, drawn_height] = [pixel_width, pixel_height].map(|side| side as f32);

        let entry = PlacedLabel {
            page: index,
            uv: [
                x as f32 / across,
                y as f32 / down,
                drawn_width / across,
                drawn_height / down,
            ],
            size: [drawn_width / scale, drawn_height / scale],
            images,
        };

        self.placed.insert(key, entry.clone());
        Some(entry)
    }

    pub fn upload(&mut self, queue: &wgpu::Queue) {
        for page in &mut self.pages {
            let Some((top, end)) = page.dirty.take() else {
                continue;
            };

            upload(
                queue,
                wgpu::ExternalImageSource::OffscreenCanvas(page.canvas.clone()),
                top,
                &page.texture,
                end.min(page.canvas.height()) - top,
            );
        }
    }
}
