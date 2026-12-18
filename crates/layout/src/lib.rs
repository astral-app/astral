pub mod draw;
mod gravity;
mod presentation;
pub mod space;
mod yoga;

use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;

use serde::Deserialize;
use serde_json::{Map, Value};

use gravity::Gravity;
use yoga::Node;

pub type Frame = [f32; 4];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    Column,
    Row,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Text {
    pub pieces: Vec<Piece>,
    pub line: f32,
    #[serde(default)]
    pub indent: f32,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    Word,
    Space,
    Break,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Piece(pub PieceKind, pub f32, pub f32);

#[derive(Debug, Deserialize)]
pub struct Tree {
    pub kind: String,
    #[serde(default)]
    pub props: Map<String, Value>,
    #[serde(default)]
    pub children: Vec<Tree>,
}

#[derive(Debug, Deserialize)]
pub struct Request {
    pub tree: Tree,
    pub width: f32,
    pub height: Option<f32>,
    #[serde(default)]
    pub texts: HashMap<String, Text>,
    pub scale: Option<f32>,
    #[serde(default)]
    pub right_to_left: bool,
}

const FIT_SLACK: f32 = 0.5;
const UNDERLINE_HEIGHT: f32 = 2.0;

struct Measured {
    text: Text,
    max_lines: Option<usize>,
}

struct Placed {
    path: String,
    node: Node,
    wrapper: Option<Node>,
    centered_in: Option<Node>,
}

struct Builder<'a> {
    config: yoga::Config,
    texts: &'a HashMap<String, Text>,
    measured: Vec<std::pin::Pin<Box<Measured>>>,
    placed: Vec<Placed>,
    paging: Vec<(Node, Vec<Node>)>,
    underlines: Vec<(String, String)>,
}

fn number(props: &Map<String, Value>, name: &str) -> Option<f32> {
    props
        .get(name)
        .and_then(Value::as_f64)
        .map(|value| value as f32)
}

fn text<'a>(props: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    props.get(name).and_then(Value::as_str)
}

fn percent(props: &Map<String, Value>, name: &str) -> Option<f32> {
    text(props, name)?.strip_suffix('%')?.parse().ok()
}

fn edges(value: Option<&Value>) -> Option<[f32; 4]> {
    match value? {
        Value::Number(number) => Some([number.as_f64()? as f32; 4]),
        Value::Array(items) if items.len() == 4 => {
            let mut quad = [0.0; 4];

            for (edge, item) in quad.iter_mut().zip(items) {
                *edge = item.as_f64().unwrap_or(0.0) as f32;
            }

            Some(quad)
        }
        _ => None,
    }
}

fn is_text(tree: &Tree) -> bool {
    tree.kind == "text" || tree.kind == "input"
}

fn is_hidden(tree: &Tree) -> bool {
    tree.props.get("hidden") == Some(&Value::Bool(true))
        || text(&tree.props, "display") == Some("none")
}

fn is_overlay(tree: &Tree) -> bool {
    tree.kind == "stack" || tree.kind == "navigator"
}

fn is_absolute(tree: &Tree) -> bool {
    tree.props.get("absolute") == Some(&Value::Bool(true))
}

fn visible_children(tree: &Tree) -> &[Tree] {
    if tree.kind != "navigator" || tree.children.is_empty() {
        return &tree.children;
    }

    let last = tree.children.len() - 1;
    let index =
        number(&tree.props, "index").map_or(last, |index| (index.max(0.0) as usize).min(last));
    let seen_through = (1..=index)
        .rev()
        .take_while(|place| presentation::is_transparent(&tree.children[*place]))
        .count();
    let index_below = index - seen_through;
    let covers_sheet = seen_through == 0
        && index > 0
        && presentation::is_page_sheet(&tree.children[index])
        && presentation::is_page_sheet(&tree.children[index - 1]);
    let first = if covers_sheet { index - 1 } else { index_below };
    &tree.children[first..=index]
}

fn justify(value: Option<&str>) -> Option<i32> {
    match value? {
        "start" => Some(yoga::JUSTIFY_START),
        "end" => Some(yoga::JUSTIFY_END),
        "center" => Some(yoga::JUSTIFY_CENTER),
        "between" | "space-between" => Some(yoga::JUSTIFY_BETWEEN),
        "around" | "space-around" => Some(yoga::JUSTIFY_AROUND),
        "evenly" => Some(yoga::JUSTIFY_EVENLY),
        _ => None,
    }
}

