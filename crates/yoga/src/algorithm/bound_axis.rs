use crate::algorithm::flex_direction::{is_column, is_row};
use crate::enums::{Dimension, Direction, FlexDirection};
use crate::node::Node;
use crate::numeric::{max_or_defined, optional_at_least};
use crate::style::Style;

pub fn padding_and_border_for_axis(
    node: &Node,
    axis: FlexDirection,
    direction: Direction,
    width: f32,
) -> f32 {
    if !node.style.has_padding_or_border() {
        return 0.0;
    }
    node.style
        .compute_inline_start_padding_and_border(axis, direction, width)
        + node
            .style
            .compute_inline_end_padding_and_border(axis, direction, width)
}

pub fn bound_axis_with_authored_bounds(
    style: &Style,
    direction: Direction,
    dimension: Dimension,
    value: f32,
    axis_size: f32,
    width: f32,
) -> f32 {
    let max = style.resolved_max_dimension(direction, dimension, axis_size, width);
    if optional_at_least(max, 0.0) && value > max {
        return max;
    }
    let min = style.resolved_min_dimension(direction, dimension, axis_size, width);
    if optional_at_least(min, 0.0) && value < min {
        return min;
    }
    value
}

pub fn bound_axis_within_min_and_max(
    node: &Node,
    direction: Direction,
    axis: FlexDirection,
    value: f32,
    axis_size: f32,
    width: f32,
) -> f32 {
    let dimension = if is_column(axis) {
        Dimension::Height
    } else {
        Dimension::Width
    };
    if !node.style.has_min_or_max_dimension(dimension)
        || (dimension == Dimension::Width && !is_row(axis))
    {
        return value;
    }
    bound_axis_with_authored_bounds(&node.style, direction, dimension, value, axis_size, width)
}

pub fn bound_axis(
    node: &Node,
    axis: FlexDirection,
    direction: Direction,
    value: f32,
    axis_size: f32,
    width: f32,
) -> f32 {
    max_or_defined(
        bound_axis_within_min_and_max(node, direction, axis, value, axis_size, width),
        padding_and_border_for_axis(node, axis, direction, width),
    )
}
