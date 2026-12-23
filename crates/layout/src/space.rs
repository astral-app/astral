use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Frame, number};

const EDGE_TOLERANCE: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Space {
    pub scale: f32,
    pub rotation: f32,
    size: [f32; 2],
    offset: [f32; 2],
}

impl Default for Space {
    fn default() -> Self {
        Self {
            scale: 1.0,
            rotation: 0.0,
            size: [0.0; 2],
            offset: [0.0; 2],
        }
    }
}

impl Space {
    fn turned(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.rotation.to_radians().sin_cos();

        [
            (x * cos - y * sin) * self.scale,
            (x * sin + y * cos) * self.scale,
        ]
    }

    fn center(&self) -> [f32; 2] {
        let [x, y] = self.turned(self.size.map(|side| side / 2.0));

        [self.offset[0] + x, self.offset[1] + y]
    }

    pub fn enter(&self, [x, y, width, height]: Frame, props: &Map<String, Value>) -> Self {
        let moved = |name: &str| number(props, name).unwrap_or(0.0);
        let [dx, dy] = self.turned([
            x + width / 2.0 + moved("translateX"),
            y + height / 2.0 + moved("translateY"),
        ]);
        let mut inner = Self {
            scale: self.scale * number(props, "scaleFactor").unwrap_or(1.0).max(0.0),
            rotation: self.rotation + moved("rotation"),
            size: [width, height],
            offset: [0.0; 2],
        };
        let [left, top] = inner.turned([width / 2.0, height / 2.0]);

        inner.offset = [self.offset[0] + dx - left, self.offset[1] + dy - top];
        inner
    }

    pub fn inset_from_top(&self, inset: f32) -> Self {
        let [x, y, width, _] = self.frame();
        let shrink = (width - inset * 2.0) / width.max(1.0);

        Self {
            scale: self.scale * shrink,
            offset: [x + inset, y],
            ..*self
        }
    }

    pub fn content(&self) -> Self {
        Self {
            rotation: 0.0,
            offset: [0.0; 2],
            ..*self
        }
    }

    pub fn frame(&self) -> Frame {
        let [x, y] = self.center();
        let [width, height] = self.size.map(|side| side * self.scale);

        [x - width / 2.0, y - height / 2.0, width, height]
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Clip {
    pub frame: Frame,
    pub radii: [f32; 4],
    pub hole: Option<Hole>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Hole {
    pub frame: Frame,
    pub radius: f32,
}

pub(crate) fn intersect(left: Frame, right: Frame) -> Frame {
    let x = left[0].max(right[0]);
    let y = left[1].max(right[1]);
    let end = [
        (left[0] + left[2]).min(right[0] + right[2]),
        (left[1] + left[3]).min(right[1] + right[3]),
    ];

    [x, y, (end[0] - x).max(0.0), (end[1] - y).max(0.0)]
}

fn corners([x, y, width, height]: Frame) -> [[f32; 2]; 4] {
    [
        [x, y],
        [x + width, y],
        [x + width, y + height],
        [x, y + height],
    ]
}

fn meets(left: [f32; 2], right: [f32; 2]) -> bool {
    (left[0] - right[0]).abs() < EDGE_TOLERANCE && (left[1] - right[1]).abs() < EDGE_TOLERANCE
}

fn numbers(value: &Value) -> Vec<f32> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .map(|number| number as f32)
        .collect()
}

fn hole(outline: &Value) -> Option<Hole> {
    let first = |name: &str| outline.get(name)?.as_array()?.first().map(numbers);

    if let Some([x, y, radius]) = first("holes").as_deref() {
        return Some(Hole {
            frame: [x - radius, y - radius, radius * 2.0, radius * 2.0],
            radius: *radius,
        });
    }

    match first("rects").as_deref() {
        Some([x, y, width, height, radius]) => Some(Hole {
            frame: [*x, *y, *width, *height],
            radius: *radius,
        }),
        _ => None,
    }
}

impl Clip {
    pub fn outline(outline: &Value, space: &Space) -> Self {
        let frame = space.frame();
        let scale = space.scale;
        let radius = if outline.get("circle") == Some(&Value::Bool(true)) {
            frame[2].min(frame[3]) / 2.0
        } else {
            outline
                .get("radius")
                .and_then(Value::as_f64)
                .map_or(0.0, |radius| radius as f32 * scale)
        };

        Self {
            frame,
            radii: [radius; 4],
            hole: hole(outline).map(|hole| Hole {
                frame: [
                    frame[0] + hole.frame[0] * scale,
                    frame[1] + hole.frame[1] * scale,
                    hole.frame[2] * scale,
                    hole.frame[3] * scale,
                ],
                radius: hole.radius * scale,
            }),
        }
    }

    pub fn seen(&self, frame: Frame) -> Frame {
        intersect(self.frame, frame)
    }

    pub fn merged(outer: Option<Self>, inner: Option<Self>) -> Option<Self> {
        let (Some(outer), Some(inner)) = (outer, inner) else {
            return inner.or(outer);
        };
        let frame = intersect(outer.frame, inner.frame);
        let seen = corners(frame);
        let (from_outer, from_inner) = (corners(outer.frame), corners(inner.frame));

        Some(Self {
            frame,
            radii: std::array::from_fn(|corner| {
                let radius = |clip: &Self, own: [[f32; 2]; 4]| {
                    if meets(own[corner], seen[corner]) {
                        clip.radii[corner]
                    } else {
                        0.0
                    }
                };

                radius(&outer, from_outer).max(radius(&inner, from_inner))
            }),
            hole: inner.hole.or(outer.hole),
        })
    }
}