fn align(value: Option<&str>) -> Option<i32> {
    match value? {
        "start" => Some(yoga::ALIGN_START),
        "end" => Some(yoga::ALIGN_END),
        "center" => Some(yoga::ALIGN_CENTER),
        "stretch" => Some(yoga::ALIGN_STRETCH),
        "baseline" => Some(yoga::ALIGN_BASELINE),
        _ => None,
    }
}

struct Wrapped {
    width: f32,
    heights: Vec<f32>,
}

impl Text {
    fn hard_lines(&self) -> usize {
        1 + self
            .pieces
            .iter()
            .filter(|piece| piece.0 == PieceKind::Break)
            .count()
    }

    fn wrapped(&self, available: f32) -> Wrapped {
        let available = available + FIT_SLACK;
        let mut heights = vec![self.line];
        let mut widest: f32 = 0.0;
        let mut start = self.indent;
        let mut used = 0.0;

        for &Piece(kind, width, height) in &self.pieces {
            let overflows = start + used > 0.0 && start + used + width > available;

            match kind {
                PieceKind::Space if used == 0.0 && heights.len() > 1 => continue,
                PieceKind::Space => {
                    used += width;
                    continue;
                }
                PieceKind::Word if !overflows => {}
                PieceKind::Word | PieceKind::Break => {
                    heights.push(self.line);
                    (start, used) = (0.0, 0.0);
                }
            }

            let mut rest = width;

            while kind == PieceKind::Word && start + rest > available && available > 1.0 {
                rest -= available - start;
                widest = available;
                heights.push(self.line);
                start = 0.0;
            }

            used += rest;
            widest = widest.max(start + used);

            if let Some(line) = heights.last_mut() {
                *line = line.max(height);
            }
        }

        if heights.len() == 1 {
            widest = widest.max(start + used);
        }

        Wrapped {
            width: widest.ceil(),
            heights,
        }
    }
}

extern "C" fn measure(
    node: *const c_void,
    width: f32,
    width_mode: i32,
    height: f32,
    height_mode: i32,
) -> yoga::Size {
    let measured = unsafe { &*(yoga::YGNodeGetContext(node) as *const Measured) };
    let wrapped = measured
        .text
        .wrapped(if width_mode == yoga::MEASURE_UNDEFINED {
            f32::INFINITY
        } else {
            width
        });
    let soft_wrapped = wrapped.heights.len() > measured.text.hard_lines();
    let width = match width_mode {
        yoga::MEASURE_UNDEFINED => wrapped.width,
        yoga::MEASURE_EXACTLY => width,
        _ if soft_wrapped => width,
        _ => wrapped.width.min(width),
    };
    let shown = measured.max_lines.unwrap_or(usize::MAX);
    let natural_height = wrapped.heights.iter().take(shown).sum();
    let height = match height_mode {
        yoga::MEASURE_UNDEFINED => natural_height,
        yoga::MEASURE_EXACTLY => height,
        _ => natural_height.min(height),
    };

    yoga::Size { width, height }
}

fn set_edges(node: Node, quad: [f32; 4], set: unsafe extern "C" fn(Node, i32, f32)) {
    let [left, top, right, bottom] = quad;

    for (edge, value) in [
        (yoga::EDGE_LEFT, left),
        (yoga::EDGE_TOP, top),
        (yoga::EDGE_RIGHT, right),
        (yoga::EDGE_BOTTOM, bottom),
    ] {
        unsafe { set(node, edge, value) };
    }
}

fn set_size(node: Node, value: Option<&Value>, points: unsafe extern "C" fn(Node, f32)) {
    if let Some(Value::Number(size)) = value {
        unsafe { points(node, size.as_f64().unwrap_or(0.0) as f32) };
    }
}

fn fills(tree: &Tree, axis: &str) -> bool {
    text(&tree.props, axis) == Some("fill")
}

