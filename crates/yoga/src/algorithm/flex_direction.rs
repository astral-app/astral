use crate::enums::{Dimension, Direction, FlexDirection, PhysicalEdge};

pub fn is_row(direction: FlexDirection) -> bool {
    matches!(direction, FlexDirection::Row | FlexDirection::RowReverse)
}

pub fn is_column(direction: FlexDirection) -> bool {
    matches!(
        direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    )
}

pub fn resolve_direction(flex_direction: FlexDirection, direction: Direction) -> FlexDirection {
    if direction == Direction::Rtl {
        if flex_direction == FlexDirection::Row {
            return FlexDirection::RowReverse;
        }
        if flex_direction == FlexDirection::RowReverse {
            return FlexDirection::Row;
        }
    }
    flex_direction
}

pub fn resolve_cross_direction(
    flex_direction: FlexDirection,
    direction: Direction,
) -> FlexDirection {
    if is_column(flex_direction) {
        resolve_direction(FlexDirection::Row, direction)
    } else {
        FlexDirection::Column
    }
}

pub fn flex_start_edge(direction: FlexDirection) -> PhysicalEdge {
    match direction {
        FlexDirection::Column => PhysicalEdge::Top,
        FlexDirection::ColumnReverse => PhysicalEdge::Bottom,
        FlexDirection::Row => PhysicalEdge::Left,
        FlexDirection::RowReverse => PhysicalEdge::Right,
    }
}

pub fn flex_end_edge(direction: FlexDirection) -> PhysicalEdge {
    match direction {
        FlexDirection::Column => PhysicalEdge::Bottom,
        FlexDirection::ColumnReverse => PhysicalEdge::Top,
        FlexDirection::Row => PhysicalEdge::Right,
        FlexDirection::RowReverse => PhysicalEdge::Left,
    }
}

pub fn inline_start_edge(flex_direction: FlexDirection, direction: Direction) -> PhysicalEdge {
    if is_row(flex_direction) {
        if direction == Direction::Rtl {
            PhysicalEdge::Right
        } else {
            PhysicalEdge::Left
        }
    } else {
        PhysicalEdge::Top
    }
}

pub fn inline_end_edge(flex_direction: FlexDirection, direction: Direction) -> PhysicalEdge {
    if is_row(flex_direction) {
        if direction == Direction::Rtl {
            PhysicalEdge::Left
        } else {
            PhysicalEdge::Right
        }
    } else {
        PhysicalEdge::Bottom
    }
}

pub fn dimension(direction: FlexDirection) -> Dimension {
    if is_column(direction) {
        Dimension::Height
    } else {
        Dimension::Width
    }
}
