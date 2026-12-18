use crate::algorithm::align::resolve_child_alignment;
use crate::algorithm::bound_axis::bound_axis;
use crate::algorithm::calculate_layout::{
    LayoutData, LayoutPassReason, calculate_layout_internal, cleanup_contents_nodes_recursively,
};
use crate::algorithm::flex_direction::{
    dimension, flex_end_edge, flex_start_edge, inline_start_edge, is_row, resolve_cross_direction,
    resolve_direction,
};
use crate::algorithm::trailing_position::{
    needs_trailing_position, position_of_opposite_edge, set_child_trailing_position,
};
use crate::enums::{
    Align, Dimension, Direction, Display, Errata, FlexDirection, Justify, PhysicalEdge,
    PositionType, Wrap,
};
use crate::node::{Node, SizingMode};
use crate::numeric::{UNDEFINED, is_defined, is_undefined};

fn includes_padding(child: &Node) -> bool {
    !child.has_errata(Errata::ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING)
}

fn set_flex_start_layout_position(
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut position =
        child
            .style
            .compute_flex_start_margin(axis, direction, containing_block_width)
            + parent.layout.border(flex_start_edge(axis));
    if includes_padding(child) {
        position += parent.layout.padding(flex_start_edge(axis));
    }
    child.set_layout_position(position, flex_start_edge(axis));
}

fn set_flex_end_layout_position(
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut flex_end_position = parent.layout.border(flex_end_edge(axis))
        + child
            .style
            .compute_flex_end_margin(axis, direction, containing_block_width);
    if includes_padding(child) {
        flex_end_position += parent.layout.padding(flex_end_edge(axis));
    }
    let position = position_of_opposite_edge(flex_end_position, axis, parent, child);
    child.set_layout_position(position, flex_start_edge(axis));
}

fn set_center_layout_position(
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut parent_content_box_size = parent.layout.measured_dimension(dimension(axis))
        - parent.layout.border(flex_start_edge(axis))
        - parent.layout.border(flex_end_edge(axis));
    if includes_padding(child) {
        parent_content_box_size -= parent.layout.padding(flex_start_edge(axis));
        parent_content_box_size -= parent.layout.padding(flex_end_edge(axis));
    }
    let child_outer_size = child.layout.measured_dimension(dimension(axis))
        + child
            .style
            .compute_margin_for_axis(axis, containing_block_width);
    let mut position = (parent_content_box_size - child_outer_size) / 2.0
        + parent.layout.border(flex_start_edge(axis))
        + child
            .style
            .compute_flex_start_margin(axis, direction, containing_block_width);
    if includes_padding(child) {
        position += parent.layout.padding(flex_start_edge(axis));
    }
    child.set_layout_position(position, flex_start_edge(axis));
}

fn justify_absolute_child(
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    main_axis: FlexDirection,
    containing_block_width: f32,
) {
    match parent.style.justify_content {
        Justify::Start
        | Justify::Auto
        | Justify::Stretch
        | Justify::FlexStart
        | Justify::SpaceBetween => {
            set_flex_start_layout_position(
                parent,
                child,
                direction,
                main_axis,
                containing_block_width,
            );
        }
        Justify::End | Justify::FlexEnd => {
            set_flex_end_layout_position(
                parent,
                child,
                direction,
                main_axis,
                containing_block_width,
            );
        }
        Justify::Center | Justify::SpaceAround | Justify::SpaceEvenly => {
            set_center_layout_position(parent, child, direction, main_axis, containing_block_width);
        }
    }
}

fn align_absolute_child(
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    cross_axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut item_align = resolve_child_alignment(parent, child);
    if parent.style.flex_wrap == Wrap::WrapReverse {
        if item_align == Align::FlexEnd {
            item_align = Align::FlexStart;
        } else if item_align != Align::Center {
            item_align = Align::FlexEnd;
        }
    }
    match item_align {
        Align::End | Align::FlexEnd => {
            set_flex_end_layout_position(
                parent,
                child,
                direction,
                cross_axis,
                containing_block_width,
            );
        }
        Align::Center => {
            set_center_layout_position(parent, child, direction, cross_axis, containing_block_width)
        }
        _ => set_flex_start_layout_position(
            parent,
            child,
            direction,
            cross_axis,
            containing_block_width,
        ),
    }
}

