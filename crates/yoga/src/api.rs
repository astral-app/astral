use std::ffi::c_void;

use crate::algorithm::calculate_layout::calculate_layout;
use crate::config::Config;
use crate::enums::{
    Align, BoxSizing, Dimension, Direction, Display, Edge, Errata, ExperimentalFeature,
    FlexDirection, Gutter, Justify, NodeType, Overflow, PhysicalEdge, PositionType, Wrap,
};
use crate::length::{Length, SizeLength};
use crate::node::{BaselineFunc, DirtiedFunc, LayoutResults, MeasureFunc, Node, NodeRef};
use crate::numeric::optional_equals;
use crate::style::Style;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct ConfigRef(*mut Config);

impl ConfigRef {
    fn get<'a>(self) -> &'a mut Config {
        unsafe { &mut *self.0 }
    }
}

impl NodeRef {
    fn get<'a>(self) -> &'a mut Node {
        unsafe { &mut *self.0 }
    }
}

pub fn config_new() -> ConfigRef {
    ConfigRef(Box::into_raw(Box::default()))
}

pub fn config_free(config: ConfigRef) {
    drop(unsafe { Box::from_raw(config.0) });
}

pub fn config_set_use_web_defaults(config: ConfigRef, enabled: bool) {
    config.get().set_use_web_defaults(enabled);
}

pub fn config_set_point_scale_factor(config: ConfigRef, factor: f32) {
    assert!(factor >= 0.0, "Scale factor should not be less than zero");
    config.get().set_point_scale_factor(factor);
}

pub fn config_set_errata(config: ConfigRef, errata: Errata) {
    config.get().set_errata(errata);
}

pub fn config_set_experimental_feature_enabled(
    config: ConfigRef,
    feature: ExperimentalFeature,
    enabled: bool,
) {
    config
        .get()
        .set_experimental_feature_enabled(feature, enabled);
}

pub fn node_new_with_config(config: ConfigRef) -> NodeRef {
    assert!(
        !config.0.is_null(),
        "Tried to construct YGNode with null config"
    );
    NodeRef(Box::into_raw(Box::new(Node::new(config.0))))
}

fn reset_detached(child: &mut Node) {
    child.layout = LayoutResults::default();
    child.set_owner(std::ptr::null_mut());
    let dirtied = child.dirtied_func.take();
    child.set_dirty(true);
    child.dirtied_func = dirtied;
}

pub fn node_free(node: NodeRef) {
    let item = node.get();
    let owner = item.owner();
    if !owner.is_null() {
        unsafe { (*owner).remove_child(node.0) };
        item.set_owner(std::ptr::null_mut());
        unsafe { (*owner).mark_dirty_and_propagate() };
    }
    for &child in item.children() {
        if unsafe { (*child).owner() } == node.0 {
            unsafe { (*child).set_owner(std::ptr::null_mut()) };
        }
    }
    item.clear_children();
    drop(unsafe { Box::from_raw(node.0) });
}

pub fn node_free_recursive(root: NodeRef) {
    let mut skipped = 0;
    while root.get().child_count() > skipped {
        let child = NodeRef(root.get().child(skipped));
        if child.get().owner() != root.0 {
            skipped += 1;
        } else {
            node_remove_child(root, child);
            node_free_recursive(child);
        }
    }
    node_free(root);
}

pub fn node_insert_child(owner: NodeRef, child: NodeRef, index: usize) {
    assert!(
        child.get().owner().is_null(),
        "Child already has a owner, it must be removed first."
    );
    assert!(
        !owner.get().has_measure_func(),
        "Cannot add child: Nodes with measure functions cannot have children."
    );
    owner.get().insert_child(child.0, index);
    child.get().set_owner(owner.0);
    owner.get().mark_dirty_and_propagate();
}

pub fn node_remove_child(owner: NodeRef, child: NodeRef) {
    if owner.get().child_count() == 0 {
        return;
    }
    let child_owner = child.get().owner();
    if owner.get().remove_child(child.0) {
        if owner.0 == child_owner {
            reset_detached(child.get());
        }
        owner.get().mark_dirty_and_propagate();
    }
}

pub fn node_remove_all_children(owner: NodeRef) {
    let item = owner.get();
    if item.child_count() == 0 {
        return;
    }
    for &child in item.children() {
        let child = unsafe { &mut *child };
        if child.owner() == owner.0 {
            reset_detached(child);
        }
    }
    item.set_children(Vec::new());
    item.mark_dirty_and_propagate();
}

pub fn node_get_child(node: NodeRef, index: usize) -> Option<NodeRef> {
    let item = node.get();
    (index < item.child_count()).then(|| NodeRef(item.child(index)))
}

