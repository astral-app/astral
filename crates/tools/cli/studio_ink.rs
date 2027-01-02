use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use astral_layout::Frame;
use astral_layout::draw::{Label, Run};
use astral_paint::scene::{LabelImage, PlacedGlyph, PlacedLabel, TextInk};
use astral_paint::{Sheet, Sheets};
use astral_text::{
    FieldRequest, GlyphField, GlyphRequest, Line, Piece, Shaper, SpareFont, glyph_field,
    glyph_lines, line_height, shape_piece, wrap_aligned,
};
use resvg::tiny_skia::{
    Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform,
};
use resvg::usvg;

use crate::render::rounded_path;
use crate::repo;

const ATLAS_SIDE: u32 = 2048;
const CHANNELS: usize = 4;
const WHOLE: Frame = [0.0, 0.0, 1.0, 1.0];
const PLAIN_RADIUS: f32 = 3.0;
const TEXT_HEIGHT: f32 = 1.26;
const STROKE_PART: f32 = 16.0;
const UNDERLINE_DROP: f32 = 0.12;
const STRIKE_RISE: f32 = 0.28;
const EMOJI_PIXELS: f32 = 160.0;
const GUESSED_WIDTH: f64 = 0.55;
const DEFAULT_FONT_PIXELS: f64 = 16.0;
const EMOJI_RISE: f32 = 0.36;
const SPACES: [(char, f64); 5] = [
    ('\u{2002}', 1.0 / 2.0),
    ('\u{2003}', 1.0),
    ('\u{2009}', 1.0 / 5.0),
    ('\u{200a}', 1.0 / 10.0),
    ('\u{205f}', 4.0 / 18.0),
];
const JOINERS: [RangeInclusive<char>; 5] = [
    '\u{2060}'..='\u{2060}',
    '\u{200d}'..='\u{200d}',
    '\u{fe00}'..='\u{fe0f}',
    '\u{1f3fb}'..='\u{1f3ff}',
    '\u{e0020}'..='\u{e007f}',
];
const ICON_SIZES: [u32; 6] = [24, 20, 18, 16, 14, 12];
const SVG_SCALE: f32 = 4.0;
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(5);
const RESOURCE: &str = "res://";
const EMBEDDED: &str = "data:image/png;base64,";
const DEFAULT_AVATARS: &str = "https://cdn.discordapp.com/embed/avatars/";
const EMOJI: &str = "emoji://";
const FILE: &str = "file://";
const STATUS: &str = "preview://status";
const EMOJI_FONTS: [&str; 2] = [
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
];
const WIDE_FONTS: [&str; 3] = [
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];
const MONOSPACE_FONTS: [&str; 3] = [
    "/System/Library/Fonts/SFNSMono.ttf",
    "/System/Library/Fonts/Supplemental/Courier New.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
];

fn first_font(paths: &[&str]) -> Option<SpareFont> {
    paths
        .iter()
        .find_map(|path| SpareFont::new(std::fs::read(path).ok()?))
}

fn emoji_font() -> Option<&'static SpareFont> {
    static FONT: OnceLock<Option<SpareFont>> = OnceLock::new();

    FONT.get_or_init(|| first_font(&EMOJI_FONTS)).as_ref()
}

fn wide_font() -> Option<&'static SpareFont> {
    static FONT: OnceLock<Option<SpareFont>> = OnceLock::new();

    FONT.get_or_init(|| first_font(&WIDE_FONTS)).as_ref()
}

fn monospace_font() -> Option<&'static SpareFont> {
    static FONT: OnceLock<Option<SpareFont>> = OnceLock::new();

    FONT.get_or_init(|| first_font(&MONOSPACE_FONTS)).as_ref()
}

fn space_share(character: char) -> Option<f64> {
    SPACES
        .iter()
        .find(|(space, _)| *space == character)
        .map(|(_, share)| *share)
}

fn spare_font(character: char, monospace: bool) -> Option<&'static SpareFont> {
    if space_share(character).is_some() {
        return None;
    }

    let fonts = [
        monospace.then(monospace_font).flatten(),
        wide_font(),
        emoji_font(),
    ];

    fonts
        .into_iter()
        .flatten()
        .find(|font| font.covers(character))
}

