use astral_layout::Frame;
use astral_layout::draw::{Label, Scroller, Shape};

use crate::{Mode, Placing, SQUARE, WHOLE, packed_picture, packed_shape};

const HALF_TURN: f32 = 180.0;
const STRETCH_EVENNESS: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mask {
    pub frame: Frame,
    pub radii: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scrolled {
    pub offset: [f32; 2],
    pub stretch: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub viewport: Frame,
    pub amount: [f32; 2],
}

impl Stretch {
    fn moved(&self, point: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|axis| {
            let start = self.viewport[axis];
            let length = self.viewport[axis + 2].max(1.0);

            start + stretched((point[axis] - start) / length, self.amount[axis]) * length
        })
    }

    pub fn place(&self, [x, y, width, height]: Frame) -> Frame {
        let [left, top] = self.moved([x, y]);
        let [right, bottom] = self.moved([x + width, y + height]);

        [left, top, right - left, bottom - top]
    }
}

fn stretched(place: f32, amount: f32) -> f32 {
    let from_end = amount < 0.0;
    let along = if from_end { 1.0 - place } else { place };
    let more = amount.abs();
    let left = 1.0 / (1.0 + more) - along;
    let moved = 1.0
        - left * STRETCH_EVENNESS.mul_add(more, 1.0)
            / ((1.0 - STRETCH_EVENNESS) * more).mul_add(-left, 1.0);

    if from_end { 1.0 - moved } else { moved }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layer {
    pub shift: [f32; 2],
    pub clip: Option<Frame>,
    pub mask: Option<Mask>,
    pub stretch: Option<Stretch>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ink {
    Box,
    Hole,
    Picture(String),
    Glyphs,
    Label(usize),
}

impl Ink {
    pub const fn is_box(&self) -> bool {
        matches!(self, Self::Box | Self::Hole)
    }

    fn joins(&self, next: &Self) -> bool {
        self == next && !matches!(self, Self::Picture(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub layer: usize,
    pub bounds: Frame,
    pub first: u32,
    pub count: u32,
    pub ink: Ink,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub frame: Frame,
    pub uv: Frame,
    pub color: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct LabelImage {
    pub uri: String,
    pub tint: Option<[f32; 4]>,
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLabel {
    pub page: usize,
    pub uv: Frame,
    pub size: [f32; 2],
    pub images: Vec<LabelImage>,
}

pub trait TextInk {
    fn glyphs(&mut self, label: &Label, frame: Frame) -> Option<Vec<PlacedGlyph>>;
    fn label(&mut self, label: &Label, frame: Frame, scale: f32) -> Option<PlacedLabel>;
    fn source(&mut self, uri: &str) -> Option<String>;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    pub list: Vec<Step>,
    pub boxes: Vec<f32>,
    pub pictures: Vec<f32>,
}

impl Steps {
    fn add(&mut self, layer: usize, bounds: Frame, ink: Ink, packed: &[f32]) {
        let data = if ink.is_box() {
            &mut self.boxes
        } else {
            &mut self.pictures
        };

        let first = (data.len() / packed.len()) as u32;

        data.extend_from_slice(packed);

        match self.list.last_mut() {
            Some(last) if last.layer == layer && last.ink.joins(&ink) => {
                last.count += 1;
                last.bounds = around(last.bounds, bounds);
            }
            _ => self.list.push(Step {
                layer,
                bounds,
                first,
                count: 1,
                ink,
            }),
        }
    }

    pub fn sources(&self) -> impl Iterator<Item = &str> {
        sources_of(&self.list)
    }
}

pub fn sources_of(steps: &[Step]) -> impl Iterator<Item = &str> {
    steps.iter().filter_map(|step| match &step.ink {
        Ink::Picture(source) => Some(source.as_str()),
        _ => None,
    })
}

fn around(left: Frame, right: Frame) -> Frame {
    let x = left[0].min(right[0]);
    let y = left[1].min(right[1]);

    [
        x,
        y,
        (left[0] + left[2]).max(right[0] + right[2]) - x,
        (left[1] + left[3]).max(right[1] + right[3]) - y,
    ]
}

pub fn intersect(clip: Option<Frame>, frame: Frame) -> Frame {
    let Some(clip) = clip else {
        return frame;
    };

    let left = clip[0].max(frame[0]);
    let top = clip[1].max(frame[1]);
    let right = (clip[0] + clip[2]).min(frame[0] + frame[2]);
    let bottom = (clip[1] + clip[3]).min(frame[1] + frame[3]);

    [left, top, (right - left).max(0.0), (bottom - top).max(0.0)]
}

pub fn shifted([x, y, width, height]: Frame, shift: [f32; 2]) -> Frame {
    [x + shift[0], y + shift[1], width, height]
}

pub fn layer_of(scroller: Option<usize>) -> usize {
    scroller.map_or(0, |index| index + 1)
}

pub fn place_layers(scrollers: &[Scroller], scrolled: &[Scrolled], scale: f32) -> Vec<Layer> {
    let snap = |value: f32| (value * scale + 0.5).floor() / scale;
    let mut layers = vec![Layer::default()];

    for (index, scroller) in scrollers.iter().enumerate() {
        let parent = layers
            .get(layer_of(scroller.parent))
            .copied()
            .unwrap_or_default();
        let viewport = shifted(scroller.viewport, parent.shift);
        let Scrolled {
            offset: [left, top],
            stretch,
        } = scrolled.get(index).copied().unwrap_or(Scrolled {
            offset: scroller.offset,
            stretch: [0.0; 2],
        });
        let mask = scroller.clip.map(|clip| Mask {
            frame: shifted(clip.frame, parent.shift),
            radii: clip.radii,
        });
        let seen = mask.map_or(viewport, |mask| intersect(Some(mask.frame), viewport));

        let seen = parent.stretch.map_or(seen, |around| around.place(seen));
        let own = (stretch != [0.0; 2]).then_some(Stretch {
            viewport,
            amount: stretch,
        });

        layers.push(Layer {
            shift: [snap(viewport[0] - left), snap(viewport[1] - top)],
            clip: Some(intersect(parent.clip, seen)),
            mask: mask.or(parent.mask),
            stretch: own.or(parent.stretch),
        });
    }

    layers
}

fn reach_of(shape: &Shape) -> Frame {
    let [x, y, width, height] = shape.frame;

    let turned = if shape.rotation % HALF_TURN == 0.0 {
        0.0
    } else {
        (width - height).abs() / 2.0
    };

    let extra = shape.blur + turned;

    [
        x - extra,
        y - extra,
        width + extra * 2.0,
        height + extra * 2.0,
    ]
}

fn has_box(shape: &Shape) -> bool {
    shape.fill[3] > 0.0
        || (shape.border > 0.0 && shape.border_color[3] > 0.0)
        || shape.gradient.is_some()
}

fn add_picture(
    steps: &mut Steps,
    text: &mut dyn TextInk,
    shape: &Shape,
    uri: &str,
    placing: &Placing,
) {
    if let Some(source) = text.source(uri) {
        steps.add(
            layer_of(shape.scroller),
            reach_of(shape),
            Ink::Picture(source),
            &packed_picture(shape, placing),
        );
    }
}

fn add_label(steps: &mut Steps, text: &mut dyn TextInk, shape: &Shape, label: &Label, scale: f32) {
    let layer = layer_of(shape.scroller);

    if let Some(glyphs) = text.glyphs(label, shape.frame) {
        for glyph in glyphs {
            let placing = Placing {
                frame: glyph.frame,
                uv: glyph.uv,
                mode: Mode::Glyph,
                tint: Some(glyph.color),
                radii: SQUARE,
            };

            steps.add(
                layer,
                glyph.frame,
                Ink::Glyphs,
                &packed_picture(shape, &placing),
            );
        }

        return;
    }

    let Some(placed) = text.label(label, shape.frame, scale) else {
        return;
    };

    let [x, y, ..] = shape.frame;

    let plain = Placing {
        frame: [x, y, placed.size[0], placed.size[1]],
        uv: placed.uv,
        mode: Mode::Label,
        tint: None,
        radii: SQUARE,
    };

    steps.add(
        layer,
        reach_of(shape),
        Ink::Label(placed.page),
        &packed_picture(shape, &plain),
    );

    for image in &placed.images {
        let placing = Placing {
            frame: shifted(image.frame, [x, y]),
            uv: WHOLE,
            mode: Mode::Contain,
            tint: image.tint,
            radii: SQUARE,
        };

        add_picture(steps, text, shape, &image.uri, &placing);
    }
}

pub fn steps(shapes: &[Shape], hidden: &[String], text: &mut dyn TextInk, scale: f32) -> Steps {
    let mut steps = Steps::default();
    let shown = shapes.iter().filter(|shape| {
        shape
            .field
            .as_ref()
            .is_none_or(|field| !hidden.contains(field))
    });

    for shape in shown {
        if has_box(shape) {
            let ink = if shape.hole { Ink::Hole } else { Ink::Box };

            steps.add(
                layer_of(shape.scroller),
                reach_of(shape),
                ink,
                &packed_shape(shape),
            );
        }

        if let Some(uri) = &shape.image {
            let placing = Placing {
                frame: shape.frame,
                uv: WHOLE,
                mode: shape.fit.into(),
                tint: shape.tint,
                radii: shape.radii,
            };

            add_picture(&mut steps, text, shape, uri, &placing);
        }

        if let Some(label) = &shape.label {
            add_label(&mut steps, text, shape, label, scale);
        }
    }

    steps
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scissor {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

pub fn scissor_of(layer: &Layer, size: [f32; 2], pixels: [u32; 2], scale: f32) -> Option<Scissor> {
    let screen = [0.0, 0.0, size[0], size[1]];
    let [x, y, width, height] = intersect(Some(screen), layer.clip.unwrap_or(screen));
    let left = ((x * scale).floor() as u32).min(pixels[0]);
    let top = ((y * scale).floor() as u32).min(pixels[1]);
    let right = (((x + width) * scale).ceil() as u32).min(pixels[0]);
    let bottom = (((y + height) * scale).ceil() as u32).min(pixels[1]);

    (right > left && bottom > top).then(|| Scissor {
        left,
        top,
        width: right - left,
        height: bottom - top,
    })
}

pub fn is_seen(step: &Step, layer: &Layer, size: [f32; 2]) -> bool {
    let screen = [0.0, 0.0, size[0], size[1]];
    let [_, _, width, height] = intersect(
        Some(layer.clip.unwrap_or(screen)),
        shifted(step.bounds, layer.shift),
    );

    width > 0.0 && height > 0.0
}