pub fn node_get_child_count(node: NodeRef) -> usize {
    node.get().child_count()
}

pub fn node_get_owner(node: NodeRef) -> Option<NodeRef> {
    let owner = node.get().owner();
    (!owner.is_null()).then_some(NodeRef(owner))
}

pub fn node_set_context(node: NodeRef, context: *mut c_void) {
    node.get().context = context;
}

pub fn node_get_context(node: NodeRef) -> *mut c_void {
    node.get().context
}

pub fn node_set_measure_func(node: NodeRef, measure: Option<MeasureFunc>) {
    node.get().set_measure_func(measure);
}

pub fn node_set_baseline_func(node: NodeRef, baseline: Option<BaselineFunc>) {
    node.get().baseline_func = baseline;
}

pub fn node_set_dirtied_func(node: NodeRef, dirtied: Option<DirtiedFunc>) {
    node.get().dirtied_func = dirtied;
}

pub fn node_set_node_type(node: NodeRef, node_type: NodeType) {
    node.get().node_type = node_type;
}

pub fn node_set_is_reference_baseline(node: NodeRef, is_reference_baseline: bool) {
    let item = node.get();
    if item.is_reference_baseline != is_reference_baseline {
        item.is_reference_baseline = is_reference_baseline;
        item.mark_dirty_and_propagate();
    }
}

pub fn node_set_always_forms_containing_block(node: NodeRef, value: bool) {
    node.get().always_forms_containing_block = value;
}

pub fn node_mark_dirty(node: NodeRef) {
    assert!(
        node.get().has_measure_func(),
        "Only leaf nodes with custom measure functions should manually mark themselves as dirty"
    );
    node.get().mark_dirty_and_propagate();
}

pub fn node_is_dirty(node: NodeRef) -> bool {
    node.get().is_dirty()
}

pub fn node_get_has_new_layout(node: NodeRef) -> bool {
    node.get().has_new_layout
}

pub fn node_set_has_new_layout(node: NodeRef, value: bool) {
    node.get().has_new_layout = value;
}

pub fn node_calculate_layout(
    node: NodeRef,
    owner_width: f32,
    owner_height: f32,
    owner_direction: Direction,
) {
    calculate_layout(node.0, owner_width, owner_height, owner_direction);
}

pub fn node_layout_get_left(node: NodeRef) -> f32 {
    node.get().layout.position(PhysicalEdge::Left)
}

pub fn node_layout_get_top(node: NodeRef) -> f32 {
    node.get().layout.position(PhysicalEdge::Top)
}

pub fn node_layout_get_right(node: NodeRef) -> f32 {
    node.get().layout.position(PhysicalEdge::Right)
}

pub fn node_layout_get_bottom(node: NodeRef) -> f32 {
    node.get().layout.position(PhysicalEdge::Bottom)
}

pub fn node_layout_get_width(node: NodeRef) -> f32 {
    node.get().layout.dimension(Dimension::Width)
}

pub fn node_layout_get_height(node: NodeRef) -> f32 {
    node.get().layout.dimension(Dimension::Height)
}

pub fn node_layout_get_direction(node: NodeRef) -> Direction {
    node.get().layout.direction
}

pub fn node_layout_get_had_overflow(node: NodeRef) -> bool {
    node.get().layout.had_overflow
}

fn resolved_layout_property(
    node: NodeRef,
    edge: Edge,
    read: fn(&LayoutResults, PhysicalEdge) -> f32,
) -> f32 {
    let layout = &node.get().layout;
    let rtl = layout.direction == Direction::Rtl;
    let physical = match edge {
        Edge::Left => PhysicalEdge::Left,
        Edge::Top => PhysicalEdge::Top,
        Edge::Right => PhysicalEdge::Right,
        Edge::Bottom => PhysicalEdge::Bottom,
        Edge::Start => {
            if rtl {
                PhysicalEdge::Right
            } else {
                PhysicalEdge::Left
            }
        }
        Edge::End => {
            if rtl {
                PhysicalEdge::Left
            } else {
                PhysicalEdge::Right
            }
        }
        _ => panic!("Cannot get layout properties of multi-edge shorthands"),
    };
    read(layout, physical)
}

pub fn node_layout_get_margin(node: NodeRef, edge: Edge) -> f32 {
    resolved_layout_property(node, edge, LayoutResults::margin)
}

pub fn node_layout_get_border(node: NodeRef, edge: Edge) -> f32 {
    resolved_layout_property(node, edge, LayoutResults::border)
}

pub fn node_layout_get_padding(node: NodeRef, edge: Edge) -> f32 {
    resolved_layout_property(node, edge, LayoutResults::padding)
}