fn joins_previous(character: char) -> bool {
    JOINERS.iter().any(|range| range.contains(&character))
}

struct SpareRun<'text> {
    text: &'text str,
    font: Option<&'static SpareFont>,
}

fn spare_runs(text: &str, monospace: bool) -> Vec<SpareRun<'_>> {
    let mut runs: Vec<(usize, Option<&'static SpareFont>)> = Vec::new();

    for (index, character) in text.char_indices() {
        let font = spare_font(character, monospace);
        let same = runs.last().is_some_and(|(_, last)| {
            joins_previous(character)
                || match (last, font) {
                    (Some(last), Some(font)) => std::ptr::eq(*last, font),
                    (last, font) => last.is_none() && font.is_none(),
                }
        });

        if !same {
            runs.push((index, font));
        }
    }

    let ends = runs.iter().skip(1).map(|(start, _)| *start);
    let ends: Vec<usize> = ends.chain([text.len()]).collect();

    runs.into_iter()
        .zip(ends)
        .map(|((start, font), end)| SpareRun {
            text: &text[start..end],
            font,
        })
        .collect()
}

impl SpareRun<'_> {
    fn width(&self, size: f64) -> f64 {
        self.font.map_or_else(
            || {
                self.text
                    .chars()
                    .map(|character| space_share(character).unwrap_or(GUESSED_WIDTH) * size)
                    .sum()
            },
            |font| font.advance(self.text, size),
        )
    }
}

fn font_pixels(font: &str) -> f64 {
    font.split_whitespace()
        .find_map(|word| word.strip_suffix("px")?.parse().ok())
        .unwrap_or(DEFAULT_FONT_PIXELS)
}

fn spare_width(text: &str, font: &str) -> f64 {
    let size = font_pixels(font);

    spare_runs(text, font.contains("monospace"))
        .iter()
        .map(|run| run.width(size))
        .sum()
}

pub type NativeShaper = Shaper<fn(&str, &str) -> f64>;

pub fn shaper() -> NativeShaper {
    Shaper::new(spare_width)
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

pub fn text_label(label: &Label) -> Option<astral_text::Label> {
    serde_json::from_value(serde_json::to_value(label).ok()?).ok()
}

fn sheet_of(pixmap: Pixmap) -> Sheet {
    Sheet {
        width: pixmap.width(),
        height: pixmap.height(),
        premultiplied_rgba: pixmap.take(),
    }
}

fn paint_of([red, green, blue, alpha]: [f32; 4]) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };

    if let Some(color) = Color::from_rgba(red, green, blue, alpha) {
        paint.set_color(color);
    }

    paint
}

fn emoji_picture(text: &str) -> Option<Pixmap> {
    let font = emoji_font()?;
    let (glyph, ..) = *font.glyphs(text, f64::from(EMOJI_PIXELS)).first()?;

    Pixmap::decode_png(&font.picture(glyph, EMOJI_PIXELS)?).ok()
}

#[derive(Clone, Copy)]
struct Slot {
    uv: Frame,
    left: f32,
    top: f32,
    size: [f32; 2],
    em: f32,
}

struct Atlas {
    pixels: Vec<u8>,
    slots: HashMap<(String, u32), Slot>,
    x: u32,
    y: u32,
    row: u32,
}

impl Atlas {
    fn new() -> Self {
        Self {
            pixels: vec![0; (ATLAS_SIDE * ATLAS_SIDE) as usize * CHANNELS],
            slots: HashMap::new(),
            x: 0,
            y: 0,
            row: 0,
        }
    }

