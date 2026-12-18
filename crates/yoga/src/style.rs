use crate::algorithm::flex_direction::{
    flex_end_edge, flex_start_edge, inline_end_edge, inline_start_edge, is_row,
};
use crate::enums::{
    Align, BoxSizing, Dimension, Direction, Display, Edge, FlexDirection, Gutter, Justify,
    Overflow, PhysicalEdge, PositionType, Wrap,
};
use crate::length::{Length, SizeLength};
use crate::numeric::{UNDEFINED, is_defined, max_or_defined, or_default};

pub const DEFAULT_FLEX_GROW: f32 = 0.0;
pub const DEFAULT_FLEX_SHRINK: f32 = 0.0;
pub const WEB_DEFAULT_FLEX_SHRINK: f32 = 1.0;

const EDGES: usize = 9;

#[derive(Clone, Debug)]
pub struct Style {
    pub direction: Direction,
    pub flex_direction: FlexDirection,
    pub justify_content: Justify,
    pub justify_items: Justify,
    pub justify_self: Justify,
    pub align_content: Align,
    pub align_items: Align,
    pub align_self: Align,
    pub position_type: PositionType,
    pub flex_wrap: Wrap,
    pub overflow: Overflow,
    pub display: Display,
    pub box_sizing: BoxSizing,
    pub flex: f32,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: SizeLength,
    margin: [Length; EDGES],
    position: [Length; EDGES],
    padding: [Length; EDGES],
    border: [Length; EDGES],
    gap: [Length; 3],
    dimensions: [SizeLength; 2],
    min_dimensions: [SizeLength; 2],
    max_dimensions: [SizeLength; 2],
    aspect_ratio: f32,
    pub order: i32,
    has_margin: bool,
    has_position: bool,
    has_padding: bool,
    has_border: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            direction: Direction::Inherit,
            flex_direction: FlexDirection::Column,
            justify_content: Justify::Auto,
            justify_items: Justify::Stretch,
            justify_self: Justify::Auto,
            align_content: Align::Auto,
            align_items: Align::Stretch,
            align_self: Align::Auto,
            position_type: PositionType::Relative,
            flex_wrap: Wrap::NoWrap,
            overflow: Overflow::Visible,
            display: Display::Flex,
            box_sizing: BoxSizing::BorderBox,
            flex: UNDEFINED,
            flex_grow: UNDEFINED,
            flex_shrink: UNDEFINED,
            flex_basis: SizeLength::Auto,
            margin: [Length::Undefined; EDGES],
            position: [Length::Undefined; EDGES],
            padding: [Length::Undefined; EDGES],
            border: [Length::Undefined; EDGES],
            gap: [Length::Undefined; 3],
            dimensions: [SizeLength::Auto; 2],
            min_dimensions: [SizeLength::Undefined; 2],
            max_dimensions: [SizeLength::Undefined; 2],
            aspect_ratio: UNDEFINED,
            order: 0,
            has_margin: false,
            has_position: false,
            has_padding: false,
            has_border: false,
        }
    }
}

fn any_defined(values: &[Length]) -> bool {
    values.iter().any(|value| value.is_defined())
}

fn any_percent(values: &[Length]) -> bool {
    values.iter().any(|value| value.is_percent())
}

fn resolve(length: Length, reference: f32) -> f32 {
    length.resolve(reference)
}

fn left_edge(edges: &[Length; EDGES], direction: Direction) -> Length {
    if direction == Direction::Ltr && edges[Edge::Start as usize].is_defined() {
        edges[Edge::Start as usize]
    } else if direction == Direction::Rtl && edges[Edge::End as usize].is_defined() {
        edges[Edge::End as usize]
    } else if edges[Edge::Left as usize].is_defined() {
        edges[Edge::Left as usize]
    } else if edges[Edge::Horizontal as usize].is_defined() {
        edges[Edge::Horizontal as usize]
    } else {
        edges[Edge::All as usize]
    }
}

