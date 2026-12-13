use velato::model::fixed;
use velato::{Composition, RenderSink, Renderer};
use vello_cpu::kurbo::{Affine, BezPath, Shape};
use vello_cpu::peniko::{BlendMode, Brush};
use vello_cpu::{PaintType, Pixmap, RenderContext, Resources};

const TOLERANCE: f64 = 0.1;
const ZIP_MAGIC: &[u8] = b"PK\x03\x04";
const MANIFEST: &str = "manifest.json";
const ANIMATION_FOLDERS: [&str; 2] = ["a/", "animations/"];
const MAX_ANIMATION_BYTES: u64 = 32 << 20;
const MAX_SIDE: u16 = 2048;

pub struct Animation {
    composition: Composition,
    renderer: Renderer,
}

fn read_entry<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Option<Vec<u8>> {
    use std::io::Read;

    let entry = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    entry
        .take(MAX_ANIMATION_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;

    Some(bytes)
}

fn first_animation_id<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Option<String> {
    let manifest = read_entry(archive, MANIFEST)?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).ok()?;

    manifest["animations"][0]["id"].as_str().map(str::to_owned)
}

pub fn dotlottie_animation(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|error| format!("the dotLottie archive is unreadable: {error}"))?;
    let id = first_animation_id(&mut archive)
        .ok_or_else(|| "the dotLottie manifest names no animation".to_owned())?;

    ANIMATION_FOLDERS
        .iter()
        .find_map(|folder| read_entry(&mut archive, &format!("{folder}{id}.json")))
        .ok_or_else(|| format!("the dotLottie archive has no animation {id}"))
}

pub struct Frame {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

struct CpuSink<'a> {
    context: &'a mut RenderContext,
}

fn path(transform: Affine, shape: &impl Shape) -> (Affine, BezPath) {
    (transform, shape.to_path(TOLERANCE))
}

fn paint(brush: &fixed::Brush) -> Option<PaintType> {
    match brush {
        Brush::Solid(color) => Some(PaintType::Solid(*color)),
        Brush::Gradient(gradient) => Some(PaintType::Gradient(gradient.clone())),
        Brush::Image(_) => None,
    }
}

impl RenderSink for CpuSink<'_> {
    fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        shape: &impl Shape,
    ) {
        let (transform, clip) = path(transform, shape);
        self.context.set_transform(transform);
        self.context
            .push_layer(Some(&clip), Some(blend.into()), Some(alpha), None, None);
    }

    fn push_clip_layer(&mut self, transform: Affine, shape: &impl Shape) {
        let (transform, clip) = path(transform, shape);
        self.context.set_transform(transform);
        self.context.push_clip_layer(&clip);
    }

    fn pop_layer(&mut self) {
        self.context.pop_layer();
    }

    fn draw(
        &mut self,
        stroke: Option<&fixed::Stroke>,
        transform: Affine,
        brush: &fixed::Brush,
        shape: &impl Shape,
    ) {
        let Some(paint) = paint(brush) else {
            return;
        };

        let (transform, outline) = path(transform, shape);
        self.context.set_transform(transform);
        self.context.set_paint(paint);

        match stroke {
            Some(stroke) => {
                self.context.set_stroke(stroke.clone());
                self.context.stroke_path(&outline);
            }
            None => self.context.fill_path(&outline),
        }
    }

    fn draw_image(&mut self, _: &velato::model::ImageAsset, _: Affine, _: f64) {}
}

impl Animation {
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        if bytes.starts_with(ZIP_MAGIC) {
            Self::parse(&dotlottie_animation(bytes)?)
        } else {
            Self::parse(bytes)
        }
    }

    pub fn parse(json: &[u8]) -> Result<Self, String> {
        let composition = Composition::from_slice(json).map_err(|error| error.to_string())?;

        Ok(Self {
            composition,
            renderer: Renderer::new(),
        })
    }

    pub fn size(&self) -> (usize, usize) {
        (self.composition.width, self.composition.height)
    }

    pub fn frames(&self) -> std::ops::Range<f64> {
        self.composition.frames.clone()
    }

    pub fn frame_rate(&self) -> f64 {
        self.composition.frame_rate
    }

    fn pixmap(&mut self, frame: f64, width: u16, height: u16) -> Result<Pixmap, String> {
        let width = width.clamp(1, MAX_SIDE);
        let height = height.clamp(1, MAX_SIDE);
        let (natural_width, natural_height) = self.size();
        let natural_width = natural_width.max(1) as f64;
        let natural_height = natural_height.max(1) as f64;
        let scale = (f64::from(width) / natural_width).min(f64::from(height) / natural_height);
        let offset = (
            (f64::from(width) - natural_width * scale) / 2.0,
            (f64::from(height) - natural_height * scale) / 2.0,
        );
        let transform = Affine::translate(offset) * Affine::scale(scale);

        let mut context = RenderContext::new(width, height);
        self.renderer
            .try_append(
                &self.composition,
                frame,
                transform,
                1.0,
                &mut CpuSink {
                    context: &mut context,
                },
            )
            .map_err(|error| error.to_string())?;
        context.flush();

        let mut pixmap = Pixmap::new(width, height);
        context.render(&mut pixmap, &mut Resources::new());

        Ok(pixmap)
    }

    pub fn render(&mut self, frame: f64, width: u16, height: u16) -> Result<Frame, String> {
        let pixmap = self.pixmap(frame, width, height)?;

        Ok(Frame {
            width: pixmap.width(),
            height: pixmap.height(),
            rgba: pixmap.take_rgba8(vello_cpu::peniko::ImageAlphaType::Alpha),
        })
    }

    pub fn png(&mut self, frame: f64, width: u16, height: u16) -> Result<Vec<u8>, String> {
        self.pixmap(frame, width, height)?
            .into_png()
            .map_err(|error| error.to_string())
    }
}