    fn store(&mut self, field: &GlyphField) -> Option<Slot> {
        if self.x + field.width + 1 > ATLAS_SIDE {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }

        if self.y + field.height + 1 > ATLAS_SIDE {
            return None;
        }

        for (line, values) in field.field.chunks(field.width.max(1) as usize).enumerate() {
            let start =
                ((self.y as usize + line) * ATLAS_SIDE as usize + self.x as usize) * CHANNELS;

            for (pixel, value) in self.pixels[start..].chunks_mut(CHANNELS).zip(values) {
                pixel.fill(*value);
            }
        }

        let side = ATLAS_SIDE as f32;
        let size = [field.width as f32, field.height as f32];
        let slot = Slot {
            uv: [
                self.x as f32 / side,
                self.y as f32 / side,
                size[0] / side,
                size[1] / side,
            ],
            left: field.left,
            top: field.top,
            size,
            em: field.em,
        };
        self.x += field.width + 1;
        self.row = self.row.max(field.height + 1);

        Some(slot)
    }

    fn slot(&mut self, face: &str, request: &FieldRequest) -> Option<Slot> {
        let key = (face.to_owned(), request.glyph);

        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }

        let slot = self.store(&glyph_field(request).unwrap_or_default())?;
        self.slots.insert(key, slot);

        Some(slot)
    }
}

pub struct NativeInk {
    atlas: Atlas,
    shaper: NativeShaper,
    labels: Vec<Sheet>,
    pictures: HashMap<String, Sheet>,
    missing: BTreeSet<String>,
    offline: bool,
}

struct Pen<'a> {
    pixmap: Pixmap,
    label: &'a Label,
    fonts: astral_text::Label,
    zoom: Transform,
}