fn top_edge(edges: &[Length; EDGES]) -> Length {
    if edges[Edge::Top as usize].is_defined() {
        edges[Edge::Top as usize]
    } else if edges[Edge::Vertical as usize].is_defined() {
        edges[Edge::Vertical as usize]
    } else {
        edges[Edge::All as usize]
    }
}

fn right_edge(edges: &[Length; EDGES], direction: Direction) -> Length {
    if direction == Direction::Ltr && edges[Edge::End as usize].is_defined() {
        edges[Edge::End as usize]
    } else if direction == Direction::Rtl && edges[Edge::Start as usize].is_defined() {
        edges[Edge::Start as usize]
    } else if edges[Edge::Right as usize].is_defined() {
        edges[Edge::Right as usize]
    } else if edges[Edge::Horizontal as usize].is_defined() {
        edges[Edge::Horizontal as usize]
    } else {
        edges[Edge::All as usize]
    }
}

fn bottom_edge(edges: &[Length; EDGES]) -> Length {
    if edges[Edge::Bottom as usize].is_defined() {
        edges[Edge::Bottom as usize]
    } else if edges[Edge::Vertical as usize].is_defined() {
        edges[Edge::Vertical as usize]
    } else {
        edges[Edge::All as usize]
    }
}

fn physical(edges: &[Length; EDGES], edge: PhysicalEdge, direction: Direction) -> Length {
    match edge {
        PhysicalEdge::Left => left_edge(edges, direction),
        PhysicalEdge::Top => top_edge(edges),
        PhysicalEdge::Right => right_edge(edges, direction),
        PhysicalEdge::Bottom => bottom_edge(edges),
    }
}

impl Style {
    pub fn margin(&self, edge: Edge) -> Length {
        self.margin[edge as usize]
    }

    pub fn set_margin(&mut self, edge: Edge, value: Length) {
        self.margin[edge as usize] = value;
        self.has_margin = any_defined(&self.margin);
    }

    pub fn position(&self, edge: Edge) -> Length {
        self.position[edge as usize]
    }

    pub fn set_position(&mut self, edge: Edge, value: Length) {
        self.position[edge as usize] = value;
        self.has_position = any_defined(&self.position);
    }

    pub fn padding(&self, edge: Edge) -> Length {
        self.padding[edge as usize]
    }

    pub fn set_padding(&mut self, edge: Edge, value: Length) {
        self.padding[edge as usize] = value;
        self.has_padding = any_defined(&self.padding);
    }

    pub fn border(&self, edge: Edge) -> Length {
        self.border[edge as usize]
    }

    pub fn set_border(&mut self, edge: Edge, value: Length) {
        self.border[edge as usize] = value;
        self.has_border = any_defined(&self.border);
    }

    pub fn gap(&self, gutter: Gutter) -> Length {
        self.gap[gutter as usize]
    }

    pub fn set_gap(&mut self, gutter: Gutter, value: Length) {
        self.gap[gutter as usize] = value;
    }

    pub fn dimension(&self, axis: Dimension) -> SizeLength {
        self.dimensions[axis as usize]
    }

    pub fn set_dimension(&mut self, axis: Dimension, value: SizeLength) {
        self.dimensions[axis as usize] = value;
    }

    pub fn min_dimension(&self, axis: Dimension) -> SizeLength {
        self.min_dimensions[axis as usize]
    }

    pub fn set_min_dimension(&mut self, axis: Dimension, value: SizeLength) {
        self.min_dimensions[axis as usize] = value;
    }

    pub fn max_dimension(&self, axis: Dimension) -> SizeLength {
        self.max_dimensions[axis as usize]
    }

    pub fn set_max_dimension(&mut self, axis: Dimension, value: SizeLength) {
        self.max_dimensions[axis as usize] = value;
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.aspect_ratio
    }