fn fill(node: Node, tree: &Tree, parent: Parent) {
    if is_absolute(tree) {
        return;
    }

    let main = match parent {
        Parent::Row => "width",
        Parent::Column => "height",
    };
    let cross = if main == "width" { "height" } else { "width" };

    unsafe {
        if fills(tree, main) && number(&tree.props, "flex").is_none() {
            yoga::YGNodeStyleSetFlexGrow(node, 1.0);
            yoga::YGNodeStyleSetFlexShrink(node, 1.0);
        }

        if fills(tree, cross) {
            yoga::YGNodeStyleSetAlignSelf(node, yoga::ALIGN_STRETCH);
        }
    }
}

fn container(node: Node, tree: &Tree) {
    let props = &tree.props;
    let row = text(props, "direction") == Some("row") || tree.kind == "hscroll";

    unsafe {
        yoga::YGNodeStyleSetFlexDirection(
            node,
            if row {
                yoga::FLEX_ROW
            } else {
                yoga::FLEX_COLUMN
            },
        );

        if let Some(value) = justify(text(props, "justify")) {
            yoga::YGNodeStyleSetJustifyContent(node, value);
        }

        if let Some(value) = align(text(props, "align")) {
            yoga::YGNodeStyleSetAlignItems(node, value);
        }

        if matches!(tree.kind.as_str(), "list" | "scroll" | "hscroll") {
            yoga::YGNodeStyleSetOverflow(node, yoga::OVERFLOW_SCROLL);
        } else if props.get("clip") == Some(&Value::Bool(true)) {
            yoga::YGNodeStyleSetOverflow(node, yoga::OVERFLOW_HIDDEN);
        }

        if tree.kind == "flow" {
            yoga::YGNodeStyleSetFlexWrap(node, yoga::WRAP);
        }

        if let Some(gap) = number(props, "gap") {
            yoga::YGNodeStyleSetGap(node, yoga::GUTTER_ALL, gap);
        }

        if let Some(gap) = number(props, "gapX") {
            yoga::YGNodeStyleSetGap(node, yoga::GUTTER_COLUMN, gap);
        }

        if let Some(gap) = number(props, "gapY") {
            yoga::YGNodeStyleSetGap(node, yoga::GUTTER_ROW, gap);
        }
    }
}

fn shrinks(tree: &Tree) -> bool {
    tree.props.get("shrink") == Some(&Value::Bool(true))
}

fn has_shrinking_child(tree: &Tree) -> bool {
    text(&tree.props, "direction") == Some("row") && visible_children(tree).iter().any(shrinks)
}

fn border_within(props: &Map<String, Value>, padding: [f32; 4]) -> [f32; 4] {
    let width = number(props, "borderWidth").unwrap_or(0.0);
    let sides = draw::border_sides(props);

    std::array::from_fn(|edge| {
        if sides[edge] {
            width.clamp(0.0, padding[edge].max(0.0))
        } else {
            0.0
        }
    })
}

fn sizing(node: Node, tree: &Tree) {
    let props = &tree.props;
    let absolute = is_absolute(tree);
    let flex = number(props, "flex").filter(|flex| *flex > 0.0);

    unsafe {
        yoga::YGNodeStyleSetFlexShrink(
            node,
            if shrinks(tree) || (props.get("width").is_none() && has_shrinking_child(tree)) {
                1.0
            } else {
                0.0
            },
        );

        if let Some(flex) = flex {
            yoga::YGNodeStyleSetFlexGrow(node, flex);
            yoga::YGNodeStyleSetFlexShrink(node, 1.0);

            if text(props, "flexBasis") == Some("auto") {
                yoga::YGNodeStyleSetFlexBasisAuto(node);
            } else {
                yoga::YGNodeStyleSetFlexBasis(node, 0.0);
            }
        }

        if let Some(width) = number(props, "minWidth") {
            yoga::YGNodeStyleSetMinWidth(node, width);
        } else if let Some(share) = percent(props, "minWidth") {
            yoga::YGNodeStyleSetMinWidthPercent(node, share);
        }

        if let Some(height) = number(props, "minHeight") {
            yoga::YGNodeStyleSetMinHeight(node, height);
        } else if let Some(share) = percent(props, "minHeight") {
            yoga::YGNodeStyleSetMinHeightPercent(node, share);
        }

        if let Some(width) = number(props, "maxWidth") {
            yoga::YGNodeStyleSetMaxWidth(node, width);
        } else if props.get("width").is_none() && has_shrinking_child(tree) {
            yoga::YGNodeStyleSetMaxWidthPercent(node, 100.0);
        }

        if let Some(height) = number(props, "maxHeight") {
            yoga::YGNodeStyleSetMaxHeight(node, height);
        }
    }

    set_size(node, props.get("width"), yoga::YGNodeStyleSetWidth);
    set_size(node, props.get("height"), yoga::YGNodeStyleSetHeight);

    if let Some(padding) = edges(props.get("padding")) {
        let border = border_within(props, padding);
        let inside = std::array::from_fn(|edge| padding[edge] - border[edge]);

        set_edges(node, border, yoga::YGNodeStyleSetBorder);
        set_edges(node, inside, yoga::YGNodeStyleSetPadding);
    }

    if !absolute && let Some(margin) = edges(props.get("margin")) {
        set_edges(node, margin, yoga::YGNodeStyleSetMargin);
    }
}