impl Pen<'_> {
    fn fill(&mut self, frame: Frame, radius: f32, color: [f32; 4]) {
        if let Some(path) = rounded_path(frame, radius) {
            self.pixmap
                .fill_path(&path, &paint_of(color), FillRule::Winding, self.zoom, None);
        }
    }

    fn outline(&mut self, lines: &[[f32; 4]], [x, y]: [f32; 2], ratio: f32, color: [f32; 4]) {
        let mut builder = PathBuilder::new();
        let mut at = None;

        for &[ax, ay, bx, by] in lines {
            if at != Some((ax, ay)) {
                builder.move_to(x + ax * ratio, y - ay * ratio);
            }

            builder.line_to(x + bx * ratio, y - by * ratio);
            at = Some((bx, by));
        }

        if let Some(path) = builder.finish() {
            self.pixmap
                .fill_path(&path, &paint_of(color), FillRule::Winding, self.zoom, None);
        }
    }

    fn picture(&mut self, picture: &Pixmap, [x, y, width, height]: Frame) {
        let shape = Transform::from_row(
            width / picture.width() as f32,
            0.0,
            0.0,
            height / picture.height() as f32,
            x,
            y,
        );
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };

        self.pixmap.draw_pixmap(
            0,
            0,
            picture.as_ref(),
            &paint,
            shape.post_concat(self.zoom),
            None,
        );
    }

    fn chips(&mut self, line: &Line, middle: f32) {
        let mut first = 0;

        while let Some(piece) = line.pieces.get(first) {
            let run = &self.label.runs[piece.run];
            let joined = line.pieces[first + 1..]
                .iter()
                .take_while(|next| {
                    let next = &self.label.runs[next.run];

                    run.chip.is_some() && next.chip.is_some() && run.background == next.background
                })
                .count();
            let last = &line.pieces[first + joined];

            if let Some(background) = run.background {
                let fitted = self.label.size * run.scale * TEXT_HEIGHT;
                let height = run.chip.as_ref().map_or_else(
                    || line_height(&self.fonts) as f32,
                    |chip| chip.height.unwrap_or(fitted),
                );
                let radius = run.chip.as_ref().map_or(PLAIN_RADIUS, |chip| chip.radius);

                self.fill(
                    [
                        (line.left + piece.x) as f32,
                        middle - height / 2.0,
                        (last.x + last.width - piece.x) as f32,
                        height,
                    ],
                    radius,
                    background,
                );
            }

            first += joined + 1;
        }
    }

    fn spare_words(&mut self, text: &str, at: [f32; 2], size: f32, color: [f32; 4], mono: bool) {
        let ratio = size / astral_text::FIELD_EM;
        let mut left = at[0];

        for run in spare_runs(text, mono) {
            let glyphs = run
                .font
                .map(|font| font.glyphs(run.text, f64::from(size)))
                .unwrap_or_default();

            for (glyph, x, y) in glyphs {
                let place = [left + x as f32, at[1] + y as f32];
                let picture = run
                    .font
                    .and_then(|font| font.picture(glyph, EMOJI_PIXELS))
                    .and_then(|png| Pixmap::decode_png(&png).ok());

                if let Some(picture) = picture {
                    let top = place[1] - size * (0.5 + EMOJI_RISE);
                    self.picture(&picture, [place[0], top, size, size]);
                } else if let Some(lines) = run.font.and_then(|font| font.lines(glyph)) {
                    self.outline(&lines, place, ratio, color);
                }
            }

            left += run.width(f64::from(size)) as f32;
        }
    }

    fn words(&mut self, piece: &Piece, left: f32, baseline: f32) {
        let run = &self.label.runs[piece.run];
        let size = self.label.size * run.scale;
        let color = run.color.unwrap_or(self.label.color);
        let weight = f64::from(run.weight.unwrap_or(self.label.weight));
        let shaped = (!run.monospace)
            .then(|| {
                shape_piece(&GlyphRequest {
                    text: piece.text.clone(),
                    weight,
                    italic: run.italic,
                    size: f64::from(size),
                })
            })
            .flatten();
        let (monospace, italic) = (run.monospace, run.italic);
        let (underline, strike) = (run.underline, run.strike);

        match shaped {
            Some(shaped) => {
                for glyph in &shaped.glyphs {
                    let lines = glyph_lines(&FieldRequest {
                        weight,
                        italic,
                        glyph: glyph.glyph,
                    });

                    self.outline(
                        &lines.unwrap_or_default(),
                        [left + glyph.x as f32, baseline + glyph.y as f32],
                        size / astral_text::FIELD_EM,
                        color,
                    );
                }
            }
            None => self.spare_words(&piece.text, [left, baseline], size, color, monospace),
        }

        let thickness = (size / STROKE_PART).max(1.0);
        let width = piece.width as f32;

        if underline {
            self.fill(
                [left, baseline + size * UNDERLINE_DROP, width, thickness],
                0.0,
                color,
            );
        }

        if strike {
            self.fill(
                [left, baseline - size * STRIKE_RISE, width, thickness],
                0.0,
                color,
            );
        }
    }

    fn line(&mut self, line: &Line, middle: f32, rise: f32) -> Vec<LabelImage> {
        let mut images = Vec::new();
        self.chips(line, middle);

        for piece in &line.pieces {
            let run = &self.label.runs[piece.run];
            let left = (line.left + piece.x) as f32;
            let width = piece.width as f32;
            let emoji = run.emoji.as_ref().filter(|_| !piece.ending);
            let centred =
                |side: f32| [left + (width - side) / 2.0, middle - side / 2.0, side, side];

            if let Some(image) = run.image.as_ref().filter(|_| !piece.ending) {
                images.push(LabelImage {
                    uri: image.uri.clone(),
                    tint: image.tint,
                    frame: centred(emoji.map_or(width, |emoji| emoji.size)),
                });
            } else if let Some(emoji) = emoji {
                if let Some(picture) = emoji_picture(&piece.text) {
                    self.picture(&picture, centred(emoji.size));
                }
            } else {
                self.words(piece, left, middle + rise);
            }
        }

        images
    }
}

fn text_rise(label: &Label) -> f32 {
    shape_piece(&GlyphRequest {
        text: String::new(),
        weight: f64::from(label.weight),
        italic: false,
        size: f64::from(label.size),
    })
    .map_or(0.0, |shaped| {
        ((shaped.ascent - shaped.descent) / 2.0) as f32
    })
}

