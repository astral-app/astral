use crate::algorithm::flex_direction::{dimension, flex_end_edge, flex_start_edge};
use crate::enums::FlexDirection;
use crate::node::Node;

pub fn position_of_opposite_edge(
    position: f32,
    axis: FlexDirection,
    containing: &Node,
    node: &Node,
) -> f32 {
    containing.layout.measured_dimension(dimension(axis))
        - node.layout.measured_dimension(dimension(axis))
        - position
}

pub fn set_child_trailing_position(node: &Node, child: &mut Node, axis: FlexDirection) {
    let position = position_of_opposite_edge(
        child.layout.position(flex_start_edge(axis)),
        axis,
        node,
        child,
    );
    child.set_layout_position(position, flex_end_edge(axis));
}

pub fn needs_trailing_position(axis: FlexDirection) -> bool {
    matches!(
        axis,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    )
}