    pub fn set_aspect_ratio(&mut self, value: f32) {
        self.aspect_ratio = if value == 0.0 || value.is_infinite() {
            UNDEFINED
        } else {
            value
        };
    }

    pub fn resolved_dimension(&self, axis: Dimension, reference: f32) -> f32 {
        self.dimensions[axis as usize].resolve(reference)
    }

    fn with_padding_and_border(
        &self,
        value: f32,
        direction: Direction,
        axis: Dimension,
        owner_width: f32,
    ) -> f32 {
        if self.box_sizing == BoxSizing::BorderBox || !is_defined(value) {
            return value;
        }
        let padding_and_border =
            self.compute_padding_and_border_for_dimension(direction, axis, owner_width);
        value + or_default(padding_and_border, 0.0)
    }

    pub fn resolved_min_dimension(
        &self,
        direction: Direction,
        axis: Dimension,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        let length = self.min_dimensions[axis as usize];
        if length.is_undefined() {
            return UNDEFINED;
        }
        self.with_padding_and_border(length.resolve(reference), direction, axis, owner_width)
    }

    pub fn resolved_max_dimension(
        &self,
        direction: Direction,
        axis: Dimension,
        reference: f32,
        owner_width: f32,
    ) -> f32 {
        let length = self.max_dimensions[axis as usize];
        if length.is_undefined() {
            return UNDEFINED;
        }
        self.with_padding_and_border(length.resolve(reference), direction, axis, owner_width)
    }

    pub fn has_min_or_max_dimension(&self, axis: Dimension) -> bool {
        self.min_dimensions[axis as usize].is_defined()
            || self.max_dimensions[axis as usize].is_defined()
    }

    pub fn resolves_against_owner_width(&self) -> bool {
        (self.has_margin && any_percent(&self.margin))
            || (self.has_padding && any_percent(&self.padding))
            || self.dimensions[Dimension::Width as usize].is_percent()
            || self.min_dimensions[Dimension::Width as usize].is_percent()
            || self.max_dimensions[Dimension::Width as usize].is_percent()
    }

    pub fn resolves_against_owner_height(&self) -> bool {
        self.dimensions[Dimension::Height as usize].is_percent()
            || self.min_dimensions[Dimension::Height as usize].is_percent()
            || self.max_dimensions[Dimension::Height as usize].is_percent()
    }

    pub fn has_percent_margin(&self) -> bool {
        self.has_margin && any_percent(&self.margin)
    }

    pub fn has_percent_padding(&self) -> bool {
        self.has_padding && any_percent(&self.padding)
    }

    pub fn has_percent_horizontal_position(&self) -> bool {
        self.has_position
            && [
                Edge::Left,
                Edge::Right,
                Edge::Start,
                Edge::End,
                Edge::Horizontal,
                Edge::All,
            ]
            .iter()
            .any(|edge| self.position[*edge as usize].is_percent())
    }

    pub fn has_padding_or_border(&self) -> bool {
        self.has_padding || self.has_border
    }

    pub fn has_margin(&self) -> bool {
        self.has_margin
    }

    pub fn horizontal_insets_defined(&self) -> bool {
        self.has_position
            && [
                Edge::Left,
                Edge::Right,
                Edge::All,
                Edge::Horizontal,
                Edge::Start,
                Edge::End,
            ]
            .iter()
            .any(|edge| self.position[*edge as usize].is_defined())
    }

    pub fn vertical_insets_defined(&self) -> bool {
        self.has_position
            && [Edge::Top, Edge::Bottom, Edge::All, Edge::Vertical]
                .iter()
                .any(|edge| self.position[*edge as usize].is_defined())
    }

    pub fn compute_position(&self, edge: PhysicalEdge, direction: Direction) -> Length {
        physical(&self.position, edge, direction)
    }

    pub fn compute_margin(&self, edge: PhysicalEdge, direction: Direction) -> Length {
        physical(&self.margin, edge, direction)
    }