impl TextInk for NativeInk {
    fn glyphs(&mut self, label: &Label, frame: Frame) -> Option<Vec<PlacedGlyph>> {
        if !label.runs.iter().all(is_plain) {
            return None;
        }

        let fonts = text_label(label)?;
        let rise = text_rise(label);
        let height = line_height(&fonts) as f32;
        let mut placed = Vec::new();

        for (index, line) in wrap_aligned(&fonts, f64::from(frame[2]), false, &mut self.shaper)
            .iter()
            .enumerate()
        {
            let baseline = frame[1] + height * (index as f32 + 0.5) + rise;

            for piece in &line.pieces {
                let run = label.runs.get(piece.run)?;
                let size = label.size * run.scale;
                let weight = f64::from(run.weight.unwrap_or(label.weight));
                let shaped = shape_piece(&GlyphRequest {
                    text: piece.text.clone(),
                    weight,
                    italic: run.italic,
                    size: f64::from(size),
                })?;

                for glyph in &shaped.glyphs {
                    let slot = self.atlas.slot(
                        &shaped.face,
                        &FieldRequest {
                            weight,
                            italic: run.italic,
                            glyph: glyph.glyph,
                        },
                    )?;
                    let ratio = size / slot.em.max(1.0);

                    if slot.size[0] > 0.0 {
                        placed.push(PlacedGlyph {
                            frame: [
                                frame[0]
                                    + (line.left + piece.x + glyph.x) as f32
                                    + slot.left * ratio,
                                baseline + glyph.y as f32 - slot.top * ratio,
                                slot.size[0] * ratio,
                                slot.size[1] * ratio,
                            ],
                            uv: slot.uv,
                            color: run.color.unwrap_or(label.color),
                        });
                    }
                }
            }
        }

        Some(placed)
    }

    fn label(&mut self, label: &Label, frame: Frame, scale: f32) -> Option<PlacedLabel> {
        let [_, _, width, height] = frame;
        let pixels = [width, height].map(|side| (side * scale).ceil() as u32);
        let fonts = text_label(label)?;
        let lines = wrap_aligned(&fonts, f64::from(width), false, &mut self.shaper);
        let line = line_height(&fonts) as f32;
        let rise = text_rise(label);
        let mut pen = Pen {
            pixmap: Pixmap::new(pixels[0], pixels[1])?,
            label,
            fonts,
            zoom: Transform::from_scale(scale, scale),
        };
        let images = lines
            .iter()
            .enumerate()
            .flat_map(|(index, shown)| pen.line(shown, line * (index as f32 + 0.5), rise))
            .collect();
        self.labels.push(sheet_of(pen.pixmap));

        Some(PlacedLabel {
            page: self.labels.len() - 1,
            uv: WHOLE,
            size: pixels.map(|side| side as f32 / scale),
            images,
        })
    }

    fn source(&mut self, uri: &str) -> Option<String> {
        if self.pictures.contains_key(uri) {
            return Some(uri.to_owned());
        }

        if uri.is_empty() || self.missing.contains(uri) {
            return None;
        }

        let Some(picture) = loaded(uri, self.offline) else {
            self.missing.insert(uri.to_owned());
            return None;
        };
        self.pictures.insert(uri.to_owned(), sheet_of(picture));

        Some(uri.to_owned())
    }
}

impl NativeInk {
    pub fn new(offline: bool) -> Self {
        Self {
            atlas: Atlas::new(),
            shaper: shaper(),
            labels: Vec::new(),
            pictures: HashMap::new(),
            missing: BTreeSet::new(),
            offline,
        }
    }

    pub fn bring(&mut self, uri: &str, picture: Sheet) {
        self.pictures.insert(uri.to_owned(), picture);
    }

    pub fn finished(self) -> (Sheets, BTreeSet<String>) {
        let sheets = Sheets {
            glyphs: Some(Sheet {
                width: ATLAS_SIDE,
                height: ATLAS_SIDE,
                premultiplied_rgba: self.atlas.pixels,
            }),
            labels: self.labels,
            pictures: self.pictures,
        };

        (sheets, self.missing)
    }
}

