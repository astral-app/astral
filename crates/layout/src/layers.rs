use serde::Serialize;

use crate::Frame;
use crate::draw::{Drawing, Shape, is_visible};
use crate::space::intersect;

const MAX_PLANES: usize = 16;
const CELL: f32 = 4.0;
const OPAQUE: f32 = 0.999;
const TOLERANCE: f32 = 0.01;

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Waste {
    Covered { by: usize },
    Clipped,
    OffScreen,
    Clear,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Wasted {
    pub shape: usize,
    pub path: String,
    pub frame: Frame,
    pub why: Waste,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Heat {
    pub cell: f32,
    pub columns: usize,
    pub paints: Vec<u16>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Layers {
    pub planes: Vec<Vec<usize>>,
    pub paths: Vec<String>,
    pub wasted: Vec<Wasted>,
    pub overdraw: f32,
    pub heat: Heat,
}

struct Seen {
    placed: Frame,
    clipped: Frame,
    shown: Frame,
}

fn is_empty([_, _, width, height]: Frame) -> bool {
    width <= 0.0 || height <= 0.0
}

fn moved([x, y, width, height]: Frame, [across, down]: [f32; 2]) -> Frame {
    [x + across, y + down, width, height]
}

fn bounds(shape: &Shape) -> Frame {
    let [x, y, width, height] = shape.frame;
    let (sin, cos) = shape.rotation.to_radians().sin_cos();
    let wide = width * cos.abs() + height * sin.abs();
    let tall = width * sin.abs() + height * cos.abs();

    [
        x + (width - wide) / 2.0 - shape.blur,
        y + (height - tall) / 2.0 - shape.blur,
        wide + shape.blur * 2.0,
        tall + shape.blur * 2.0,
    ]
}

fn seen(drawing: &Drawing, shape: &Shape, screen: Frame, offsets: &[[f32; 2]]) -> Seen {
    let mut placed = bounds(shape);
    let mut clipped = shape.clip.map_or(placed, |clip| clip.seen(placed));
    let mut inside = shape.scroller;

    while let Some((index, area)) =
        inside.and_then(|index| Some((index, drawing.scrollers.get(index)?)))
    {
        let offset = offsets.get(index).copied().unwrap_or(area.offset);
        let shift = [area.viewport[0] - offset[0], area.viewport[1] - offset[1]];

        placed = moved(placed, shift);
        clipped = intersect(moved(clipped, shift), area.viewport);
        clipped = area.clip.map_or(clipped, |clip| clip.seen(clipped));
        inside = area.parent;
    }

    Seen {
        placed,
        clipped,
        shown: intersect(clipped, screen),
    }
}

fn solid_part(shape: &Shape, shown: Frame, placed: Frame) -> Option<Frame> {
    let is_solid = shape.fill[3] * shape.opacity >= OPAQUE
        && shape.blur == 0.0
        && shape.rotation == 0.0
        && !shape.hole
        && shape.clip.is_none_or(|clip| clip.hole.is_none());

    if !is_solid {
        return None;
    }

    let round = |radii: [f32; 4]| radii.into_iter().fold(0.0, f32::max);
    let shrunk = |[x, y, width, height]: Frame, by: f32| {
        [x + by, y + by, width - by * 2.0, height - by * 2.0]
    };
    let own = intersect(shown, shrunk(placed, round(shape.radii)));
    let cut = shape.clip.map_or(0.0, |clip| round(clip.radii));

    Some(if cut > 0.0 { shrunk(own, cut) } else { own }).filter(|part| !is_empty(*part))
}

fn contains(outer: Frame, inner: Frame) -> bool {
    outer[0] <= inner[0] + TOLERANCE
        && outer[1] <= inner[1] + TOLERANCE
        && outer[0] + outer[2] >= inner[0] + inner[2] - TOLERANCE
        && outer[1] + outer[3] >= inner[1] + inner[3] - TOLERANCE
}

fn planes(seen: &[Seen]) -> Vec<Vec<usize>> {
    let mut planes: Vec<Vec<usize>> = Vec::new();

    for (index, shape) in seen.iter().enumerate() {
        if is_empty(shape.shown) {
            continue;
        }

        let above = planes
            .iter()
            .rposition(|plane| {
                plane
                    .iter()
                    .any(|below| !is_empty(intersect(seen[*below].shown, shape.shown)))
            })
            .map_or(0, |plane| (plane + 1).min(MAX_PLANES - 1));

        if above == planes.len() {
            planes.push(Vec::new());
        }

        planes[above].push(index);
    }

    planes
}

fn waste(shape: &Shape, seen: &Seen, cover: impl FnOnce() -> Option<usize>) -> Option<Waste> {
    if !is_visible(shape) {
        Some(Waste::Clear)
    } else if is_empty(seen.shown) {
        Some(if is_empty(seen.clipped) && !is_empty(seen.placed) {
            Waste::Clipped
        } else {
            Waste::OffScreen
        })
    } else {
        cover().map(|by| Waste::Covered { by })
    }
}

fn heat(seen: &[Seen], [width, height]: [f32; 2]) -> Heat {
    let columns = (width / CELL).ceil() as usize;
    let rows = (height / CELL).ceil() as usize;
    let mut paints = vec![0u16; columns * rows];

    for shape in seen.iter().filter(|shape| !is_empty(shape.shown)) {
        let [x, y, wide, tall] = shape.shown;
        let first = |at: f32| (at / CELL).round() as usize;
        let across = first(x)..first(x + wide).min(columns);

        for row in first(y)..first(y + tall).min(rows) {
            for cell in &mut paints[row * columns..][across.clone()] {
                *cell = cell.saturating_add(1);
            }
        }
    }

    Heat {
        cell: CELL,
        columns,
        paints,
    }
}

pub fn layers(drawing: &Drawing, size: [f32; 2], offsets: &[[f32; 2]]) -> Layers {
    let screen = [0.0, 0.0, size[0], size[1]];
    let shapes = &drawing.shapes;
    let seen: Vec<Seen> = shapes
        .iter()
        .map(|shape| seen(drawing, shape, screen, offsets))
        .collect();
    let solid: Vec<Option<Frame>> = shapes
        .iter()
        .zip(&seen)
        .map(|(shape, seen)| solid_part(shape, seen.shown, seen.placed))
        .collect();
    let covered_by = |index: usize| {
        (index + 1..shapes.len())
            .find(|above| solid[*above].is_some_and(|solid| contains(solid, seen[index].shown)))
    };
    let wasted = shapes
        .iter()
        .enumerate()
        .filter_map(|(index, shape)| {
            Some(Wasted {
                shape: index,
                path: shape.path.clone(),
                frame: seen[index].shown,
                why: waste(shape, &seen[index], || covered_by(index))?,
            })
        })
        .collect();
    let heat = heat(&seen, size);
    let painted: f32 = heat.paints.iter().map(|paints| f32::from(*paints)).sum();

    Layers {
        planes: planes(&seen),
        paths: shapes.iter().map(|shape| shape.path.clone()).collect(),
        wasted,
        overdraw: painted / heat.paints.len().max(1) as f32,
        heat,
    }
}