    fn compute_padding(&self, edge: PhysicalEdge, direction: Direction) -> Length {
        physical(&self.padding, edge, direction)
    }

    fn compute_border(&self, edge: PhysicalEdge, direction: Direction) -> Length {
        physical(&self.border, edge, direction)
    }

    pub fn is_flex_start_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.has_position
            && self
                .compute_position(flex_start_edge(axis), direction)
                .is_defined()
    }

    pub fn is_flex_start_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_position
            && self
                .compute_position(flex_start_edge(axis), direction)
                .is_auto()
    }

    pub fn is_inline_start_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.has_position
            && self
                .compute_position(inline_start_edge(axis, direction), direction)
                .is_defined()
    }

    pub fn is_inline_start_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_position
            && self
                .compute_position(inline_start_edge(axis, direction), direction)
                .is_auto()
    }

    pub fn is_flex_end_position_defined(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_position
            && self
                .compute_position(flex_end_edge(axis), direction)
                .is_defined()
    }

    pub fn is_flex_end_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_position
            && self
                .compute_position(flex_end_edge(axis), direction)
                .is_auto()
    }

    pub fn is_inline_end_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.has_position
            && self
                .compute_position(inline_end_edge(axis, direction), direction)
                .is_defined()
    }

    pub fn is_inline_end_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_position
            && self
                .compute_position(inline_end_edge(axis, direction), direction)
                .is_auto()
    }

    fn position_at(&self, edge: PhysicalEdge, direction: Direction, size: f32) -> f32 {
        if !self.has_position {
            return 0.0;
        }
        or_default(resolve(self.compute_position(edge, direction), size), 0.0)
    }

    pub fn compute_flex_start_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        size: f32,
    ) -> f32 {
        self.position_at(flex_start_edge(axis), direction, size)
    }

    pub fn compute_inline_start_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        size: f32,
    ) -> f32 {
        self.position_at(inline_start_edge(axis, direction), direction, size)
    }

    pub fn compute_flex_end_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        size: f32,
    ) -> f32 {
        self.position_at(flex_end_edge(axis), direction, size)
    }

    pub fn compute_inline_end_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        size: f32,
    ) -> f32 {
        self.position_at(inline_end_edge(axis, direction), direction, size)
    }

    fn margin_at(&self, edge: PhysicalEdge, direction: Direction, width: f32) -> f32 {
        if !self.has_margin {
            return 0.0;
        }
        or_default(resolve(self.compute_margin(edge, direction), width), 0.0)
    }

    pub fn compute_flex_start_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.margin_at(flex_start_edge(axis), direction, width)
    }

    pub fn compute_inline_start_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.margin_at(inline_start_edge(axis, direction), direction, width)
    }

    pub fn compute_flex_end_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.margin_at(flex_end_edge(axis), direction, width)
    }

    pub fn compute_inline_end_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.margin_at(inline_end_edge(axis, direction), direction, width)
    }

    fn border_at(&self, edge: PhysicalEdge, direction: Direction) -> f32 {
        if !self.has_border {
            return 0.0;
        }
        max_or_defined(resolve(self.compute_border(edge, direction), 0.0), 0.0)
    }

    pub fn compute_flex_start_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        self.border_at(flex_start_edge(axis), direction)
    }

    pub fn compute_inline_start_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        self.border_at(inline_start_edge(axis, direction), direction)
    }

    pub fn compute_flex_end_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        self.border_at(flex_end_edge(axis), direction)
    }

    pub fn compute_inline_end_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        self.border_at(inline_end_edge(axis, direction), direction)
    }

    fn padding_at(&self, edge: PhysicalEdge, direction: Direction, width: f32) -> f32 {
        if !self.has_padding {
            return 0.0;
        }
        max_or_defined(resolve(self.compute_padding(edge, direction), width), 0.0)
    }

    pub fn compute_flex_start_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.padding_at(flex_start_edge(axis), direction, width)
    }

    pub fn compute_inline_start_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.padding_at(inline_start_edge(axis, direction), direction, width)
    }

    pub fn compute_flex_end_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.padding_at(flex_end_edge(axis), direction, width)
    }

    pub fn compute_inline_end_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        self.padding_at(inline_end_edge(axis, direction), direction, width)
    }

    pub fn compute_inline_start_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        if !self.has_padding_or_border() {
            return 0.0;
        }
        self.compute_inline_start_padding(axis, direction, width)
            + self.compute_inline_start_border(axis, direction)
    }

    pub fn compute_flex_start_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        if !self.has_padding_or_border() {
            return 0.0;
        }
        self.compute_flex_start_padding(axis, direction, width)
            + self.compute_flex_start_border(axis, direction)
    }

    pub fn compute_inline_end_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        if !self.has_padding_or_border() {
            return 0.0;
        }
        self.compute_inline_end_padding(axis, direction, width)
            + self.compute_inline_end_border(axis, direction)
    }

    pub fn compute_flex_end_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width: f32,
    ) -> f32 {
        if !self.has_padding_or_border() {
            return 0.0;
        }
        self.compute_flex_end_padding(axis, direction, width)
            + self.compute_flex_end_border(axis, direction)
    }

    pub fn compute_padding_and_border_for_dimension(
        &self,
        direction: Direction,
        dimension: Dimension,
        width: f32,
    ) -> f32 {
        if !self.has_padding_or_border() {
            return 0.0;
        }
        let axis = if dimension == Dimension::Width {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        };
        self.compute_flex_start_padding_and_border(axis, direction, width)
            + self.compute_flex_end_padding_and_border(axis, direction, width)
    }

    pub fn compute_border_for_axis(&self, axis: FlexDirection) -> f32 {
        if !self.has_border {
            return 0.0;
        }
        self.compute_inline_start_border(axis, Direction::Ltr)
            + self.compute_inline_end_border(axis, Direction::Ltr)
    }

    pub fn compute_margin_for_axis(&self, axis: FlexDirection, width: f32) -> f32 {
        if !self.has_margin {
            return 0.0;
        }
        self.compute_inline_start_margin(axis, Direction::Ltr, width)
            + self.compute_inline_end_margin(axis, Direction::Ltr, width)
    }

    fn column_gap(&self) -> Length {
        if self.gap[Gutter::Column as usize].is_defined() {
            self.gap[Gutter::Column as usize]
        } else {
            self.gap[Gutter::All as usize]
        }
    }

    fn row_gap(&self) -> Length {
        if self.gap[Gutter::Row as usize].is_defined() {
            self.gap[Gutter::Row as usize]
        } else {
            self.gap[Gutter::All as usize]
        }
    }

    pub fn compute_gap_for_axis(&self, axis: FlexDirection, owner_size: f32) -> f32 {
        let gap = if is_row(axis) {
            self.column_gap()
        } else {
            self.row_gap()
        };
        max_or_defined(resolve(gap, owner_size), 0.0)
    }

    pub fn compute_gap_for_dimension(&self, dimension: Dimension, owner_size: f32) -> f32 {
        let gap = if dimension == Dimension::Width {
            self.column_gap()
        } else {
            self.row_gap()
        };
        max_or_defined(resolve(gap, owner_size), 0.0)
    }

    pub fn flex_start_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_margin
            && self
                .compute_margin(flex_start_edge(axis), direction)
                .is_auto()
    }

    pub fn flex_end_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_margin
            && self
                .compute_margin(flex_end_edge(axis), direction)
                .is_auto()
    }

    pub fn inline_start_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_margin
            && self
                .compute_margin(inline_start_edge(axis, direction), direction)
                .is_auto()
    }

    pub fn inline_end_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.has_margin
            && self
                .compute_margin(inline_end_edge(axis, direction), direction)
                .is_auto()
    }
}