fn update_style<T: PartialEq>(
    node: NodeRef,
    read: impl Fn(&Style) -> T,
    write: impl FnOnce(&mut Style, T),
    value: T,
) {
    let item = node.get();
    if read(&item.style) != value {
        write(&mut item.style, value);
        item.mark_dirty_and_propagate();
    }
}

fn update_float(
    node: NodeRef,
    read: impl Fn(&Style) -> f32,
    write: impl FnOnce(&mut Style, f32),
    value: f32,
) {
    let item = node.get();
    if !optional_equals(read(&item.style), value) {
        write(&mut item.style, value);
        item.mark_dirty_and_propagate();
    }
}

macro_rules! enum_setter {
    ($name:ident, $field:ident, $type:ty) => {
        pub fn $name(node: NodeRef, value: $type) {
            update_style(
                node,
                |style| style.$field,
                |style, value| style.$field = value,
                value,
            );
        }
    };
}

enum_setter!(node_style_set_direction, direction, Direction);
enum_setter!(node_style_set_flex_direction, flex_direction, FlexDirection);
enum_setter!(node_style_set_justify_content, justify_content, Justify);
enum_setter!(node_style_set_justify_items, justify_items, Justify);
enum_setter!(node_style_set_justify_self, justify_self, Justify);
enum_setter!(node_style_set_align_content, align_content, Align);
enum_setter!(node_style_set_align_items, align_items, Align);
enum_setter!(node_style_set_align_self, align_self, Align);
enum_setter!(node_style_set_position_type, position_type, PositionType);
enum_setter!(node_style_set_flex_wrap, flex_wrap, Wrap);
enum_setter!(node_style_set_overflow, overflow, Overflow);
enum_setter!(node_style_set_box_sizing, box_sizing, BoxSizing);
enum_setter!(node_style_set_order, order, i32);

pub fn node_style_set_display(node: NodeRef, display: Display) {
    let was_contents = node.get().style.display == Display::Contents;
    update_style(
        node,
        |style| style.display,
        |style, value| style.display = value,
        display,
    );
    let owner = node.get().owner();
    if !owner.is_null() && was_contents != (display == Display::Contents) {
        unsafe { (*owner).recount_contents_children() };
    }
}

macro_rules! float_setter {
    ($name:ident, $field:ident) => {
        pub fn $name(node: NodeRef, value: f32) {
            update_float(
                node,
                |style| style.$field,
                |style, value| style.$field = value,
                value,
            );
        }
    };
}

float_setter!(node_style_set_flex, flex);
float_setter!(node_style_set_flex_grow, flex_grow);
float_setter!(node_style_set_flex_shrink, flex_shrink);

pub fn node_style_set_aspect_ratio(node: NodeRef, value: f32) {
    update_float(node, Style::aspect_ratio, Style::set_aspect_ratio, value);
}

fn set_flex_basis(node: NodeRef, value: SizeLength) {
    update_style(
        node,
        |style| style.flex_basis,
        |style, value| style.flex_basis = value,
        value,
    );
}

pub fn node_style_set_flex_basis(node: NodeRef, value: f32) {
    set_flex_basis(node, SizeLength::points(value));
}

pub fn node_style_set_flex_basis_percent(node: NodeRef, value: f32) {
    set_flex_basis(node, SizeLength::percent(value));
}

pub fn node_style_set_flex_basis_auto(node: NodeRef) {
    set_flex_basis(node, SizeLength::Auto);
}

pub fn node_style_set_flex_basis_max_content(node: NodeRef) {
    set_flex_basis(node, SizeLength::MaxContent);
}

pub fn node_style_set_flex_basis_fit_content(node: NodeRef) {
    set_flex_basis(node, SizeLength::FitContent);
}

pub fn node_style_set_flex_basis_stretch(node: NodeRef) {
    set_flex_basis(node, SizeLength::Stretch);
}

fn set_edge(
    node: NodeRef,
    edge: Edge,
    value: Length,
    read: fn(&Style, Edge) -> Length,
    write: fn(&mut Style, Edge, Length),
) {
    update_style(
        node,
        |style| read(style, edge),
        |style, value| write(style, edge, value),
        value,
    );
}

pub fn node_style_set_position(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::points(value),
        Style::position,
        Style::set_position,
    );
}

pub fn node_style_set_position_percent(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::percent(value),
        Style::position,
        Style::set_position,
    );
}

pub fn node_style_set_position_auto(node: NodeRef, edge: Edge) {
    set_edge(
        node,
        edge,
        Length::Auto,
        Style::position,
        Style::set_position,
    );
}

pub fn node_style_set_margin(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::points(value),
        Style::margin,
        Style::set_margin,
    );
}