fn absolute(node: Node, tree: &Tree) -> bool {
    let props = &tree.props;
    let [left, top, right, bottom] = edges(props.get("margin")).unwrap_or_default();
    let gravity = Gravity::parse(text(props, "gravity").unwrap_or("top|start"));
    let fills_width = text(props, "width") == Some("fill");
    let fills_height = text(props, "height") == Some("fill");

    unsafe {
        yoga::YGNodeStyleSetPositionType(node, yoga::POSITION_ABSOLUTE);

        if fills_width || !gravity.end {
            yoga::YGNodeStyleSetPosition(node, yoga::EDGE_LEFT, left);
        }

        if fills_width || gravity.end {
            yoga::YGNodeStyleSetPosition(node, yoga::EDGE_RIGHT, right);
        }

        if fills_height || !gravity.bottom {
            yoga::YGNodeStyleSetPosition(node, yoga::EDGE_TOP, top);
        }

        if fills_height || gravity.bottom {
            yoga::YGNodeStyleSetPosition(node, yoga::EDGE_BOTTOM, bottom);
        }
    }

    !fills_width && gravity.center_horizontal && !gravity.end
}

fn cross_alignment(node: Node, tree: &Tree, parent: Parent) {
    let Some(gravity) = text(&tree.props, "gravity").map(Gravity::parse) else {
        return;
    };
    let value = if parent == Parent::Row {
        gravity.vertical()
    } else {
        gravity.horizontal()
    };
    unsafe { yoga::YGNodeStyleSetAlignSelf(node, value) };
}

fn overlay_wrapper(config: yoga::Config, tree: &Tree, first: bool) -> Node {
    let wrapper = unsafe { yoga::YGNodeNewWithConfig(config) };
    let gravity = text(&tree.props, "gravity").map(Gravity::parse);

    unsafe {
        yoga::YGNodeStyleSetFlexDirection(wrapper, yoga::FLEX_COLUMN);
        yoga::YGNodeStyleSetFlexShrink(wrapper, 0.0);

        if first {
            yoga::YGNodeStyleSetFlexGrow(wrapper, 1.0);
            yoga::YGNodeStyleSetFlexShrink(wrapper, 1.0);
        } else {
            yoga::YGNodeStyleSetPositionType(wrapper, yoga::POSITION_ABSOLUTE);
            yoga::YGNodeStyleSetPosition(wrapper, yoga::EDGE_ALL, 0.0);
        }

        if let Some(gravity) = gravity {
            yoga::YGNodeStyleSetJustifyContent(wrapper, gravity.vertical_justify());
            yoga::YGNodeStyleSetAlignItems(wrapper, gravity.horizontal());
        } else {
            yoga::YGNodeStyleSetAlignItems(wrapper, yoga::ALIGN_START);
        }
    }

    wrapper
}

