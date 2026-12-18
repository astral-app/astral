use std::ffi::c_void;
use std::ptr::null_mut;

use crate::algorithm::flex_direction::{
    dimension, inline_end_edge, inline_start_edge, is_row, resolve_cross_direction,
};
use crate::config::Config;
use crate::enums::{
    BoxSizing, Dimension, Direction, Display, Errata, FlexDirection, MeasureMode, NodeType,
    PhysicalEdge, PositionType,
};
use crate::length::SizeLength;
use crate::numeric::{
    UNDEFINED, inexact_equals, is_defined, is_undefined, max_or_defined, or_default,
};
use crate::style::{DEFAULT_FLEX_GROW, DEFAULT_FLEX_SHRINK, Style, WEB_DEFAULT_FLEX_SHRINK};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct NodeRef(pub(crate) *mut Node);

impl NodeRef {
    pub fn is_null(self) -> bool {
        self.0.is_null()
    }

    pub(crate) fn of(node: &Node) -> Self {
        Self(node as *const Node as *mut Node)
    }
}

pub type MeasureFunc = fn(NodeRef, f32, MeasureMode, f32, MeasureMode) -> Size;
pub type BaselineFunc = fn(NodeRef, f32, f32) -> f32;
pub type DirtiedFunc = fn(NodeRef);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SizingMode {
    StretchFit,
    #[default]
    MaxContent,
    FitContent,
}

pub fn measure_mode(mode: SizingMode) -> MeasureMode {
    match mode {
        SizingMode::StretchFit => MeasureMode::Exactly,
        SizingMode::MaxContent => MeasureMode::Undefined,
        SizingMode::FitContent => MeasureMode::AtMost,
    }
}