fn vector(bytes: &[u8]) -> Option<Pixmap> {
    let tree = usvg::Tree::from_data(
        bytes,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()?;
    let size = tree.size().to_int_size().scale_by(SVG_SCALE)?;
    let mut pixmap = Pixmap::new(size.width(), size.height())?;

    resvg::render(
        &tree,
        Transform::from_scale(SVG_SCALE, SVG_SCALE),
        &mut pixmap.as_mut(),
    );

    Some(pixmap)
}

fn decoded(bytes: &[u8]) -> Option<Pixmap> {
    Pixmap::decode_png(bytes)
        .ok()
        .or_else(|| vector(bytes))
        .or_else(|| Pixmap::decode_png(&astral_graphics::picture_file::png_of(bytes)?).ok())
}

fn read_picture(path: &Path) -> Option<Pixmap> {
    decoded(&std::fs::read(path).ok()?)
}

pub fn icon_name(uri: &str) -> &str {
    let name = uri.strip_prefix(RESOURCE).unwrap_or(uri);
    let name = name.split('#').next().unwrap_or(name);
    let name = name.strip_suffix(".png").unwrap_or(name);

    match name.rsplit_once('@') {
        Some((stem, scale)) if scale.ends_with('x') => stem,
        _ => name,
    }
}

pub fn icon_files(name: &str) -> Vec<PathBuf> {
    let plain = name.strip_prefix("rn_").unwrap_or(name);
    let plain = plain.split("__").next().unwrap_or(plain);
    let stem: String = plain
        .strip_prefix("ic_mana_")
        .unwrap_or(plain)
        .split('_')
        .map(|word| {
            let mut letters = word.chars();

            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect();
    let discord = |file: &str| {
        repo::path(&[
            "apps",
            "web",
            "public",
            "discord-icons",
            &format!("{file}.png"),
        ])
    };
    let mut files = Vec::new();

    if let Some(own) = name.strip_prefix("astral_") {
        files.push(repo::path(&["packages", "assets", &format!("{own}.svg")]));
    }

    files.extend([discord(name), discord(plain)]);
    files.extend(ICON_SIZES.map(|size| discord(&format!("{stem}Icon_{size}px"))));
    files.push(repo::path(&[
        "packages",
        "addons",
        "icon-packs",
        "liquid-glass",
        "icons",
        &format!("{name}@3x.png"),
    ]));

    files
}

fn download(uri: &str) -> Option<Pixmap> {
    let mut bytes = Vec::new();
    let response = ureq::get(uri)
        .config()
        .timeout_global(Some(DOWNLOAD_LIMIT))
        .build()
        .call()
        .ok()?;
    std::io::Read::read_to_end(&mut response.into_body().into_reader(), &mut bytes).ok()?;

    decoded(&bytes)
}

fn emoji_text(code: &str) -> String {
    code.split('-')
        .filter_map(|point| char::from_u32(u32::from_str_radix(point, 16).ok()?))
        .collect()
}

fn pack_icon(name: &str) -> Option<Pixmap> {
    let file = astral_core::app::icon_path(name);

    (!file.is_empty())
        .then(|| read_picture(Path::new(&file)))
        .flatten()
}

fn loaded(uri: &str, offline: bool) -> Option<Pixmap> {
    if uri.starts_with(RESOURCE) {
        let name = icon_name(uri);

        return pack_icon(name)
            .or_else(|| icon_files(name).iter().find_map(|file| read_picture(file)));
    }

    if uri == STATUS {
        return vector(include_bytes!("preview_status.svg"));
    }

    if let Some(file) = uri.strip_prefix(FILE) {
        return read_picture(Path::new(file.split(['#', '?']).next().unwrap_or(file)));
    }

    if let Some(code) = uri.strip_prefix(EMOJI) {
        return emoji_picture(&emoji_text(code));
    }

    if let Some(data) = uri.strip_prefix(EMBEDDED) {
        return decoded(&STANDARD.decode(data).ok()?);
    }

    if let Some(file) = uri.strip_prefix(DEFAULT_AVATARS) {
        return read_picture(&repo::path(&[
            "apps",
            "web",
            "public",
            "default-avatars",
            file,
        ]));
    }

    if let Some(file) = uri.strip_prefix('/') {
        return read_picture(&repo::path(&["apps", "web", "public", file]));
    }

    (uri.starts_with("https://") && !offline)
        .then(|| download(&uri.replace(".webp", ".png")))
        .flatten()
}