fn position_absolute_child(
    containing: &Node,
    parent: &Node,
    child: &mut Node,
    direction: Direction,
    axis: FlexDirection,
    is_main_axis: bool,
    containing_block_width: f32,
    containing_block_height: f32,
) {
    let containing_block_size = if is_row(axis) {
        containing_block_width
    } else {
        containing_block_height
    };
    if child
        .style
        .is_inline_start_position_defined(axis, direction)
        && !child.style.is_inline_start_position_auto(axis, direction)
    {
        let relative_to_inline_start =
            child
                .style
                .compute_inline_start_position(axis, direction, containing_block_size)
                + containing
                    .style
                    .compute_inline_start_border(axis, direction)
                + child
                    .style
                    .compute_inline_start_margin(axis, direction, containing_block_size);
        let relative_to_flex_start = if inline_start_edge(axis, direction) != flex_start_edge(axis)
        {
            position_of_opposite_edge(relative_to_inline_start, axis, containing, child)
        } else {
            relative_to_inline_start
        };
        child.set_layout_position(relative_to_flex_start, flex_start_edge(axis));
    } else if child.style.is_inline_end_position_defined(axis, direction)
        && !child.style.is_inline_end_position_auto(axis, direction)
    {
        let relative_to_inline_start = containing.layout.measured_dimension(dimension(axis))
            - child.layout.measured_dimension(dimension(axis))
            - containing.style.compute_inline_end_border(axis, direction)
            - child
                .style
                .compute_inline_end_margin(axis, direction, containing_block_size)
            - child
                .style
                .compute_inline_end_position(axis, direction, containing_block_size);
        let relative_to_flex_start = if inline_start_edge(axis, direction) != flex_start_edge(axis)
        {
            position_of_opposite_edge(relative_to_inline_start, axis, containing, child)
        } else {
            relative_to_inline_start
        };
        child.set_layout_position(relative_to_flex_start, flex_start_edge(axis));
    } else if is_main_axis {
        justify_absolute_child(parent, child, direction, axis, containing_block_width);
    } else {
        align_absolute_child(parent, child, direction, axis, containing_block_width);
    }
}

fn inset_size(
    containing: &Node,
    child: &Node,
    axis: FlexDirection,
    direction: Direction,
    block_size: f32,
) -> f32 {
    let dimension = if is_row(axis) {
        Dimension::Width
    } else {
        Dimension::Height
    };
    containing.layout.measured_dimension(dimension)
        - (containing.style.compute_flex_start_border(axis, direction)
            + containing.style.compute_flex_end_border(axis, direction))
        - (child
            .style
            .compute_flex_start_position(axis, direction, block_size)
            + child
                .style
                .compute_flex_end_position(axis, direction, block_size))
}

fn has_both_insets(child: &Node, axis: FlexDirection, direction: Direction) -> bool {
    child.style.is_flex_start_position_defined(axis, direction)
        && child.style.is_flex_end_position_defined(axis, direction)
        && !child.style.is_flex_start_position_auto(axis, direction)
        && !child.style.is_flex_end_position_auto(axis, direction)
}