pub fn sizing_mode(mode: MeasureMode) -> SizingMode {
    match mode {
        MeasureMode::Exactly => SizingMode::StretchFit,
        MeasureMode::Undefined => SizingMode::MaxContent,
        MeasureMode::AtMost => SizingMode::FitContent,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CachedMeasurement {
    pub available_width: f32,
    pub available_height: f32,
    pub computed_width: f32,
    pub computed_height: f32,
    pub owner_width: f32,
    pub owner_height: f32,
    pub width_sizing_mode: SizingMode,
    pub height_sizing_mode: SizingMode,
    pub has_definite_height: bool,
}

impl Default for CachedMeasurement {
    fn default() -> Self {
        Self {
            available_width: -1.0,
            available_height: -1.0,
            computed_width: -1.0,
            computed_height: -1.0,
            owner_width: -1.0,
            owner_height: -1.0,
            width_sizing_mode: SizingMode::MaxContent,
            height_sizing_mode: SizingMode::MaxContent,
            has_definite_height: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FlexFreeze {
    #[default]
    None,
    AtMinimum,
    AtMaximum,
}

pub const MAX_CACHED_MEASUREMENTS: usize = 8;

#[derive(Clone, Debug)]
pub struct LayoutResults {
    pub computed_flex_basis_generation: u32,
    pub computed_flex_basis: f32,
    pub computed_auto_min_main_size: f32,
    pub min_content_generation: [u32; 2],
    pub min_content_owner_width: [f32; 2],
    pub min_content: [f32; 2],
    pub generation_count: u32,
    pub config_version: u32,
    pub last_owner_direction: Direction,
    pub next_cached_measurements_index: usize,
    pub cached_measurements: [CachedMeasurement; MAX_CACHED_MEASUREMENTS],
    pub cached_layout: CachedMeasurement,
    pub direction: Direction,
    pub had_overflow: bool,
    pub computed_auto_min_main_size_resolved: bool,
    pub min_content_resolves_against_owner_width: [bool; 2],
    pub flex_freeze: FlexFreeze,
    dimensions: [f32; 2],
    measured_dimensions: [f32; 2],
    raw_dimensions: [f32; 2],
    position: [f32; 4],
    margin: [f32; 4],
    border: [f32; 4],
    padding: [f32; 4],
}

impl Default for LayoutResults {
    fn default() -> Self {
        Self {
            computed_flex_basis_generation: 0,
            computed_flex_basis: UNDEFINED,
            computed_auto_min_main_size: UNDEFINED,
            min_content_generation: [0; 2],
            min_content_owner_width: [UNDEFINED; 2],
            min_content: [UNDEFINED; 2],
            generation_count: 0,
            config_version: 0,
            last_owner_direction: Direction::Inherit,
            next_cached_measurements_index: 0,
            cached_measurements: [CachedMeasurement::default(); MAX_CACHED_MEASUREMENTS],
            cached_layout: CachedMeasurement::default(),
            direction: Direction::Inherit,
            had_overflow: false,
            computed_auto_min_main_size_resolved: false,
            min_content_resolves_against_owner_width: [false; 2],
            flex_freeze: FlexFreeze::None,
            dimensions: [UNDEFINED; 2],
            measured_dimensions: [UNDEFINED; 2],
            raw_dimensions: [UNDEFINED; 2],
            position: [0.0; 4],
            margin: [0.0; 4],
            border: [0.0; 4],
            padding: [0.0; 4],
        }
    }
}

impl LayoutResults {
    pub fn dimension(&self, axis: Dimension) -> f32 {
        self.dimensions[axis as usize]
    }

    pub fn set_dimension(&mut self, axis: Dimension, value: f32) {
        self.dimensions[axis as usize] = value;
    }

    pub fn measured_dimension(&self, axis: Dimension) -> f32 {
        self.measured_dimensions[axis as usize]
    }

    pub fn set_measured_dimension(&mut self, axis: Dimension, value: f32) {
        self.measured_dimensions[axis as usize] = value;
    }

    pub fn raw_dimension(&self, axis: Dimension) -> f32 {
        self.raw_dimensions[axis as usize]
    }

    pub fn set_raw_dimension(&mut self, axis: Dimension, value: f32) {
        self.raw_dimensions[axis as usize] = value;
    }

    pub fn position(&self, edge: PhysicalEdge) -> f32 {
        self.position[edge as usize]
    }

    pub fn set_position(&mut self, edge: PhysicalEdge, value: f32) {
        self.position[edge as usize] = value;
    }

    pub fn margin(&self, edge: PhysicalEdge) -> f32 {
        self.margin[edge as usize]
    }

    pub fn set_margin(&mut self, edge: PhysicalEdge, value: f32) {
        self.margin[edge as usize] = value;
    }

    pub fn border(&self, edge: PhysicalEdge) -> f32 {
        self.border[edge as usize]
    }

    pub fn set_border(&mut self, edge: PhysicalEdge, value: f32) {
        self.border[edge as usize] = value;
    }

    pub fn padding(&self, edge: PhysicalEdge) -> f32 {
        self.padding[edge as usize]
    }

    pub fn set_padding(&mut self, edge: PhysicalEdge, value: f32) {
        self.padding[edge as usize] = value;
    }
}

#[derive(Clone)]
pub struct Node {
    pub has_new_layout: bool,
    pub is_reference_baseline: bool,
    is_dirty: bool,
    pub always_forms_containing_block: bool,
    pub node_type: NodeType,
    pub context: *mut c_void,
    measure_func: Option<MeasureFunc>,
    pub min_content_measure_func: Option<MeasureFunc>,
    pub min_content_width: f32,
    pub min_content_height: f32,
    pub baseline_func: Option<BaselineFunc>,
    pub dirtied_func: Option<DirtiedFunc>,
    pub style: Style,
    pub layout: LayoutResults,
    pub line_index: usize,
    contents_children_count: usize,
    owner: *mut Node,
    children: Vec<*mut Node>,
    config: *const Config,
    processed_dimensions: [SizeLength; 2],
}

impl Node {
    pub fn new(config: *const Config) -> Self {
        let mut node = Self {
            has_new_layout: true,
            is_reference_baseline: false,
            is_dirty: true,
            always_forms_containing_block: false,
            node_type: NodeType::Default,
            context: null_mut(),
            measure_func: None,
            min_content_measure_func: None,
            min_content_width: UNDEFINED,
            min_content_height: UNDEFINED,
            baseline_func: None,
            dirtied_func: None,
            style: Style::default(),
            layout: LayoutResults::default(),
            line_index: 0,
            contents_children_count: 0,
            owner: null_mut(),
            children: Vec::new(),
            config,
            processed_dimensions: [SizeLength::Undefined; 2],
        };
        if node.config().use_web_defaults() {
            node.style.flex_direction = FlexDirection::Row;
            node.style.align_content = crate::enums::Align::Stretch;
        }
        node
    }

    pub fn config(&self) -> &Config {
        unsafe { &*self.config }
    }

    pub fn config_ptr(&self) -> *const Config {
        self.config
    }

    pub fn has_errata(&self, errata: Errata) -> bool {
        self.config().has_errata(errata)
    }

    pub fn has_measure_func(&self) -> bool {
        self.measure_func.is_some()
    }

    pub fn has_baseline_func(&self) -> bool {
        self.baseline_func.is_some()
    }

    pub fn has_min_content_measure_func(&self) -> bool {
        self.min_content_measure_func.is_some()
    }

    fn checked(size: Size) -> Size {
        if is_undefined(size.height)
            || size.height < 0.0
            || is_undefined(size.width)
            || size.width < 0.0
        {
            return Size {
                width: max_or_defined(0.0, size.width),
                height: max_or_defined(0.0, size.height),
            };
        }
        size
    }

    pub fn measure(
        &self,
        width: f32,
        width_mode: MeasureMode,
        height: f32,
        height_mode: MeasureMode,
    ) -> Size {
        let measure = self.measure_func.expect("measure function");
        Self::checked(measure(
            NodeRef::of(self),
            width,
            width_mode,
            height,
            height_mode,
        ))
    }

    pub fn measure_min_content(
        &self,
        width: f32,
        width_mode: MeasureMode,
        height: f32,
        height_mode: MeasureMode,
    ) -> Size {
        let measure = self
            .min_content_measure_func
            .expect("min-content measure function");
        Self::checked(measure(
            NodeRef::of(self),
            width,
            width_mode,
            height,
            height_mode,
        ))
    }

    pub fn baseline(&self, width: f32, height: f32) -> f32 {
        let baseline = self.baseline_func.expect("baseline function");
        baseline(NodeRef::of(self), width, height)
    }

    pub fn set_measure_func(&mut self, measure: Option<MeasureFunc>) {
        if measure.is_none() {
            self.node_type = NodeType::Default;
        } else {
            assert!(
                self.children.is_empty(),
                "Cannot set measure function: Nodes with measure functions cannot have children."
            );
            self.node_type = NodeType::Text;
        }
        self.measure_func = measure;
    }

    pub fn dimension_with_margin(&self, axis: FlexDirection, width: f32) -> f32 {
        self.layout.measured_dimension(dimension(axis))
            + self.style.compute_margin_for_axis(axis, width)
    }

    pub fn is_layout_dimension_defined(&self, axis: FlexDirection) -> bool {
        let value = self.layout.measured_dimension(dimension(axis));
        is_defined(value) && value >= 0.0
    }

    pub fn has_definite_length(&self, dimension: Dimension, owner_size: f32) -> bool {
        let used = self.processed_dimension(dimension).resolve(owner_size);
        is_defined(used) && used >= 0.0
    }

    pub fn has_contents_children(&self) -> bool {
        self.contents_children_count != 0
    }

    pub fn owner(&self) -> *mut Node {
        self.owner
    }

    pub(crate) fn set_owner(&mut self, owner: *mut Node) {
        self.owner = owner;
    }

    pub fn children(&self) -> &[*mut Node] {
        &self.children
    }

    pub fn child(&self, index: usize) -> *mut Node {
        self.children[index]
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    pub fn layout_children(&self) -> Vec<*mut Node> {
        let mut found = Vec::with_capacity(self.children.len());
        if self.contents_children_count == 0 {
            found.extend_from_slice(&self.children);
        } else {
            collect_layout_children(self, &mut found);
        }
        found
    }

    pub fn layout_child_count(&self) -> usize {
        if self.contents_children_count == 0 {
            self.children.len()
        } else {
            self.layout_children().len()
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    pub fn set_dirty(&mut self, dirty: bool) {
        if dirty == self.is_dirty {
            return;
        }
        self.is_dirty = dirty;
        if dirty && let Some(dirtied) = self.dirtied_func {
            dirtied(NodeRef::of(self));
        }
    }

    pub fn processed_dimension(&self, dimension: Dimension) -> SizeLength {
        self.processed_dimensions[dimension as usize]
    }

    pub fn resolved_dimension(
        &self,
        direction: Direction,
        dimension: Dimension,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        let value = self.processed_dimension(dimension).resolve(reference);
        if self.style.box_sizing == BoxSizing::BorderBox {
            return value;
        }
        let padding_and_border =
            self.style
                .compute_padding_and_border_for_dimension(direction, dimension, owner_width);
        value + or_default(padding_and_border, 0.0)
    }

    pub(crate) fn set_children(&mut self, children: Vec<*mut Node>) {
        self.contents_children_count = children
            .iter()
            .filter(|child| unsafe { (***child).style.display } == Display::Contents)
            .count();
        self.children = children;
    }

    pub fn recount_contents_children(&mut self) {
        let children = std::mem::take(&mut self.children);
        self.set_children(children);
    }

    pub(crate) fn insert_child(&mut self, child: *mut Node, index: usize) {
        if unsafe { (*child).style.display } == Display::Contents {
            self.contents_children_count += 1;
        }
        self.children.insert(index, child);
    }

    pub(crate) fn remove_child(&mut self, child: *mut Node) -> bool {
        let Some(position) = self
            .children
            .iter()
            .position(|candidate| *candidate == child)
        else {
            return false;
        };
        if unsafe { (*child).style.display } == Display::Contents {
            self.contents_children_count -= 1;
        }
        self.children.remove(position);
        true
    }

    pub fn clear_children(&mut self) {
        self.children = Vec::new();
    }

    pub fn set_layout_dimension(&mut self, value: f32, dimension: Dimension) {
        self.layout.set_dimension(dimension, value);
        self.layout.set_raw_dimension(dimension, value);
    }

    pub fn set_layout_position(&mut self, value: f32, edge: PhysicalEdge) {
        self.layout.set_position(edge, value);
    }

    pub fn set_layout_measured_dimension(&mut self, value: f32, dimension: Dimension) {
        self.layout.set_measured_dimension(dimension, value);
    }

    pub fn relative_position(&self, axis: FlexDirection, direction: Direction, size: f32) -> f32 {
        if self.style.position_type == PositionType::Static {
            return 0.0;
        }
        if self.style.is_inline_start_position_defined(axis, direction)
            && !self.style.is_inline_start_position_auto(axis, direction)
        {
            return self
                .style
                .compute_inline_start_position(axis, direction, size);
        }
        -self
            .style
            .compute_inline_end_position(axis, direction, size)
    }

    pub fn set_position(&mut self, direction: Direction, owner_width: f32, owner_height: f32) {
        let direction_respecting_root = if self.owner.is_null() {
            Direction::Ltr
        } else {
            direction
        };
        let main_axis = crate::algorithm::flex_direction::resolve_direction(
            self.style.flex_direction,
            direction_respecting_root,
        );
        let cross_axis = resolve_cross_direction(main_axis, direction_respecting_root);
        let relative_main = self.relative_position(
            main_axis,
            direction_respecting_root,
            if is_row(main_axis) {
                owner_width
            } else {
                owner_height
            },
        );
        let relative_cross = self.relative_position(
            cross_axis,
            direction_respecting_root,
            if is_row(main_axis) {
                owner_height
            } else {
                owner_width
            },
        );
        let main_leading = inline_start_edge(main_axis, direction);
        let main_trailing = inline_end_edge(main_axis, direction);
        let cross_leading = inline_start_edge(cross_axis, direction);
        let cross_trailing = inline_end_edge(cross_axis, direction);
        self.set_layout_position(
            self.style
                .compute_inline_start_margin(main_axis, direction, owner_width)
                + relative_main,
            main_leading,
        );
        self.set_layout_position(
            self.style
                .compute_inline_end_margin(main_axis, direction, owner_width)
                + relative_main,
            main_trailing,
        );
        self.set_layout_position(
            self.style
                .compute_inline_start_margin(cross_axis, direction, owner_width)
                + relative_cross,
            cross_leading,
        );
        self.set_layout_position(
            self.style
                .compute_inline_end_margin(cross_axis, direction, owner_width)
                + relative_cross,
            cross_trailing,
        );
    }

    pub fn process_flex_basis(&self) -> SizeLength {
        let basis = self.style.flex_basis;
        if !basis.is_auto() && !basis.is_undefined() {
            return basis;
        }
        if is_defined(self.style.flex) && self.style.flex > 0.0 {
            return if self.config().use_web_defaults() {
                SizeLength::Auto
            } else {
                SizeLength::Points(0.0)
            };
        }
        SizeLength::Auto
    }

    pub fn resolve_flex_basis(
        &self,
        direction: Direction,
        flex_direction: FlexDirection,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        self.resolve_processed_flex_basis(
            self.process_flex_basis(),
            direction,
            flex_direction,
            reference,
            owner_width,
        )
    }

    pub fn resolve_processed_flex_basis(
        &self,
        basis: SizeLength,
        direction: Direction,
        flex_direction: FlexDirection,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        let value = basis.resolve(reference);
        if self.style.box_sizing == BoxSizing::BorderBox || is_undefined(value) {
            return value;
        }
        let padding_and_border = self.style.compute_padding_and_border_for_dimension(
            direction,
            dimension(flex_direction),
            owner_width,
        );
        value + or_default(padding_and_border, 0.0)
    }

    pub fn process_dimensions(&mut self) {
        for axis in [Dimension::Width, Dimension::Height] {
            let max = self.style.max_dimension(axis);
            self.processed_dimensions[axis as usize] =
                if max.is_defined() && max.inexact_equals(self.style.min_dimension(axis)) {
                    max
                } else {
                    self.style.dimension(axis)
                };
        }
    }

    pub fn resolve_direction(&self, owner_direction: Direction) -> Direction {
        if self.style.direction == Direction::Inherit {
            if owner_direction != Direction::Inherit {
                owner_direction
            } else {
                Direction::Ltr
            }
        } else {
            self.style.direction
        }
    }

    pub fn clone_children_if_needed(&mut self) {
        for index in 0..self.children.len() {
            self.clone_child_if_needed(index);
        }
    }

    pub fn clone_child_if_needed(&mut self, index: usize) {
        let this: *mut Node = self;
        let child = self.children[index];
        if unsafe { (*child).owner } == this {
            return;
        }
        let clone = Box::into_raw(Box::new(unsafe { (*child).clone() }));
        unsafe { (*clone).owner = this };
        self.children[index] = clone;
        let clone = unsafe { &mut *clone };
        if clone.style.display == Display::Contents {
            clone.clone_children_if_needed();
        } else if clone.has_contents_children() {
            clone.clone_contents_children_if_needed();
        }
    }

    pub fn clone_contents_children_if_needed(&mut self) {
        let this: *mut Node = self;
        for index in 0..self.children.len() {
            let child = self.children[index];
            if unsafe { (*child).style.display } == Display::Contents
                && unsafe { (*child).owner } != this
            {
                let clone = Box::into_raw(Box::new(unsafe { (*child).clone() }));
                unsafe {
                    (*clone).owner = this;
                    (*clone).clone_children_if_needed();
                }
                self.children[index] = clone;
            }
        }
    }

    pub fn mark_dirty_and_propagate(&mut self) {
        if !self.is_dirty {
            self.set_dirty(true);
            self.layout.computed_flex_basis = UNDEFINED;
            if !self.owner.is_null() {
                unsafe { (*self.owner).mark_dirty_and_propagate() };
            }
        }
    }

    pub fn resolve_flex_grow(&self) -> f32 {
        if self.owner.is_null() {
            return 0.0;
        }
        if is_defined(self.style.flex_grow) {
            return self.style.flex_grow;
        }
        if is_defined(self.style.flex) && self.style.flex > 0.0 {
            return self.style.flex;
        }
        DEFAULT_FLEX_GROW
    }

    pub fn resolve_flex_shrink(&self) -> f32 {
        if self.owner.is_null() {
            return 0.0;
        }
        if is_defined(self.style.flex_shrink) {
            return self.style.flex_shrink;
        }
        if !self.config().use_web_defaults() && is_defined(self.style.flex) && self.style.flex < 0.0
        {
            return -self.style.flex;
        }
        if self.config().use_web_defaults() {
            WEB_DEFAULT_FLEX_SHRINK
        } else {
            DEFAULT_FLEX_SHRINK
        }
    }

    pub fn is_node_flexible(&self) -> bool {
        self.style.position_type != PositionType::Absolute
            && (self.resolve_flex_grow() != 0.0 || self.resolve_flex_shrink() != 0.0)
    }
}

fn collect_layout_children(node: &Node, found: &mut Vec<*mut Node>) {
    for &child in &node.children {
        let child_ref = unsafe { &*child };
        if child_ref.style.display == Display::Contents {
            collect_layout_children(child_ref, found);
        } else {
            found.push(child);
        }
    }
}

pub fn inexact_equals_array(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(a, b)| inexact_equals(*a, *b))
}