impl Builder<'_> {
    fn build(&mut self, tree: &Tree, path: String, axis: Parent, parent: Option<Node>) -> Node {
        let node = unsafe { yoga::YGNodeNewWithConfig(self.config) };
        let mut centered_in = None;

        if is_hidden(tree) {
            unsafe { yoga::YGNodeStyleSetDisplay(node, yoga::DISPLAY_NONE) };
        }

        sizing(node, tree);

        if is_absolute(tree) && parent.is_some() {
            if absolute(node, tree) {
                centered_in = parent;
            }
        } else {
            cross_alignment(node, tree, axis);
        }

        fill(node, tree, axis);

        if is_text(tree) {
            self.measure_text(node, tree, &path);
        } else {
            container(node, tree);
            self.children(node, tree, &path);

            if presentation::is_paging(tree) {
                self.paging.push((node, grandchildren(node)));
            }
        }

        if let Some((underline, tab)) = underlined_tab(tree) {
            let child = |index: usize| child_path(&path, index);
            self.underlines.push((child(underline), child(tab)));
        }

        self.placed.push(Placed {
            path,
            node,
            wrapper: None,
            centered_in,
        });
        node
    }

    fn measure_text(&mut self, node: Node, tree: &Tree, path: &str) {
        let line = number(&tree.props, "lineHeight")
            .or_else(|| number(&tree.props, "fontSize").map(|size| size * 1.25))
            .unwrap_or(18.75);
        let held = self.texts.get(path).cloned().unwrap_or(Text {
            pieces: Vec::new(),
            line,
            indent: 0.0,
        });
        let shows_hint =
            tree.kind == "input" && text(&tree.props, "value").is_none_or(str::is_empty);
        let max_lines = if shows_hint {
            Some(1)
        } else {
            number(&tree.props, "maxLines")
                .filter(|lines| *lines > 0.0)
                .map(|lines| lines as usize)
        };
        let measured = Box::pin(Measured {
            text: held,
            max_lines,
        });

        unsafe {
            yoga::YGNodeSetContext(node, (&*measured as *const Measured).cast_mut().cast());
            yoga::YGNodeSetMeasureFunc(node, measure);
        }

        self.measured.push(measured);
    }

    fn children(&mut self, node: Node, tree: &Tree, path: &str) {
        let row = text(&tree.props, "direction") == Some("row") || tree.kind == "hscroll";

        let children = visible_children(tree);
        let in_flow = children.iter().position(|child| {
            !is_absolute(child)
                && !is_hidden(child)
                && !presentation::is_banner(child)
                && !presentation::is_popover(child)
        });

        for (index, child) in children.iter().enumerate() {
            let child_path = child_path(path, index);

            let covered = index > 0 && presentation::is_page_sheet(&children[index - 1]);

            if is_overlay(tree)
                || presentation::sheet_top(child).is_some()
                || presentation::is_banner(child)
                || presentation::is_popover(child)
            {
                let in_flow = is_overlay(tree) && in_flow == Some(index);
                let wrapper = overlay_wrapper(self.config, child, in_flow);
                let built = self.build(child, child_path, Parent::Column, Some(wrapper));

                if presentation::is_popover(child) {
                    presentation::pop_in(wrapper, built);
                } else if presentation::is_banner(child) {
                    presentation::float_in(wrapper, built, child);
                } else if let Some(top) = presentation::sheet_top(child) {
                    let top = if covered {
                        top + presentation::COVERING_SHEET_DROP
                    } else {
                        top
                    };
                    presentation::present_in(wrapper, built, child, top);

                    if !is_overlay(tree) || presentation::scrolls_its_margin(child) {
                        presentation::rest_at_detent(wrapper, built, child, &children_of(built));
                    }
                } else if tree.kind == "navigator" {
                    unsafe {
                        yoga::YGNodeStyleSetAlignSelf(built, yoga::ALIGN_STRETCH);
                        yoga::YGNodeStyleSetFlexGrow(built, 1.0);
                    }
                }

                unsafe {
                    yoga::YGNodeInsertChild(wrapper, built, 0);
                    yoga::YGNodeInsertChild(node, wrapper, index);
                }

                if let Some(placed) = self.placed.last_mut() {
                    placed.wrapper = Some(wrapper);
                }
            } else {
                let built = self.build(
                    child,
                    child_path,
                    if row { Parent::Row } else { Parent::Column },
                    Some(node),
                );

                unsafe { yoga::YGNodeInsertChild(node, built, index) };

                if index == 0 && tree.kind == "list" && tree.props.contains_key("endAt") {
                    unsafe { yoga::YGNodeStyleSetMarginAuto(built, yoga::EDGE_TOP) };
                }
            }
        }
    }
}