pub fn layout_absolute_child(
    containing: *mut Node,
    node: *mut Node,
    child_ptr: *mut Node,
    containing_block_width: f32,
    containing_block_height: f32,
    width_mode: SizingMode,
    direction: Direction,
    data: &mut LayoutData,
    depth: u32,
    generation: u32,
) {
    let node_ref = unsafe { &*node };
    let main_axis = resolve_direction(node_ref.style.flex_direction, direction);
    let cross_axis = resolve_cross_direction(main_axis, direction);
    let is_main_axis_row = is_row(main_axis);
    let mut child_width = UNDEFINED;
    let mut child_height = UNDEFINED;

    {
        let child = unsafe { &*child_ptr };
        let containing_ref = unsafe { &*containing };
        let margin_row = child
            .style
            .compute_margin_for_axis(FlexDirection::Row, containing_block_width);
        let margin_column = child
            .style
            .compute_margin_for_axis(FlexDirection::Column, containing_block_width);

        if child.has_definite_length(Dimension::Width, containing_block_width) {
            child_width = child.resolved_dimension(
                direction,
                Dimension::Width,
                containing_block_width,
                containing_block_width,
            ) + margin_row;
        } else if has_both_insets(child, FlexDirection::Row, direction) {
            child_width = inset_size(
                containing_ref,
                child,
                FlexDirection::Row,
                direction,
                containing_block_width,
            );
            child_width = bound_axis(
                child,
                FlexDirection::Row,
                direction,
                child_width,
                containing_block_width,
                containing_block_width,
            );
        }

        if child.has_definite_length(Dimension::Height, containing_block_height) {
            child_height = child.resolved_dimension(
                direction,
                Dimension::Height,
                containing_block_height,
                containing_block_width,
            ) + margin_column;
        } else if has_both_insets(child, FlexDirection::Column, direction) {
            child_height = inset_size(
                containing_ref,
                child,
                FlexDirection::Column,
                direction,
                containing_block_height,
            );
            child_height = bound_axis(
                child,
                FlexDirection::Column,
                direction,
                child_height,
                containing_block_height,
                containing_block_width,
            );
        }

        let aspect_ratio = child.style.aspect_ratio();
        if (is_undefined(child_width) ^ is_undefined(child_height)) && is_defined(aspect_ratio) {
            if is_undefined(child_width) {
                child_width = margin_row + (child_height - margin_column) * aspect_ratio;
            } else if is_undefined(child_height) {
                child_height = margin_column + (child_width - margin_row) / aspect_ratio;
            }
        }
    }

    if is_undefined(child_width) || is_undefined(child_height) {
        let mut child_width_mode = if is_undefined(child_width) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
        let child_height_mode = if is_undefined(child_height) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
        if !is_main_axis_row
            && is_undefined(child_width)
            && width_mode != SizingMode::MaxContent
            && is_defined(containing_block_width)
            && containing_block_width > 0.0
        {
            child_width = containing_block_width;
            child_width_mode = SizingMode::FitContent;
        }
        calculate_layout_internal(
            child_ptr,
            child_width,
            child_height,
            direction,
            child_width_mode,
            child_height_mode,
            containing_block_width,
            containing_block_height,
            false,
            LayoutPassReason::AbsMeasureChild,
            data,
            depth,
            generation,
        );
        let child = unsafe { &*child_ptr };
        child_width = child.layout.measured_dimension(Dimension::Width)
            + child
                .style
                .compute_margin_for_axis(FlexDirection::Row, containing_block_width);
        child_height = child.layout.measured_dimension(Dimension::Height)
            + child
                .style
                .compute_margin_for_axis(FlexDirection::Column, containing_block_width);
    }

    calculate_layout_internal(
        child_ptr,
        child_width,
        child_height,
        direction,
        SizingMode::StretchFit,
        SizingMode::StretchFit,
        containing_block_width,
        containing_block_height,
        true,
        LayoutPassReason::AbsLayout,
        data,
        depth,
        generation,
    );

    let containing_ref = unsafe { &*containing };
    let node_ref = unsafe { &*node };
    let child = unsafe { &mut *child_ptr };
    position_absolute_child(
        containing_ref,
        node_ref,
        child,
        direction,
        main_axis,
        true,
        containing_block_width,
        containing_block_height,
    );
    position_absolute_child(
        containing_ref,
        node_ref,
        child,
        direction,
        cross_axis,
        false,
        containing_block_width,
        containing_block_height,
    );
}

