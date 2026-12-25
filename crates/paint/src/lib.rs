use astral_layout::Frame;
use astral_layout::draw::{Fit, Gradient, Shape};
use astral_layout::space::Clip;

#[cfg(feature = "readback")]
mod canvas;

#[cfg(feature = "gpu")]
pub mod renderer;

pub mod scene;

#[cfg(feature = "readback")]
pub use canvas::{Canvas, Sheet, Sheets};

pub const COMMON: &str = include_str!("../shaders/common.wgsl");
pub const SHAPES: &str = include_str!("../shaders/shapes.wgsl");
pub const PICTURES: &str = include_str!("../shaders/pictures.wgsl");
pub const SHRINK: &str = include_str!("../shaders/shrink.wgsl");
pub const GLASS: &str = include_str!("../shaders/glass.wgsl");

pub const SHAPE_FLOATS: usize = 60;
pub const PICTURE_FLOATS: usize = 36;
pub const LAYER_FLOATS: usize = 20;
pub const REGION_FLOATS: usize = 12;
pub const MAX_REGIONS: usize = 16;
pub const MAX_STOPS: usize = 4;
pub const SQUARE: [f32; 4] = [0.0; 4];
pub const WHOLE: Frame = [0.0, 0.0, 1.0, 1.0];

const CLEAR: [f32; 4] = [0.0; 4];
const NOTHING: Frame = [0.0, 0.0, -1.0, -1.0];
const CUT_FLOATS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Cover,
    Contain,
    Stretch,
    Label,
    Glyph,
}

impl From<Fit> for Mode {
    fn from(fit: Fit) -> Self {
        match fit {
            Fit::Cover => Self::Cover,
            Fit::Contain => Self::Contain,
            Fit::Stretch => Self::Stretch,
        }
    }
}

impl Mode {
    const fn code(self) -> f32 {
        match self {
            Self::Cover => 0.0,
            Self::Contain => 1.0,
            Self::Stretch => 2.0,
            Self::Label => 3.0,
            Self::Glyph => 4.0,
        }
    }

    const fn is_text(self) -> bool {
        matches!(self, Self::Label | Self::Glyph)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    pub frame: Frame,
    pub uv: Frame,
    pub mode: Mode,
    pub tint: Option<[f32; 4]>,
    pub radii: [f32; 4],
}

pub fn shape_shader() -> String {
    format!("{COMMON}\n{SHAPES}")
}

pub fn picture_shader() -> String {
    format!("{COMMON}\n{PICTURES}")
}

fn packed_cut(clip: Option<&Clip>) -> [f32; CUT_FLOATS] {
    let mut cut = [0.0; CUT_FLOATS];
    let hole = clip.and_then(|clip| clip.hole);

    cut[..4].copy_from_slice(&clip.map_or(NOTHING, |clip| clip.frame));
    cut[4..8].copy_from_slice(&clip.map_or(SQUARE, |clip| clip.radii));
    cut[8..].copy_from_slice(&hole.map_or(NOTHING, |hole| hole.frame));
    cut
}

fn hole_radius(clip: Option<&Clip>) -> f32 {
    clip.and_then(|clip| clip.hole)
        .map_or(0.0, |hole| hole.radius)
}

pub fn packed_shape(shape: &Shape) -> [f32; SHAPE_FLOATS] {
    let clip = shape.clip.as_ref();
    let stops = shape.gradient.as_ref().map_or(&[][..], |gradient| {
        &gradient.stops[..gradient.stops.len().min(MAX_STOPS)]
    });
    let angle = |gradient: &Gradient| gradient.angle;
    let mut packed = Vec::with_capacity(SHAPE_FLOATS);

    packed.extend(shape.frame);
    packed.extend(shape.fill);
    packed.extend(shape.border_color);
    packed.extend(shape.radii);
    packed.extend(shape.border_sides.map(|drawn| f32::from(u8::from(drawn))));
    packed.extend([
        shape.border,
        shape.gradient.as_ref().map_or(0.0, angle),
        stops.len() as f32,
        shape.rotation,
    ]);
    packed.extend(packed_cut(clip));
    packed.extend([hole_radius(clip), shape.blur, 0.0, 0.0]);
    (0..MAX_STOPS).for_each(|slot| packed.extend(stops.get(slot).map_or(CLEAR, |stop| stop.color)));
    packed.extend((0..MAX_STOPS).map(|slot| stops.get(slot).map_or(1.0, |stop| stop.at)));

    packed
        .try_into()
        .expect("a shape packs into exactly SHAPE_FLOATS floats")
}

pub fn packed_picture(shape: &Shape, placing: &Placing) -> [f32; PICTURE_FLOATS] {
    let clip = shape.clip.as_ref();

    let opacity = if placing.mode.is_text() {
        1.0
    } else {
        shape.opacity
    };

    let mut packed = Vec::with_capacity(PICTURE_FLOATS);

    packed.extend(placing.frame);
    packed.extend(placing.tint.unwrap_or(CLEAR));
    packed.extend(placing.radii);
    packed.extend(placing.uv);
    packed.extend([
        f32::from(u8::from(placing.tint.is_some())),
        opacity,
        placing.mode.code(),
        shape.rotation,
    ]);
    packed.extend(packed_cut(clip));
    packed.extend([hole_radius(clip), 0.0, 0.0, 0.0]);

    packed
        .try_into()
        .expect("a picture packs into exactly PICTURE_FLOATS floats")
}

pub fn packed_overlay(frame: Frame) -> [f32; PICTURE_FLOATS] {
    let shape = Shape {
        opacity: 1.0,
        ..Shape::default()
    };

    packed_picture(
        &shape,
        &Placing {
            frame,
            uv: WHOLE,
            mode: Mode::Stretch,
            tint: None,
            radii: SQUARE,
        },
    )
}

pub fn packed_layer(size: [f32; 2], layer: &scene::Layer, scale: f32) -> [f32; LAYER_FLOATS] {
    let mask = layer.mask.unwrap_or(scene::Mask {
        frame: NOTHING,
        radii: SQUARE,
    });
    let mut packed = [0.0; LAYER_FLOATS];

    packed[..2].copy_from_slice(&size);
    packed[2..4].copy_from_slice(&layer.shift);
    packed[4..8].copy_from_slice(&mask.frame);
    packed[8..12].copy_from_slice(&mask.radii);
    packed[12] = scale;

    if let Some(stretch) = layer.stretch {
        packed[14..16].copy_from_slice(&stretch.amount);
        packed[16..].copy_from_slice(&stretch.viewport);
    }

    packed
}

pub fn color_of(argb: u32, opacity: f32) -> [f32; 4] {
    let [alpha, red, green, blue] = argb.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    [red, green, blue, alpha * opacity]
}