fn child_path(path: &str, index: usize) -> String {
    if path.is_empty() {
        index.to_string()
    } else {
        format!("{path}.{index}")
    }
}

fn underlined_tab(tree: &Tree) -> Option<(usize, usize)> {
    let children = visible_children(tree);
    let tab = children.iter().position(|child| {
        text(&child.props, "role") == Some("tab")
            && child.props.get("accessibilitySelected") == Some(&Value::Bool(true))
    })?;
    let underline = children.iter().position(|child| {
        is_absolute(child)
            && child.children.is_empty()
            && child.props.get("width").is_none()
            && number(&child.props, "height") == Some(UNDERLINE_HEIGHT)
    })?;

    Some((underline, tab))
}

fn children_of(node: Node) -> Vec<Node> {
    let count = unsafe { yoga::YGNodeGetChildCount(node) };
    (0..count)
        .map(|index| unsafe { yoga::YGNodeGetChild(node, index) })
        .collect()
}

fn grandchildren(node: Node) -> Vec<Node> {
    children_of(node)
        .into_iter()
        .flat_map(children_of)
        .collect()
}

fn frame_of(placed: &Placed) -> Frame {
    unsafe {
        let mut x = yoga::YGNodeLayoutGetLeft(placed.node);
        let mut y = yoga::YGNodeLayoutGetTop(placed.node);
        let width = yoga::YGNodeLayoutGetWidth(placed.node);
        let height = yoga::YGNodeLayoutGetHeight(placed.node);

        if let Some(wrapper) = placed.wrapper {
            x += yoga::YGNodeLayoutGetLeft(wrapper);
            y += yoga::YGNodeLayoutGetTop(wrapper);
        }

        if let Some(parent) = placed.centered_in {
            x = (yoga::YGNodeLayoutGetWidth(parent) - width) / 2.0;
        }

        [x, y, width, height]
    }
}

fn screen(config: yoga::Config, request: &Request) -> Node {
    let node = unsafe { yoga::YGNodeNewWithConfig(config) };

    unsafe {
        yoga::YGNodeStyleSetFlexDirection(node, yoga::FLEX_COLUMN);
        yoga::YGNodeStyleSetWidth(node, request.width);

        if let Some(height) = request.height {
            yoga::YGNodeStyleSetHeight(node, height);
        }
    }

    node
}

pub fn layout(request: &Request) -> BTreeMap<String, Frame> {
    let config = unsafe { yoga::YGConfigNew() };
    unsafe { yoga::YGConfigSetPointScaleFactor(config, request.scale.unwrap_or(3.0)) };
    let mut builder = Builder {
        config,
        texts: &request.texts,
        measured: Vec::new(),
        placed: Vec::new(),
        paging: Vec::new(),
        underlines: Vec::new(),
    };
    let root = screen(config, request);
    let tree = builder.build(&request.tree, String::new(), Parent::Column, Some(root));
    unsafe { yoga::YGNodeInsertChild(root, tree, 0) };

    if request
        .tree
        .props
        .get("height")
        .is_none_or(|height| height == "fill")
    {
        unsafe {
            yoga::YGNodeStyleSetFlexGrow(tree, 1.0);
            yoga::YGNodeStyleSetFlexShrink(tree, 1.0);
        }
    }

    let height = request.height.unwrap_or(f32::NAN);
    let direction = if request.right_to_left {
        yoga::DIRECTION_RTL
    } else {
        yoga::DIRECTION_LTR
    };
    unsafe { yoga::YGNodeCalculateLayout(root, request.width, height, direction) };

    if !builder.paging.is_empty() {
        for (paging, pages) in &builder.paging {
            presentation::size_pages(*paging, pages);
        }

        unsafe { yoga::YGNodeCalculateLayout(root, request.width, height, direction) };
    }
    let mut frames: BTreeMap<String, Frame> = builder
        .placed
        .iter()
        .map(|placed| (placed.path.clone(), frame_of(placed)))
        .collect();

    for (underline, tab) in &builder.underlines {
        let [x, _, width, _] = frames[tab];

        if let Some(frame) = frames.get_mut(underline) {
            (frame[0], frame[2]) = (x, width);
        }
    }

    unsafe {
        yoga::YGNodeFreeRecursive(root);
        yoga::YGConfigFree(config);
    }

    frames
}
