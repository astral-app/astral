use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use super::{Frame, Tree, is_hidden, number, text, visible_children};

const MAX_RADIUS: f32 = 9999.0;
const DEFAULT_FONT_SIZE: f32 = 16.0;
const DEFAULT_TEXT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

#[derive(Debug, Serialize, PartialEq)]
pub struct Run {
    pub text: String,
    pub color: Option<[f32; 4]>,
    pub bold: bool,
    pub monospace: bool,
    pub background: Option<[f32; 4]>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Label {
    pub text: String,
    pub runs: Vec<Run>,
    pub color: [f32; 4],
    pub size: f32,
    pub weight: f32,
    pub line_height: Option<f32>,
    pub align: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Gradient {
    pub angle: f32,
    pub from: [f32; 4],
    pub to: [f32; 4],
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Shape {
    pub frame: Frame,
    pub fill: [f32; 4],
    pub radius: f32,
    pub border: f32,
    pub border_color: [f32; 4],
    pub label: Option<Label>,
    pub image: Option<String>,
    pub tint: Option<[f32; 4]>,
    pub gradient: Option<Gradient>,
    pub clip: Option<Frame>,
}

pub fn parse_color(value: &str) -> Option<[f32; 4]> {
    let hex = value.strip_prefix('#')?;
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    let alpha = match hex.len() {
        6 => 255,
        8 => channel(6)?,
        _ => return None,
    };

    Some([channel(0)?, channel(2)?, channel(4)?, alpha].map(|byte| f32::from(byte) / 255.0))
}

fn color(props: &Map<String, Value>, name: &str) -> Option<[f32; 4]> {
    text(props, name).and_then(parse_color)
}

fn faded(color: [f32; 4], opacity: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * opacity]
}

fn run(span: &Value, opacity: f32) -> Option<Run> {
    let span = span.as_object()?;
    let faded_color = |key: &str| color(span, key).map(|value| faded(value, opacity));

    Some(Run {
        text: text(span, "text").unwrap_or_default().to_owned(),
        color: faded_color("color"),
        bold: span.get("bold") == Some(&Value::Bool(true)),
        monospace: span.get("monospace") == Some(&Value::Bool(true)),
        background: faded_color("background"),
    })
}

fn runs(props: &Map<String, Value>, opacity: f32) -> Vec<Run> {
    if let Some(Value::Array(spans)) = props.get("spans") {
        return spans.iter().filter_map(|span| run(span, opacity)).collect();
    }

    vec![Run {
        text: text(props, "text")
            .or_else(|| text(props, "value"))
            .unwrap_or_default()
            .to_owned(),
        color: None,
        bold: false,
        monospace: text(props, "fontFamily") == Some("monospace"),
        background: None,
    }]
}

fn label(tree: &Tree, opacity: f32) -> Option<Label> {
    if tree.kind != "text" {
        return None;
    }

    let props = &tree.props;
    let runs = runs(props, opacity);
    let joined: String = runs.iter().map(|run| run.text.as_str()).collect();

    (!joined.is_empty()).then(|| Label {
        text: joined,
        runs,
        color: faded(color(props, "color").unwrap_or(DEFAULT_TEXT_COLOR), opacity),
        size: number(props, "fontSize").unwrap_or(DEFAULT_FONT_SIZE),
        weight: number(props, "fontWeight").unwrap_or(400.0),
        line_height: number(props, "lineHeight"),
        align: text(props, "textAlign").unwrap_or("left").to_owned(),
    })
}

fn fill(props: &Map<String, Value>) -> Option<[f32; 4]> {
    if props.contains_key("worklet") {
        return None;
    }

    color(props, "background").or_else(|| color(props, "bg"))
}

fn gradient(props: &Map<String, Value>, opacity: f32) -> Option<Gradient> {
    let gradient = props.get("backgroundGradient")?.as_object()?;
    let colors: Vec<[f32; 4]> = gradient
        .get("colors")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter_map(parse_color)
        .collect();
    let (from, to) = (*colors.first()?, *colors.last()?);

    (colors.len() >= 2).then(|| Gradient {
        angle: number(gradient, "angle").unwrap_or(0.0),
        from: faded(from, opacity),
        to: faded(to, opacity),
    })
}

fn is_media(tree: &Tree) -> bool {
    matches!(tree.kind.as_str(), "lottie" | "rive" | "player")
}

fn image(tree: &Tree) -> Option<String> {
    if tree.kind != "image" {
        return None;
    }

    text(&tree.props, "uri")
        .or_else(|| text(&tree.props, "src"))
        .map(str::to_owned)
}

fn shape(tree: &Tree, frame: Frame, opacity: f32, clip: Option<Frame>) -> Shape {
    let props = &tree.props;
    let border = number(props, "borderWidth").unwrap_or(0.0).max(0.0);

    Shape {
        frame,
        fill: faded(fill(props).unwrap_or_default(), opacity),
        radius: number(props, "radius")
            .unwrap_or(0.0)
            .clamp(0.0, MAX_RADIUS),
        border,
        border_color: faded(color(props, "borderColor").unwrap_or_default(), opacity),
        label: label(tree, opacity),
        image: image(tree),
        tint: color(props, "tint").map(|tint| faded(tint, opacity)),
        gradient: gradient(props, opacity),
        clip,
    }
}

fn visible(shape: &Shape) -> bool {
    shape.fill[3] > 0.0
        || (shape.border > 0.0 && shape.border_color[3] > 0.0)
        || shape.label.is_some()
        || shape.image.is_some()
        || shape.gradient.is_some()
}

fn child_path(parent: &str, index: usize) -> String {
    if parent.is_empty() {
        index.to_string()
    } else {
        format!("{parent}.{index}")
    }
}

fn scrolls(tree: &Tree) -> bool {
    matches!(tree.kind.as_str(), "list" | "scroll" | "hscroll")
}

fn intersect(clip: Option<Frame>, frame: Frame) -> Frame {
    let Some([x, y, width, height]) = clip else {
        return frame;
    };

    let left = x.max(frame[0]);
    let top = y.max(frame[1]);
    let right = (x + width).min(frame[0] + frame[2]);
    let bottom = (y + height).min(frame[1] + frame[3]);

    [left, top, (right - left).max(0.0), (bottom - top).max(0.0)]
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Scroller {
    pub path: String,
    pub viewport: Frame,
    pub offset: [f32; 2],
    pub max: [f32; 2],
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Target {
    pub path: String,
    pub id: Option<String>,
    pub frame: Frame,
    pub bounds: Frame,
    pub input: bool,
    pub media: bool,
}

#[derive(Debug, Serialize, PartialEq, Default)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
    pub scrollers: Vec<Scroller>,
    pub targets: Vec<Target>,
}

pub type Scrolls = BTreeMap<String, [f32; 2]>;

fn content_end(tree: &Tree, path: &str, frames: &BTreeMap<String, Frame>) -> [f32; 2] {
    (0..visible_children(tree).len())
        .filter_map(|index| frames.get(&child_path(path, index)))
        .fold([0.0f32, 0.0f32], |end, frame| {
            [
                end[0].max(frame[0] + frame[2]),
                end[1].max(frame[1] + frame[3]),
            ]
        })
}

fn scroll_range(
    tree: &Tree,
    path: &str,
    size: [f32; 2],
    frames: &BTreeMap<String, Frame>,
) -> [f32; 2] {
    let end = content_end(tree, path, frames);
    let range = [(end[0] - size[0]).max(0.0), (end[1] - size[1]).max(0.0)];

    if tree.kind == "hscroll" {
        [range[0], 0.0]
    } else {
        [0.0, range[1]]
    }
}

fn resting_offset(tree: &Tree, max: [f32; 2]) -> [f32; 2] {
    if tree.props.get("stickToEnd") == Some(&Value::Bool(true)) {
        max
    } else {
        [0.0, 0.0]
    }
}

struct Walk<'a> {
    frames: &'a BTreeMap<String, Frame>,
    scrolls: &'a Scrolls,
    drawing: Drawing,
}

impl Walk<'_> {
    fn scroll(&mut self, tree: &Tree, path: &str, frame: Frame, clip: Option<Frame>) -> [f32; 2] {
        let max = scroll_range(tree, path, [frame[2], frame[3]], self.frames);
        let wanted = self
            .scrolls
            .get(path)
            .copied()
            .unwrap_or_else(|| resting_offset(tree, max));
        let offset = [wanted[0].clamp(0.0, max[0]), wanted[1].clamp(0.0, max[1])];

        self.drawing.scrollers.push(Scroller {
            path: path.to_owned(),
            viewport: intersect(clip, frame),
            offset,
            max,
        });

        offset
    }

    fn target(&mut self, tree: &Tree, path: &str, frame: Frame, clip: Option<Frame>) {
        let id = text(&tree.props, "accessibilityId").map(str::to_owned);
        let input = tree.kind == "input";
        let media = is_media(tree);

        if id.is_some() || input || media {
            self.drawing.targets.push(Target {
                path: path.to_owned(),
                id,
                frame: intersect(clip, frame),
                bounds: frame,
                input,
                media,
            });
        }
    }

    fn node(
        &mut self,
        tree: &Tree,
        path: &str,
        origin: (f32, f32),
        opacity: f32,
        clip: Option<Frame>,
    ) {
        if is_hidden(tree) {
            return;
        }

        let Some(&[x, y, width, height]) = self.frames.get(path) else {
            return;
        };

        let at = (origin.0 + x, origin.1 + y);
        let frame = [at.0, at.1, width, height];
        let opacity = opacity
            * number(&tree.props, "opacity")
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
        let placed = shape(tree, frame, opacity, clip);

        if visible(&placed) {
            self.drawing.shapes.push(placed);
        }

        self.target(tree, path, frame, clip);

        let (inner, content) = if scrolls(tree) {
            let offset = self.scroll(tree, path, frame, clip);
            (
                Some(intersect(clip, frame)),
                (at.0 - offset[0], at.1 - offset[1]),
            )
        } else {
            (clip, at)
        };

        for (index, child) in visible_children(tree).iter().enumerate() {
            self.node(child, &child_path(path, index), content, opacity, inner);
        }
    }
}

pub fn draw_scrolled(tree: &Tree, frames: &BTreeMap<String, Frame>, scrolls: &Scrolls) -> Drawing {
    let mut walk = Walk {
        frames,
        scrolls,
        drawing: Drawing::default(),
    };
    walk.node(tree, "", (0.0, 0.0), 1.0, None);

    walk.drawing
}

pub fn draw(tree: &Tree, frames: &BTreeMap<String, Frame>) -> Vec<Shape> {
    draw_scrolled(tree, frames, &Scrolls::new()).shapes
}
