use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::presentation;
use super::space::{Clip, Space};
use super::targets::touch_slop;
use super::{Frame, Tree, edges, is_hidden, number, text, visible_children};

const CONTROLS: [&str; 5] = ["button", "link", "radio", "switch", "tab"];
const MAX_RADIUS: f32 = 9999.0;
const LINE_SPACING: f32 = 1.25;

/// Before the address of a picture that is drawn out of focus.
pub const BLURRED: &str = "blurred:";

const EMOJI: &str = "emoji://";
const BOLD: f32 = 700.0;
const DEFAULT_FONT_SIZE: f32 = 16.0;
const DEFAULT_TEXT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const MAX_STOPS: usize = 4;
const TO_BOTTOM: f32 = 180.0;
const TO_RIGHT: f32 = 90.0;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Run {
    pub text: String,
    pub color: Option<[f32; 4]>,
    pub weight: Option<f32>,
    pub scale: f32,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub monospace: bool,
    pub background: Option<[f32; 4]>,
    pub chip: Option<Chip>,
    pub advance: Option<f32>,
    pub emoji: Option<Emoji>,
    pub image: Option<RunImage>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Emoji {
    pub size: f32,
    pub width: f32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Chip {
    pub height: Option<f32>,
    pub radius: f32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct RunImage {
    pub uri: String,
    pub size: Option<f32>,
    pub tint: Option<[f32; 4]>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Label {
    pub text: String,
    pub runs: Vec<Run>,
    pub color: [f32; 4],
    pub size: f32,
    pub weight: f32,
    pub line_height: Option<f32>,
    pub max_lines: Option<u32>,
    pub indent: f32,
    pub align: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Gradient {
    pub angle: f32,
    pub stops: Vec<Stop>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Stop {
    pub at: f32,
    pub color: [f32; 4],
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Shape {
    pub frame: Frame,
    pub rotation: f32,
    pub fill: [f32; 4],
    pub radii: [f32; 4],
    pub border: f32,
    pub border_sides: [bool; 4],
    pub border_color: [f32; 4],
    pub blur: f32,
    pub label: Option<Label>,
    pub image: Option<String>,
    pub fit: Fit,
    pub opacity: f32,
    pub tint: Option<[f32; 4]>,
    pub gradient: Option<Gradient>,
    pub clip: Option<Clip>,
    pub scroller: Option<usize>,
    pub field: Option<String>,
    pub hole: bool,
    #[serde(skip)]
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Stretch,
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

fn argb(packed: u64) -> [f32; 4] {
    [16, 8, 0, 24].map(|shift| f32::from((packed >> shift) as u8) / 255.0)
}

fn color_of(value: &Value) -> Option<[f32; 4]> {
    match value {
        Value::String(text) => parse_color(text),
        Value::Number(packed) => packed.as_u64().map(argb),
        _ => None,
    }
}

fn color(props: &Map<String, Value>, name: &str) -> Option<[f32; 4]> {
    props.get(name).and_then(color_of)
}

fn faded(color: [f32; 4], opacity: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * opacity]
}

fn is_set(props: &Map<String, Value>, name: &str) -> bool {
    props.get(name) == Some(&Value::Bool(true))
}

fn run_weight(span: &Map<String, Value>) -> Option<f32> {
    number(span, "weight").or_else(|| is_set(span, "bold").then_some(BOLD))
}

fn emoji(span: &Map<String, Value>, scale: f32) -> Option<Emoji> {
    let image = span.get("image")?.as_object()?;
    let shown =
        is_set(image, "emoji") || text(image, "uri").is_some_and(|uri| uri.starts_with(EMOJI));
    let size = number(image, "size").filter(|_| shown)?;

    Some(Emoji {
        size: size * scale,
        width: number(image, "width").unwrap_or(size) * scale,
    })
}

fn run(span: &Value, opacity: f32, scale: f32) -> Option<Run> {
    let span = span.as_object()?;
    let faded_color = |key: &str| color(span, key).map(|value| faded(value, opacity));
    let points = |key: &str| number(span, key).map(|value| value * scale);

    Some(Run {
        text: text(span, "text").unwrap_or_default().to_owned(),
        color: faded_color("color"),
        weight: run_weight(span),
        scale: number(span, "scale").unwrap_or(1.0),
        italic: is_set(span, "italic"),
        underline: is_set(span, "underline"),
        strike: is_set(span, "strike"),
        monospace: is_set(span, "monospace")
            || is_set(span, "code")
            || text(span, "fontFamily") == Some("monospace"),
        background: faded_color("background").or_else(|| faded_color("bg")),
        chip: points("bgRadius").map(|radius| Chip {
            height: points("bgHeight"),
            radius,
        }),
        advance: points("advance"),
        emoji: emoji(span, scale),
        image: span
            .get("image")
            .and_then(|image| span_image(image, opacity, scale)),
    })
}

fn span_image(image: &Value, opacity: f32, scale: f32) -> Option<RunImage> {
    let props = image.as_object();
    let uri = image
        .as_str()
        .or_else(|| props.and_then(|props| text(props, "uri")))
        .filter(|uri| !uri.starts_with(EMOJI))?;

    Some(RunImage {
        uri: uri.to_owned(),
        size: props
            .and_then(|props| number(props, "size"))
            .map(|size| size * scale),
        tint: props
            .and_then(|props| color(props, "tint"))
            .map(|tint| faded(tint, opacity)),
    })
}

fn plain(text: &str, monospace: bool) -> Run {
    Run {
        text: text.to_owned(),
        color: None,
        weight: None,
        scale: 1.0,
        italic: false,
        underline: false,
        strike: false,
        monospace,
        background: None,
        chip: None,
        advance: None,
        emoji: None,
        image: None,
    }
}

fn runs(props: &Map<String, Value>, opacity: f32, scale: f32) -> Vec<Run> {
    if let Some(Value::Array(spans)) = props.get("spans") {
        return spans
            .iter()
            .filter_map(|span| run(span, opacity, scale))
            .collect();
    }

    let shown = text(props, "text")
        .or_else(|| text(props, "value"))
        .unwrap_or_default();

    vec![plain(shown, text(props, "fontFamily") == Some("monospace"))]
}

fn label(tree: &Tree, opacity: f32, scale: f32) -> Option<Label> {
    if tree.kind != "text" {
        return None;
    }

    let props = &tree.props;
    let runs = runs(props, opacity, scale);
    let joined: String = runs.iter().map(|run| run.text.as_str()).collect();

    let drawn = !joined.is_empty() || runs.iter().any(|run| run.image.is_some());

    drawn.then(|| Label {
        text: joined,
        runs,
        color: faded(color(props, "color").unwrap_or(DEFAULT_TEXT_COLOR), opacity),
        size: number(props, "fontSize").unwrap_or(DEFAULT_FONT_SIZE) * scale,
        weight: number(props, "fontWeight").unwrap_or(400.0),
        line_height: number(props, "lineHeight").map(|height| height * scale),
        max_lines: number(props, "maxLines")
            .filter(|lines| *lines >= 1.0)
            .map(|lines| lines as u32),
        indent: number(props, "firstLineIndent").unwrap_or(0.0) * scale,
        align: text(props, "textAlign").unwrap_or("left").to_owned(),
    })
}

fn field_label(tree: &Tree, opacity: f32, scale: f32) -> Option<Label> {
    let props = &tree.props;
    let filled = text(props, "value").filter(|value| !value.is_empty());
    let shown = filled.or_else(|| text(props, "placeholder"))?;

    let ink = if filled.is_some() {
        color(props, "color")
    } else {
        color(props, "placeholderColor")
    };

    let mut styled = props.clone();

    styled.insert("text".to_owned(), shown.into());

    let held = Tree {
        kind: "text".to_owned(),
        props: styled,
        children: Vec::new(),
    };

    label(&held, opacity, scale).map(|label| Label {
        max_lines: filled.is_none().then_some(1),
        color: faded(ink.unwrap_or(DEFAULT_TEXT_COLOR), opacity),
        ..label
    })
}

fn collect_labels(tree: &Tree, path: String, found: &mut BTreeMap<String, Label>) {
    if is_hidden(tree) {
        return;
    }

    let shown = if tree.kind == "input" {
        field_label(tree, 1.0, 1.0)
    } else {
        label(tree, 1.0, 1.0)
    };

    for (index, child) in visible_children(tree).iter().enumerate() {
        collect_labels(child, child_path(&path, index), found);
    }

    if let Some(label) = shown {
        found.insert(path, label);
    }
}

pub fn labels(tree: &Tree) -> BTreeMap<String, Label> {
    let mut found = BTreeMap::new();

    collect_labels(tree, String::new(), &mut found);
    found
}

fn inset(frame: Frame, quad: [f32; 4], scale: f32) -> Frame {
    let [left, top, right, bottom] = quad.map(|edge| edge * scale);

    [
        frame[0] + left,
        frame[1] + top,
        (frame[2] - left - right).max(0.0),
        (frame[3] - top - bottom).max(0.0),
    ]
}

fn centred([x, y, width, height]: Frame, line: f32) -> Frame {
    let above = ((height - line) / 2.0).max(0.0);

    [x, y + above, width, height - above]
}

fn floats_on_worklet(props: &Map<String, Value>) -> bool {
    props.contains_key("worklet") && props.get("absolute") == Some(&Value::Bool(true))
}

fn is_animated_dimmer(props: &Map<String, Value>) -> bool {
    floats_on_worklet(props) && text(props, "pointerEvents") == Some("none")
}

fn is_leading_fade(props: &Map<String, Value>) -> bool {
    floats_on_worklet(props)
        && text(props, "gravity") == Some("start")
        && props.contains_key("backgroundGradient")
}

fn fill(props: &Map<String, Value>) -> Option<[f32; 4]> {
    if is_animated_dimmer(props) {
        return None;
    }

    color(props, "background").or_else(|| color(props, "bg"))
}

fn sampled(mut stops: Vec<Stop>) -> Vec<Stop> {
    while stops.len() > MAX_STOPS {
        stops.remove(stops.len() - 2);
    }

    stops
}

fn gradient(props: &Map<String, Value>, opacity: f32) -> Option<Gradient> {
    if is_leading_fade(props) {
        return None;
    }

    let value = props.get("backgroundGradient")?;
    let colors = value.get("colors").unwrap_or(value).as_array()?;
    let positions = value.get("positions").and_then(Value::as_array);
    let last = colors.len().checked_sub(1).filter(|last| *last > 0)? as f32;
    let stops: Vec<Stop> = colors
        .iter()
        .enumerate()
        .filter_map(|(index, value)| {
            let at = positions
                .and_then(|positions| positions.get(index)?.as_f64())
                .map_or(index as f32 / last, |at| at as f32);

            color_of(value).map(|color| Stop {
                at,
                color: faded(color, opacity),
            })
        })
        .collect();
    let across = text(props, "backgroundGradientAxis") == Some("horizontal");

    let angle = match value.get("angle").and_then(Value::as_f64) {
        Some(angle) => angle as f32,
        None if across => TO_RIGHT,
        None => TO_BOTTOM,
    };

    (stops.len() >= 2).then(|| Gradient {
        angle,
        stops: sampled(stops),
    })
}

fn is_media(tree: &Tree) -> bool {
    matches!(tree.kind.as_str(), "lottie" | "rive" | "player" | "shader")
}

fn window(tree: &Tree, space: &Space, scroller: Option<usize>) -> Option<Shape> {
    matches!(tree.kind.as_str(), "player" | "shader").then(|| Shape {
        radii: radii(&tree.props, space.scale),
        rotation: space.rotation,
        hole: true,
        ..block(space.frame(), [1.0; 4], 0.0, scroller)
    })
}

pub(crate) fn blurs(props: &Map<String, Value>) -> bool {
    number(props, "contentBlur").is_some_and(|radius| radius > 0.0)
}

fn image(tree: &Tree) -> Option<String> {
    if tree.kind != "image" {
        return None;
    }

    let uri = text(&tree.props, "uri").or_else(|| text(&tree.props, "src"))?;

    Some(if blurs(&tree.props) {
        format!("{BLURRED}{uri}")
    } else {
        uri.to_owned()
    })
}

fn fit(props: &Map<String, Value>) -> Fit {
    match text(props, "scale") {
        Some("fit") => Fit::Contain,
        Some("stretch") => Fit::Stretch,
        _ => Fit::Cover,
    }
}

fn radii(props: &Map<String, Value>, scale: f32) -> [f32; 4] {
    let shared = number(props, "radius").unwrap_or(0.0);

    [
        "radiusTopLeft",
        "radiusTopRight",
        "radiusBottomRight",
        "radiusBottomLeft",
    ]
    .map(|corner| {
        number(props, corner)
            .unwrap_or(shared)
            .clamp(0.0, MAX_RADIUS)
            * scale
    })
}

pub(crate) fn border_sides(props: &Map<String, Value>) -> [bool; 4] {
    edges(props.get("borderSides")).map_or([true; 4], |[top, right, bottom, left]| {
        [left, top, right, bottom].map(|side| side > 0.0)
    })
}

const SLIDER_TRACK: f32 = 6.0;
const SLIDER_THUMB: [f32; 2] = [38.0, 24.0];
const SLIDER_DONE: [f32; 4] = [0.345, 0.396, 0.949, 1.0];
const SLIDER_LEFT: [f32; 4] = [0.47, 0.47, 0.50, 0.36];
const SLIDER_THUMB_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

fn slider(tree: &Tree, space: &Space, opacity: f32, scroller: Option<usize>) -> [Shape; 3] {
    let [x, y, width, height] = space.frame();
    let scale = space.scale;
    let steps = number(&tree.props, "steps").unwrap_or(1.0).max(1.0);
    let share = (number(&tree.props, "value").unwrap_or(0.0) / steps).clamp(0.0, 1.0);
    let [thumb_width, thumb_height] = SLIDER_THUMB.map(|side| side * scale);
    let track = SLIDER_TRACK * scale;
    let middle = y + height / 2.0;
    let left = share * (width - thumb_width).max(0.0);

    let bar = |width: f32, color| {
        block(
            [x, middle - track / 2.0, width, track],
            faded(color, opacity),
            track / 2.0,
            scroller,
        )
    };

    [
        bar(
            width,
            color(&tree.props, "maxTrackTint").unwrap_or(SLIDER_LEFT),
        ),
        bar(
            left + thumb_width / 2.0,
            color(&tree.props, "minTrackTint").unwrap_or(SLIDER_DONE),
        ),
        block(
            [
                x + left,
                middle - thumb_height / 2.0,
                thumb_width,
                thumb_height,
            ],
            faded(SLIDER_THUMB_COLOR, opacity),
            thumb_height / 2.0,
            scroller,
        ),
    ]
}

fn shape(tree: &Tree, space: &Space, opacity: f32, scroller: Option<usize>) -> Shape {
    let props = &tree.props;
    let scale = space.scale;

    Shape {
        frame: space.frame(),
        rotation: space.rotation,
        fill: faded(fill(props).unwrap_or_default(), opacity),
        radii: radii(props, scale),
        border: number(props, "borderWidth").unwrap_or(0.0).max(0.0) * scale,
        border_sides: border_sides(props),
        border_color: faded(color(props, "borderColor").unwrap_or_default(), opacity),
        blur: 0.0,
        label: label(tree, opacity, scale),
        image: image(tree),
        fit: fit(props),
        opacity,
        tint: color(props, "tint").map(|tint| faded(tint, opacity)),
        gradient: gradient(props, opacity),
        clip: None,
        scroller,
        field: None,
        hole: false,
        path: String::new(),
    }
}

fn block(frame: Frame, fill: [f32; 4], radius: f32, scroller: Option<usize>) -> Shape {
    Shape {
        frame,
        rotation: 0.0,
        fill,
        radii: [radius; 4],
        border: 0.0,
        border_sides: [true; 4],
        border_color: [0.0; 4],
        blur: 0.0,
        label: None,
        image: None,
        fit: Fit::Cover,
        opacity: 1.0,
        tint: None,
        gradient: None,
        clip: None,
        scroller,
        field: None,
        hole: false,
        path: String::new(),
    }
}

fn shadow(tree: &Tree, cast_by: &Shape, scale: f32) -> Option<Shape> {
    let shadow = tree.props.get("shadow")?.as_object()?;
    let amount = |name: &str| number(shadow, name).unwrap_or(0.0);
    let strength = amount("opacity") * cast_by.opacity;
    let [x, y, width, height] = cast_by.frame;
    let frame = [
        x + amount("offsetX") * scale,
        y + amount("offsetY") * scale,
        width,
        height,
    ];
    let color = color(shadow, "color").unwrap_or([0.0, 0.0, 0.0, 1.0]);

    (strength > 0.0).then(|| Shape {
        radii: cast_by.radii,
        rotation: cast_by.rotation,
        blur: (amount("radius") * scale).max(0.5),
        ..block(frame, faded(color, strength), 0.0, cast_by.scroller)
    })
}

pub(crate) fn is_visible(shape: &Shape) -> bool {
    shape.opacity > 0.0
        && (shape.fill[3] > 0.0
            || (shape.border > 0.0 && shape.border_color[3] > 0.0)
            || shape.label.is_some()
            || shape.image.is_some()
            || shape.gradient.is_some())
}

fn own_clip(tree: &Tree, space: &Space) -> Option<Clip> {
    let outline = tree.props.get("clipOutline");

    if let Some(outline) = outline {
        return Some(Clip::outline(outline, space));
    }

    (tree.props.get("clip") == Some(&Value::Bool(true))).then(|| Clip {
        frame: space.frame(),
        radii: radii(&tree.props, space.scale),
        hole: None,
    })
}

fn listens(tree: &Tree) -> bool {
    let pressed = |events: &Vec<Value>| {
        events
            .iter()
            .any(|event| event == "press" || event == "longPress" || event == "linkPress")
    };

    tree.props.get("rowActions") == Some(&Value::Bool(true))
        || tree
            .props
            .get("on")
            .and_then(Value::as_array)
            .is_some_and(pressed)
}

fn is_control(tree: &Tree) -> bool {
    text(&tree.props, "role").is_some_and(|role| CONTROLS.contains(&role))
}

fn speaks(tree: &Tree) -> bool {
    let says = |name| text(&tree.props, name).is_some_and(|value| !value.trim().is_empty());

    says("accessibilityLabel")
        || (says("role") && !tree.children.is_empty())
        || (tree.kind == "text"
            && (says("text") || tree.props.get("spans").is_some_and(Value::is_array)))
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

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Scroller {
    pub path: String,
    pub parent: Option<usize>,
    pub order: usize,
    pub viewport: Frame,
    pub clip: Option<Clip>,
    pub offset: [f32; 2],
    pub max: [f32; 2],
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Target {
    pub path: String,
    pub id: Option<String>,
    pub scroller: Option<usize>,
    pub order: usize,
    pub frame: Frame,
    pub slop: [f32; 4],
    pub input: bool,
    pub media: bool,
    pub reading: bool,
    pub unseen: bool,
    pub scrim: bool,
    pub sheet: Option<Sheet>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Sheet {
    pub frame: Frame,
    pub radii: [f32; 4],
    pub dim: Option<[f32; 4]>,
}

#[derive(Debug, Serialize, PartialEq, Default)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
    pub scrollers: Vec<Scroller>,
    pub targets: Vec<Target>,
}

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
    let [_, _, right, bottom] = edges(tree.props.get("padding")).unwrap_or_default();
    let range = [
        (end[0] + right - size[0]).max(0.0),
        (end[1] + bottom - size[1]).max(0.0),
    ];

    if tree.kind == "hscroll" {
        [range[0], 0.0]
    } else {
        [0.0, range[1]]
    }
}

fn shown_page(tree: &Tree) -> Option<f32> {
    let index = tree.props.get("page")?.get("index")?.as_u64()?;

    (tree.kind == "hscroll").then_some(index as f32)
}

fn resting_offset(tree: &Tree, width: f32, max: [f32; 2]) -> [f32; 2] {
    if tree.props.get("stickToEnd") == Some(&Value::Bool(true)) {
        max
    } else if let Some(page) = shown_page(tree) {
        [(page * width).min(max[0]), 0.0]
    } else {
        [0.0, 0.0]
    }
}

#[derive(Clone)]
struct Held {
    opacity: f32,
    scroller: Option<usize>,
    clip: Option<Clip>,
    touch: bool,
    heard: bool,
}

struct Raised<'a> {
    tree: &'a Tree,
    path: String,
    space: Space,
    opacity: f32,
}

struct Walk<'a> {
    frames: &'a BTreeMap<String, Frame>,
    drawing: Drawing,
    raised: Vec<Raised<'a>>,
    banners: Vec<Raised<'a>>,
    inspected: bool,
}

fn stacking(children: &[Tree]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..children.len()).collect();
    let level = |index: &usize| number(&children[*index].props, "zIndex").unwrap_or(0.0);

    order.sort_by(|left, right| level(left).total_cmp(&level(right)));
    order
}

impl<'a> Walk<'a> {
    fn order(&self) -> usize {
        self.drawing.scrollers.len() + self.drawing.targets.len()
    }

    fn scroll(&mut self, tree: &Tree, path: &str, space: &Space, held: &Held) -> usize {
        let frame = space.frame();
        let [_, _, width, height] = self.frames[path];
        let max = scroll_range(tree, path, [width, height], self.frames)
            .map(|distance| distance * space.scale);
        let order = self.order();

        self.drawing.scrollers.push(Scroller {
            path: path.to_owned(),
            parent: held.scroller,
            order,
            viewport: frame,
            clip: held.clip,
            offset: resting_offset(tree, width * space.scale, max),
            max,
        });

        self.drawing.scrollers.len() - 1
    }

    fn target(&mut self, tree: &Tree, path: &str, space: &Space, held: &Held, painted: bool) {
        let frame = match held.clip {
            Some(clip) => clip.seen(space.frame()),
            None => space.frame(),
        };

        let id = text(&tree.props, "accessibilityId").map(str::to_owned);
        let input = tree.kind == "input";
        let media = is_media(tree);
        let order = self.order();
        let is_keyed = text(&tree.props, "key").is_some();
        let reachable = held.touch
            && (id.is_some() || is_keyed || input || media || listens(tree) || is_control(tree));
        let seen = held.opacity > 0.0 && (painted || input || media);
        let wanted = reachable || (self.inspected && seen);
        let read = held.opacity > 0.0 && !held.heard && speaks(tree);

        if (wanted || read) && frame[2] > 0.0 && frame[3] > 0.0 {
            self.drawing.targets.push(Target {
                path: path.to_owned(),
                id,
                scroller: held.scroller,
                order,
                frame: if input || media { space.frame() } else { frame },
                slop: touch_slop(&tree.props).map(|edge| edge * space.scale),
                input,
                media,
                reading: !wanted,
                unseen: self.inspected && !seen,
                scrim: false,
                sheet: None,
            });
        }
    }

    fn field(&mut self, tree: &Tree, path: &str, space: &Space, held: &Held) {
        let padding = edges(tree.props.get("padding")).unwrap_or_default();
        let frame = inset(space.frame(), padding, space.scale);

        if let Some(label) = field_label(tree, held.opacity, space.scale) {
            let line = label.line_height.unwrap_or(label.size * LINE_SPACING);
            let several = label.max_lines != Some(1)
                || tree.props.get("multiline") == Some(&Value::Bool(true));
            let wraps = several && frame[3] >= line * 2.0;
            let frame = if wraps { frame } else { centred(frame, line) };
            self.drawing.shapes.push(Shape {
                label: Some(label),
                clip: held.clip,
                field: Some(path.to_owned()),
                ..block(frame, [0.0; 4], 0.0, held.scroller)
            });
        }
    }

    fn paint(&mut self, tree: &Tree, space: &Space, held: &Held, clip: Option<Clip>) {
        let placed = shape(tree, space, held.opacity, held.scroller);

        if let Some(shadow) = shadow(tree, &placed, space.scale).filter(|_| is_visible(&placed)) {
            self.drawing.shapes.push(Shape {
                clip: held.clip,
                ..shadow
            });
        }

        if let Some(window) = window(tree, space, held.scroller) {
            self.drawing.shapes.push(Shape { clip, ..window });
        }

        if !is_visible(&placed) {
            return;
        }

        let padding = edges(tree.props.get("padding"))
            .filter(|quad| placed.label.is_some() && quad.iter().any(|edge| *edge != 0.0));

        let Some(padding) = padding else {
            self.drawing.shapes.push(Shape { clip, ..placed });
            return;
        };

        let words = Shape {
            frame: inset(placed.frame, padding, space.scale),
            rotation: placed.rotation,
            label: placed.label.clone(),
            opacity: placed.opacity,
            clip,
            ..block(placed.frame, [0.0; 4], 0.0, placed.scroller)
        };

        let behind = Shape {
            label: None,
            clip,
            ..placed
        };

        if is_visible(&behind) {
            self.drawing.shapes.push(behind);
        }

        self.drawing.shapes.push(words);
    }

    fn children(&mut self, tree: &'a Tree, path: &str, space: &Space, held: &Held) {
        let children = visible_children(tree);

        for index in stacking(children) {
            self.node(&children[index], &child_path(path, index), space, held);
        }
    }

    fn sign(&mut self, from: usize, path: &str) {
        for shape in &mut self.drawing.shapes[from..] {
            path.clone_into(&mut shape.path);
        }
    }

    fn on_screen(&self, frame: Frame, scroller: Option<usize>) -> Frame {
        let [mut x, mut y, width, height] = frame;
        let mut inside = scroller;

        while let Some(area) = inside.and_then(|index| self.drawing.scrollers.get(index)) {
            x += area.viewport[0] - area.offset[0];
            y += area.viewport[1] - area.offset[1];
            inside = area.parent;
        }

        [x, y, width, height]
    }

    fn node(&mut self, tree: &'a Tree, path: &str, parent: &Space, held: &Held) {
        let Some(&frame) = self.frames.get(path).filter(|_| !is_hidden(tree)) else {
            return;
        };

        if presentation::is_popover(tree) {
            let anchor = self.on_screen(parent.frame(), held.scroller);
            let screen = self.frames.get("").copied().unwrap_or_default();
            let [x, y] = presentation::beside(tree, anchor, [frame[2], frame[3]], screen);
            let place = [x, y, frame[2], frame[3]];

            self.raised.push(Raised {
                tree,
                path: path.to_owned(),
                space: Space::default().enter(place, &Map::new()),
                opacity: held.opacity,
            });
            return;
        }

        let space = parent.enter(frame, &tree.props);
        let opacity = held.opacity
            * number(&tree.props, "opacity")
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);

        if presentation::is_banner(tree) && !path.is_empty() {
            self.banners.push(Raised {
                tree,
                path: path.to_owned(),
                space,
                opacity,
            });
            return;
        }

        if presentation::sheet_top(tree).is_some() && !path.is_empty() {
            self.raised.push(Raised {
                tree,
                path: path.to_owned(),
                space,
                opacity,
            });
            return;
        }

        self.inside(
            tree,
            path,
            &space,
            &Held {
                opacity,
                ..held.clone()
            },
        );
    }

    fn inside(&mut self, tree: &'a Tree, path: &str, space: &Space, held: &Held) {
        let events = text(&tree.props, "pointerEvents").unwrap_or("auto");
        let own = own_clip(tree, space);
        let clip = Clip::merged(held.clip, own);
        let outlined = tree.props.contains_key("clipOutline");

        let outside = Held {
            touch: held.touch && !matches!(events, "none" | "box-none"),
            ..held.clone()
        };

        let before = self.drawing.shapes.len();
        self.paint(tree, space, held, if outlined { clip } else { held.clip });
        let painted = self.drawing.shapes.len() > before;
        self.target(tree, path, space, &outside, painted);

        if tree.kind == "input" {
            self.field(tree, path, space, held);
        }

        if tree.kind == "slider" {
            for part in slider(tree, space, held.opacity, held.scroller) {
                self.drawing.shapes.push(Shape {
                    clip: held.clip,
                    ..part
                });
            }
        }

        self.sign(before, path);

        let mut within = Held {
            clip,
            touch: held.touch && !matches!(events, "none" | "box-only"),
            heard: held.heard || is_control(tree) || listens(tree),
            ..held.clone()
        };

        if scrolls(tree) {
            within.scroller = Some(self.scroll(tree, path, space, &within));
            within.clip = None;
            self.children(tree, path, &space.content(), &within);
        } else {
            self.children(tree, path, space, &within);
        }
    }

    fn raise(&mut self, sheet: Raised<'a>, screen: Frame) {
        let Raised {
            tree,
            path,
            space,
            opacity,
        } = sheet;
        let frame = space.frame();

        let page_sheet = presentation::is_page_sheet(tree);

        let corners = if page_sheet {
            presentation::PAGE_SHEET_RADII
        } else {
            radii(&tree.props, space.scale)
        };

        let dimmed = number(&tree.props, "scrimOpacity")
            .or_else(|| presentation::opens_halfway(tree).then_some(presentation::SCRIM_OPACITY))
            .map(|opacity| faded(presentation::DEFAULT_SCRIM, opacity));
        let scrim = color(&tree.props, "scrimColor")
            .or_else(|| color(&tree.props, "scrim"))
            .or(dimmed)
            .or_else(|| page_sheet.then_some(presentation::PAGE_SHEET_SCRIM));

        if let Some(scrim) = scrim {
            self.drawing.shapes.push(Shape {
                path: path.clone(),
                ..block(screen, faded(scrim, opacity), 0.0, None)
            });
        }

        let order = self.order();
        self.drawing.targets.push(Target {
            path: path.clone(),
            id: None,
            scroller: None,
            order,
            frame: screen,
            slop: [0.0; 4],
            input: false,
            media: false,
            reading: false,
            unseen: false,
            scrim: true,
            sheet: Some(Sheet {
                frame,
                radii: corners,
                dim: scrim.map(|scrim| faded(scrim, opacity)),
            }),
        });
        self.inside(
            tree,
            &path,
            &space,
            &Held {
                opacity,
                scroller: None,
                clip: Some(Clip {
                    frame,
                    radii: corners,
                    hole: None,
                }),
                touch: true,
                heard: false,
            },
        );

        if let Some(handle) = color(&tree.props, "handleColor") {
            let [width, height] = presentation::HANDLE;
            let place = [
                frame[0] + (frame[2] - width) / 2.0,
                frame[1] + presentation::HANDLE_TOP,
                width,
                height,
            ];

            self.drawing.shapes.push(Shape {
                path,
                ..block(place, faded(handle, opacity), height / 2.0, None)
            });
        }
    }
}

pub fn draw(tree: &Tree, frames: &BTreeMap<String, Frame>) -> Drawing {
    drawn(tree, frames, false)
}

pub fn draw_inspected(tree: &Tree, frames: &BTreeMap<String, Frame>) -> Drawing {
    drawn(tree, frames, true)
}

fn drawn(tree: &Tree, frames: &BTreeMap<String, Frame>, inspected: bool) -> Drawing {
    let mut walk = Walk {
        frames,
        drawing: Drawing::default(),
        raised: Vec::new(),
        banners: Vec::new(),
        inspected,
    };

    let screen = frames.get("").copied().unwrap_or_default();

    let held = Held {
        opacity: 1.0,
        scroller: None,
        clip: None,
        touch: true,
        heard: false,
    };

    walk.node(tree, "", &Space::default(), &held);

    while !walk.raised.is_empty() {
        let mut sheet = walk.raised.remove(0);
        let is_covered = presentation::is_page_sheet(sheet.tree)
            && walk
                .raised
                .iter()
                .any(|above| presentation::is_page_sheet(above.tree));

        if is_covered {
            sheet.space = sheet
                .space
                .inset_from_top(presentation::COVERED_SHEET_INSET);
        }

        walk.raise(sheet, screen);
    }

    for banner in std::mem::take(&mut walk.banners) {
        walk.inside(
            banner.tree,
            &banner.path,
            &banner.space,
            &Held {
                opacity: banner.opacity,
                ..held.clone()
            },
        );
    }

    walk.drawing
}