pub fn node_style_set_margin_percent(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::percent(value),
        Style::margin,
        Style::set_margin,
    );
}

pub fn node_style_set_margin_auto(node: NodeRef, edge: Edge) {
    set_edge(node, edge, Length::Auto, Style::margin, Style::set_margin);
}

pub fn node_style_set_padding(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::points(value),
        Style::padding,
        Style::set_padding,
    );
}

pub fn node_style_set_padding_percent(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::percent(value),
        Style::padding,
        Style::set_padding,
    );
}

pub fn node_style_set_border(node: NodeRef, edge: Edge, value: f32) {
    set_edge(
        node,
        edge,
        Length::points(value),
        Style::border,
        Style::set_border,
    );
}

fn set_gap(node: NodeRef, gutter: Gutter, value: Length) {
    update_style(
        node,
        |style| style.gap(gutter),
        |style, value| style.set_gap(gutter, value),
        value,
    );
}

pub fn node_style_set_gap(node: NodeRef, gutter: Gutter, value: f32) {
    set_gap(node, gutter, Length::points(value));
}

pub fn node_style_set_gap_percent(node: NodeRef, gutter: Gutter, value: f32) {
    set_gap(node, gutter, Length::percent(value));
}

type SizeRead = fn(&Style, Dimension) -> SizeLength;
type SizeWrite = fn(&mut Style, Dimension, SizeLength);

fn set_size(node: NodeRef, axis: Dimension, value: SizeLength, read: SizeRead, write: SizeWrite) {
    update_style(
        node,
        |style| read(style, axis),
        |style, value| write(style, axis, value),
        value,
    );
}

macro_rules! size_setters {
    ($axis:expr, $read:path, $write:path, $points:ident, $percent:ident, $max_content:ident, $fit_content:ident, $stretch:ident) => {
        pub fn $points(node: NodeRef, value: f32) {
            set_size(node, $axis, SizeLength::points(value), $read, $write);
        }

        pub fn $percent(node: NodeRef, value: f32) {
            set_size(node, $axis, SizeLength::percent(value), $read, $write);
        }

        pub fn $max_content(node: NodeRef) {
            set_size(node, $axis, SizeLength::MaxContent, $read, $write);
        }

        pub fn $fit_content(node: NodeRef) {
            set_size(node, $axis, SizeLength::FitContent, $read, $write);
        }

        pub fn $stretch(node: NodeRef) {
            set_size(node, $axis, SizeLength::Stretch, $read, $write);
        }
    };
}

size_setters!(
    Dimension::Width,
    Style::dimension,
    Style::set_dimension,
    node_style_set_width,
    node_style_set_width_percent,
    node_style_set_width_max_content,
    node_style_set_width_fit_content,
    node_style_set_width_stretch
);
size_setters!(
    Dimension::Height,
    Style::dimension,
    Style::set_dimension,
    node_style_set_height,
    node_style_set_height_percent,
    node_style_set_height_max_content,
    node_style_set_height_fit_content,
    node_style_set_height_stretch
);
size_setters!(
    Dimension::Width,
    Style::min_dimension,
    Style::set_min_dimension,
    node_style_set_min_width,
    node_style_set_min_width_percent,
    node_style_set_min_width_max_content,
    node_style_set_min_width_fit_content,
    node_style_set_min_width_stretch
);
size_setters!(
    Dimension::Height,
    Style::min_dimension,
    Style::set_min_dimension,
    node_style_set_min_height,
    node_style_set_min_height_percent,
    node_style_set_min_height_max_content,
    node_style_set_min_height_fit_content,
    node_style_set_min_height_stretch
);
size_setters!(
    Dimension::Width,
    Style::max_dimension,
    Style::set_max_dimension,
    node_style_set_max_width,
    node_style_set_max_width_percent,
    node_style_set_max_width_max_content,
    node_style_set_max_width_fit_content,
    node_style_set_max_width_stretch
);
size_setters!(
    Dimension::Height,
    Style::max_dimension,
    Style::set_max_dimension,
    node_style_set_max_height,
    node_style_set_max_height_percent,
    node_style_set_max_height_max_content,
    node_style_set_max_height_fit_content,
    node_style_set_max_height_stretch
);

pub fn node_style_set_width_auto(node: NodeRef) {
    set_size(
        node,
        Dimension::Width,
        SizeLength::Auto,
        Style::dimension,
        Style::set_dimension,
    );
}

pub fn node_style_set_height_auto(node: NodeRef) {
    set_size(
        node,
        Dimension::Height,
        SizeLength::Auto,
        Style::dimension,
        Style::set_dimension,
    );
}

pub fn node_style_get_flex_direction(node: NodeRef) -> FlexDirection {
    node.get().style.flex_direction
}