pub fn layout_absolute_descendants(
    containing: *mut Node,
    current: *mut Node,
    width_sizing_mode: SizingMode,
    current_direction: Direction,
    data: &mut LayoutData,
    current_depth: u32,
    generation: u32,
    current_left_offset: f32,
    current_top_offset: f32,
    containing_available_inner_width: f32,
    containing_available_inner_height: f32,
) -> bool {
    let mut has_new_layout = false;
    for child_ptr in unsafe { (*current).layout_children() } {
        let child = unsafe { &mut *child_ptr };
        if child.style.display == Display::None {
            continue;
        }
        if child.style.position_type == PositionType::Absolute {
            let current_ref = unsafe { &*current };
            let containing_ref = unsafe { &*containing };
            let absolute_errata =
                current_ref.has_errata(Errata::ABSOLUTE_PERCENT_AGAINST_INNER_SIZE);
            let containing_block_width = if absolute_errata {
                containing_available_inner_width
            } else {
                containing_ref.layout.measured_dimension(Dimension::Width)
                    - containing_ref
                        .style
                        .compute_border_for_axis(FlexDirection::Row)
            };
            let containing_block_height = if absolute_errata {
                containing_available_inner_height
            } else {
                containing_ref.layout.measured_dimension(Dimension::Height)
                    - containing_ref
                        .style
                        .compute_border_for_axis(FlexDirection::Column)
            };
            layout_absolute_child(
                containing,
                current,
                child_ptr,
                containing_block_width,
                containing_block_height,
                width_sizing_mode,
                current_direction,
                data,
                current_depth,
                generation,
            );
            let child = unsafe { &mut *child_ptr };
            let current_ref = unsafe { &*current };
            let containing_ref = unsafe { &*containing };
            has_new_layout = has_new_layout || child.has_new_layout;
            let parent_main_axis =
                resolve_direction(current_ref.style.flex_direction, current_direction);
            let parent_cross_axis = resolve_cross_direction(parent_main_axis, current_direction);
            let horizontal_insets_defined = child.style.horizontal_insets_defined();
            let vertical_insets_defined = child.style.vertical_insets_defined();
            if needs_trailing_position(parent_main_axis) {
                let main_insets_defined = if is_row(parent_main_axis) {
                    horizontal_insets_defined
                } else {
                    vertical_insets_defined
                };
                let reference = if main_insets_defined {
                    containing_ref
                } else {
                    current_ref
                };
                set_child_trailing_position(reference, child, parent_main_axis);
            }
            if needs_trailing_position(parent_cross_axis) {
                let cross_insets_defined = if is_row(parent_cross_axis) {
                    horizontal_insets_defined
                } else {
                    vertical_insets_defined
                };
                let reference = if cross_insets_defined {
                    containing_ref
                } else {
                    current_ref
                };
                set_child_trailing_position(reference, child, parent_cross_axis);
            }
            let left = child.layout.position(PhysicalEdge::Left);
            let top = child.layout.position(PhysicalEdge::Top);
            let left_from_parent = if horizontal_insets_defined {
                left - current_left_offset
            } else {
                left
            };
            let top_from_parent = if vertical_insets_defined {
                top - current_top_offset
            } else {
                top
            };
            child.set_layout_position(left_from_parent, PhysicalEdge::Left);
            child.set_layout_position(top_from_parent, PhysicalEdge::Top);
        } else if child.style.position_type == PositionType::Static
            && !child.always_forms_containing_block
        {
            child.clone_children_if_needed();
            let child_direction = child.resolve_direction(current_direction);
            let child_left = current_left_offset + child.layout.position(PhysicalEdge::Left);
            let child_top = current_top_offset + child.layout.position(PhysicalEdge::Top);
            has_new_layout = layout_absolute_descendants(
                containing,
                child_ptr,
                width_sizing_mode,
                child_direction,
                data,
                current_depth + 1,
                generation,
                child_left,
                child_top,
                containing_available_inner_width,
                containing_available_inner_height,
            ) || has_new_layout;
            cleanup_contents_nodes_recursively(child_ptr, has_new_layout);
            if has_new_layout {
                unsafe { (*child_ptr).has_new_layout = has_new_layout };
            }
        }
    }
    has_new_layout
}
