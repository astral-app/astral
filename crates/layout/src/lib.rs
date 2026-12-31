pub mod css;
pub mod draw;
mod gravity;
pub mod layers;
mod presentation;
pub mod shown;
pub mod space;
pub mod targets;
mod yoga;

use std::collections::{BTreeMap, HashMap};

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
        .filter(|value| value.is_finite())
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

pub(crate) fn is_hidden(tree: &Tree) -> bool {
    tree.props.get("hidden") == Some(&Value::Bool(true))
        || text(&tree.props, "display") == Some("none")
}

fn is_overlay(tree: &Tree) -> bool {
    tree.kind == "stack" || tree.kind == "navigator"
}

fn is_absolute(tree: &Tree) -> bool {
    tree.props.get("absolute") == Some(&Value::Bool(true))
}

/// The children a node draws: all of them, but for a navigator only those on its front page.
pub fn visible_children(tree: &Tree) -> &[Tree] {
    &tree.children[visible_range(tree)]
}

pub(crate) fn visible_range(tree: &Tree) -> std::ops::Range<usize> {
    if tree.kind != "navigator" || tree.children.is_empty() {
        return 0..tree.children.len();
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

    first..index + 1
}

fn justify(value: Option<&str>) -> Option<yoga::Justify> {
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

fn align(value: Option<&str>) -> Option<yoga::Align> {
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

fn measure(
    node: Node,
    width: f32,
    width_mode: yoga::MeasureMode,
    height: f32,
    height_mode: yoga::MeasureMode,
) -> yoga::Size {
    let measured = unsafe { &*(yoga::node_get_context(node) as *const Measured) };
    let wrapped = measured
        .text
        .wrapped(if width_mode == yoga::MeasureMode::Undefined {
            f32::INFINITY
        } else {
            width
        });
    let soft_wrapped = wrapped.heights.len() > measured.text.hard_lines();

    let width = match width_mode {
        yoga::MeasureMode::Undefined => wrapped.width,
        yoga::MeasureMode::Exactly => width,
        _ if soft_wrapped => width,
        _ => wrapped.width.min(width),
    };

    let shown = measured.max_lines.unwrap_or(usize::MAX);
    let natural_height = wrapped.heights.iter().take(shown).sum();

    let height = match height_mode {
        yoga::MeasureMode::Undefined => natural_height,
        yoga::MeasureMode::Exactly => height,
        _ => natural_height.min(height),
    };

    yoga::Size { width, height }
}

fn set_edges(node: Node, quad: [f32; 4], set: fn(Node, yoga::Edge, f32)) {
    let [left, top, right, bottom] = quad;

    for (edge, value) in [
        (yoga::EDGE_LEFT, left),
        (yoga::EDGE_TOP, top),
        (yoga::EDGE_RIGHT, right),
        (yoga::EDGE_BOTTOM, bottom),
    ] {
        set(node, edge, value);
    }
}

fn set_size(node: Node, value: Option<&Value>, points: fn(Node, f32)) {
    if let Some(Value::Number(size)) = value {
        points(node, size.as_f64().unwrap_or(0.0) as f32);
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

    if fills(tree, main) && number(&tree.props, "flex").is_none() {
        yoga::node_style_set_flex_grow(node, 1.0);
        yoga::node_style_set_flex_shrink(node, 1.0);
    }

    if fills(tree, cross) {
        yoga::node_style_set_align_self(node, yoga::ALIGN_STRETCH);
    }
}

fn container(node: Node, tree: &Tree) {
    let props = &tree.props;
    let row = text(props, "direction") == Some("row") || tree.kind == "hscroll";

    yoga::node_style_set_flex_direction(
        node,
        if row {
            yoga::FLEX_ROW
        } else {
            yoga::FLEX_COLUMN
        },
    );

    if let Some(value) = justify(text(props, "justify")) {
        yoga::node_style_set_justify_content(node, value);
    }

    if let Some(value) = align(text(props, "align")) {
        yoga::node_style_set_align_items(node, value);
    }

    if matches!(tree.kind.as_str(), "list" | "scroll" | "hscroll") {
        yoga::node_style_set_overflow(node, yoga::OVERFLOW_SCROLL);
    } else if props.get("clip") == Some(&Value::Bool(true)) {
        yoga::node_style_set_overflow(node, yoga::OVERFLOW_HIDDEN);
    }

    if tree.kind == "flow" {
        yoga::node_style_set_flex_wrap(node, yoga::WRAP);
    }

    if let Some(gap) = number(props, "gap") {
        yoga::node_style_set_gap(node, yoga::GUTTER_ALL, gap);
    }

    if let Some(gap) = number(props, "gapX") {
        yoga::node_style_set_gap(node, yoga::GUTTER_COLUMN, gap);
    }

    if let Some(gap) = number(props, "gapY") {
        yoga::node_style_set_gap(node, yoga::GUTTER_ROW, gap);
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

    yoga::node_style_set_flex_shrink(
        node,
        if shrinks(tree) || (props.get("width").is_none() && has_shrinking_child(tree)) {
            1.0
        } else {
            0.0
        },
    );

    if let Some(flex) = flex {
        yoga::node_style_set_flex_grow(node, flex);
        yoga::node_style_set_flex_shrink(node, 1.0);

        if text(props, "flexBasis") == Some("auto") {
            yoga::node_style_set_flex_basis_auto(node);
        } else {
            yoga::node_style_set_flex_basis(node, 0.0);
        }
    }

    if let Some(width) = number(props, "minWidth") {
        yoga::node_style_set_min_width(node, width);
    } else if let Some(share) = percent(props, "minWidth") {
        yoga::node_style_set_min_width_percent(node, share);
    }

    if let Some(height) = number(props, "minHeight") {
        yoga::node_style_set_min_height(node, height);
    } else if let Some(share) = percent(props, "minHeight") {
        yoga::node_style_set_min_height_percent(node, share);
    }

    if let Some(width) = number(props, "maxWidth") {
        yoga::node_style_set_max_width(node, width);
    } else if props.get("width").is_none() && has_shrinking_child(tree) {
        yoga::node_style_set_max_width_percent(node, 100.0);
    }

    if let Some(height) = number(props, "maxHeight") {
        yoga::node_style_set_max_height(node, height);
    }

    set_size(node, props.get("width"), yoga::node_style_set_width);
    set_size(node, props.get("height"), yoga::node_style_set_height);

    if let Some(padding) = edges(props.get("padding")) {
        let border = border_within(props, padding);
        let inside = std::array::from_fn(|edge| padding[edge] - border[edge]);

        set_edges(node, border, yoga::node_style_set_border);
        set_edges(node, inside, yoga::node_style_set_padding);
    }

    if !absolute && let Some(margin) = edges(props.get("margin")) {
        set_edges(node, margin, yoga::node_style_set_margin);
    }
}

fn absolute(node: Node, tree: &Tree) -> bool {
    let props = &tree.props;
    let [left, top, right, bottom] = edges(props.get("margin")).unwrap_or_default();
    let gravity = Gravity::parse(text(props, "gravity").unwrap_or("top|start"));
    let fills_width = text(props, "width") == Some("fill");
    let fills_height = text(props, "height") == Some("fill");

    yoga::node_style_set_position_type(node, yoga::POSITION_ABSOLUTE);

    if fills_width || !gravity.end {
        yoga::node_style_set_position(node, yoga::EDGE_LEFT, left);
    }

    if fills_width || gravity.end {
        yoga::node_style_set_position(node, yoga::EDGE_RIGHT, right);
    }

    if fills_height || !gravity.bottom {
        yoga::node_style_set_position(node, yoga::EDGE_TOP, top);
    }

    if fills_height || gravity.bottom {
        yoga::node_style_set_position(node, yoga::EDGE_BOTTOM, bottom);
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

    yoga::node_style_set_align_self(node, value);
}

fn overlay_wrapper(config: yoga::Config, tree: &Tree, first: bool) -> Node {
    let wrapper = yoga::node_new_with_config(config);
    let gravity = text(&tree.props, "gravity").map(Gravity::parse);

    yoga::node_style_set_flex_direction(wrapper, yoga::FLEX_COLUMN);
    yoga::node_style_set_flex_shrink(wrapper, 0.0);

    if first {
        yoga::node_style_set_flex_grow(wrapper, 1.0);
        yoga::node_style_set_flex_shrink(wrapper, 1.0);
    } else {
        yoga::node_style_set_position_type(wrapper, yoga::POSITION_ABSOLUTE);
        yoga::node_style_set_position(wrapper, yoga::EDGE_ALL, 0.0);
    }

    if let Some(gravity) = gravity {
        yoga::node_style_set_justify_content(wrapper, gravity.vertical_justify());
        yoga::node_style_set_align_items(wrapper, gravity.horizontal());
    } else {
        yoga::node_style_set_align_items(wrapper, yoga::ALIGN_START);
    }

    wrapper
}

impl Builder<'_> {
    fn build(&mut self, tree: &Tree, path: String, axis: Parent, parent: Option<Node>) -> Node {
        let node = yoga::node_new_with_config(self.config);
        let mut centered_in = None;

        if is_hidden(tree) {
            yoga::node_style_set_display(node, yoga::DISPLAY_NONE);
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

        yoga::node_set_context(node, (&*measured as *const Measured).cast_mut().cast());
        yoga::node_set_measure_func(node, Some(measure));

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
                    yoga::node_style_set_align_self(built, yoga::ALIGN_STRETCH);
                    yoga::node_style_set_flex_grow(built, 1.0);
                }

                yoga::node_insert_child(wrapper, built, 0);
                yoga::node_insert_child(node, wrapper, index);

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

                yoga::node_insert_child(node, built, index);

                if index == 0 && tree.kind == "list" && tree.props.contains_key("endAt") {
                    yoga::node_style_set_margin_auto(built, yoga::EDGE_TOP);
                }
            }
        }
    }
}

/// The path of a node's child, by the places of the children above it.
pub fn child_path(path: &str, index: usize) -> String {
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
    let count = yoga::node_get_child_count(node);
    (0..count)
        .filter_map(|index| yoga::node_get_child(node, index))
        .collect()
}

fn grandchildren(node: Node) -> Vec<Node> {
    children_of(node)
        .into_iter()
        .flat_map(children_of)
        .collect()
}

fn frame_of(placed: &Placed) -> Frame {
    let mut x = yoga::node_layout_get_left(placed.node);
    let mut y = yoga::node_layout_get_top(placed.node);
    let width = yoga::node_layout_get_width(placed.node);
    let height = yoga::node_layout_get_height(placed.node);

    if let Some(wrapper) = placed.wrapper {
        x += yoga::node_layout_get_left(wrapper);
        y += yoga::node_layout_get_top(wrapper);
    }

    if let Some(parent) = placed.centered_in {
        x = (yoga::node_layout_get_width(parent) - width) / 2.0;
    }

    [x, y, width, height]
}

fn screen(config: yoga::Config, request: &Request) -> Node {
    let node = yoga::node_new_with_config(config);

    yoga::node_style_set_flex_direction(node, yoga::FLEX_COLUMN);
    yoga::node_style_set_width(node, request.width);

    if let Some(height) = request.height {
        yoga::node_style_set_height(node, height);
    }

    node
}

pub fn layout(request: &Request) -> BTreeMap<String, Frame> {
    let config = yoga::config_new();
    yoga::config_set_point_scale_factor(config, request.scale.unwrap_or(3.0));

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
    yoga::node_insert_child(root, tree, 0);

    if request
        .tree
        .props
        .get("height")
        .is_none_or(|height| height == "fill")
    {
        yoga::node_style_set_flex_grow(tree, 1.0);
        yoga::node_style_set_flex_shrink(tree, 1.0);
    }

    let height = request.height.unwrap_or(f32::NAN);

    let direction = if request.right_to_left {
        yoga::DIRECTION_RTL
    } else {
        yoga::DIRECTION_LTR
    };

    yoga::node_calculate_layout(root, request.width, height, direction);

    if !builder.paging.is_empty() {
        for (paging, pages) in &builder.paging {
            presentation::size_pages(*paging, pages);
        }

        yoga::node_calculate_layout(root, request.width, height, direction);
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

    yoga::node_free_recursive(root);
    yoga::config_free(config);

    frames
}
