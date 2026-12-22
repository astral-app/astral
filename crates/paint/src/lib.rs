#[cfg(feature = "gpu")]
mod canvas;

#[cfg(feature = "gpu")]
pub use canvas::Canvas;

pub const COMMON: &str = include_str!("../shaders/common.wgsl");
pub const SHAPES: &str = include_str!("../shaders/shapes.wgsl");
pub const PICTURES: &str = include_str!("../shaders/pictures.wgsl");

pub const SHAPE_FLOATS: usize = 60;
pub const PICTURE_FLOATS: usize = 36;
pub const LAYER_FLOATS: usize = 16;
pub const MAX_STOPS: usize = 4;

const STRETCH: f32 = 2.0;
const CLEAR: [f32; 4] = [0.0; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

const NOTHING: Rect = Rect {
    left: 0.0,
    top: 0.0,
    width: -1.0,
    height: -1.0,
};

impl Rect {
    fn floats(self) -> [f32; 4] {
        [self.left, self.top, self.width, self.height]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub color: [f32; 4],
    pub at: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gradient {
    pub angle: f32,
    pub stops: Vec<Stop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub fill: [f32; 4],
    pub border: f32,
    pub border_color: [f32; 4],
    pub border_sides: [bool; 4],
    pub radii: [f32; 4],
    pub rotation: f32,
    pub blur: f32,
    pub gradient: Option<Gradient>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            rect: Rect::default(),
            fill: CLEAR,
            border: 0.0,
            border_color: CLEAR,
            border_sides: [true; 4],
            radii: CLEAR,
            rotation: 0.0,
            blur: 0.0,
            gradient: None,
        }
    }
}

pub fn shape_shader() -> String {
    format!("{COMMON}\n{SHAPES}")
}

pub fn picture_shader() -> String {
    format!("{COMMON}\n{PICTURES}")
}

fn no_cut() -> [f32; 12] {
    let mut cut = [0.0; 12];
    cut[..4].copy_from_slice(&NOTHING.floats());
    cut[8..].copy_from_slice(&NOTHING.floats());
    cut
}

pub fn packed_shape(shape: &Shape) -> [f32; SHAPE_FLOATS] {
    let stops = shape.gradient.as_ref().map_or(&[][..], |gradient| {
        &gradient.stops[..gradient.stops.len().min(MAX_STOPS)]
    });
    let mut packed = Vec::with_capacity(SHAPE_FLOATS);

    packed.extend(shape.rect.floats());
    packed.extend(shape.fill);
    packed.extend(shape.border_color);
    packed.extend(shape.radii);
    packed.extend(shape.border_sides.map(|drawn| f32::from(u8::from(drawn))));
    packed.extend([
        shape.border,
        shape
            .gradient
            .as_ref()
            .map_or(0.0, |gradient| gradient.angle),
        stops.len() as f32,
        shape.rotation,
    ]);
    packed.extend(no_cut());
    packed.extend([0.0, shape.blur, 0.0, 0.0]);
    (0..MAX_STOPS).for_each(|slot| packed.extend(stops.get(slot).map_or(CLEAR, |stop| stop.color)));
    packed.extend((0..MAX_STOPS).map(|slot| stops.get(slot).map_or(1.0, |stop| stop.at)));

    packed
        .try_into()
        .expect("a shape packs into exactly SHAPE_FLOATS floats")
}

pub fn packed_overlay(rect: Rect) -> [f32; PICTURE_FLOATS] {
    let mut packed = Vec::with_capacity(PICTURE_FLOATS);

    packed.extend(rect.floats());
    packed.extend(CLEAR);
    packed.extend(CLEAR);
    packed.extend([0.0, 0.0, 1.0, 1.0]);
    packed.extend([0.0, 1.0, STRETCH, 0.0]);
    packed.extend(no_cut());
    packed.extend(CLEAR);

    packed
        .try_into()
        .expect("a picture packs into exactly PICTURE_FLOATS floats")
}

pub fn packed_layer(width: f32, height: f32, scale: f32) -> [f32; LAYER_FLOATS] {
    let mut packed = [0.0; LAYER_FLOATS];
    packed[..2].copy_from_slice(&[width, height]);
    packed[4..8].copy_from_slice(&NOTHING.floats());
    packed[12] = scale;
    packed
}

pub fn color_of(argb: u32, opacity: f32) -> [f32; 4] {
    let [alpha, red, green, blue] = argb.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    [red, green, blue, alpha * opacity]
}
