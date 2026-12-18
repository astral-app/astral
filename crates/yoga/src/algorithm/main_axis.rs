use crate::algorithm::align::{fallback_justify, resolve_child_alignment};
use crate::algorithm::baseline::calculate_baseline;
use crate::algorithm::bound_axis::bound_axis_within_min_and_max;
use crate::algorithm::calculate_layout::node;
use crate::algorithm::flex_direction::{dimension, flex_start_edge, is_row};
use crate::algorithm::flex_line::{FlexLine, calculate_flex_line};
use crate::algorithm::min_content::{
    compute_min_content_inner_width_of_flexed_row, compute_min_content_main_size,
    wrapping_row_content_width,
};
use crate::algorithm::ordered_children::ordered_children;
use crate::enums::{Align, Dimension, Direction, Errata, FlexDirection, Justify, Overflow};
use crate::node::{Node, SizingMode};
use crate::numeric::{UNDEFINED, is_defined, is_undefined, max_or_defined, min_or_defined};

pub struct JustifyContext {
    pub main_axis: FlexDirection,
    pub cross_axis: FlexDirection,
    pub direction: Direction,
    pub sizing_mode_main_dim: SizingMode,
    pub sizing_mode_cross_dim: SizingMode,
    pub main_axis_owner_size: f32,
    pub owner_width: f32,
    pub available_inner_main_dim: f32,
    pub available_inner_cross_dim: f32,
    pub available_inner_width: f32,
    pub item_owner_main_size: f32,
    pub item_owner_width: f32,
    pub perform_layout: bool,
    pub is_node_baseline_layout: bool,
}

pub fn justify_main_axis(container_ptr: *mut Node, line: &mut FlexLine, context: &JustifyContext) {
    let container = node(container_ptr);
    let style = &container.style;
    let main_axis = context.main_axis;
    let direction = context.direction;
    let leading_padding_and_border_main =
        style.compute_flex_start_padding_and_border(main_axis, direction, context.owner_width);
    let trailing_padding_and_border_main =
        style.compute_flex_end_padding_and_border(main_axis, direction, context.owner_width);
    let gap = style.compute_gap_for_axis(main_axis, context.available_inner_main_dim);

    if context.sizing_mode_main_dim == SizingMode::FitContent
        && line.layout.remaining_free_space > 0.0
    {
        let resolved_min = style.resolved_min_dimension(
            direction,
            dimension(main_axis),
            context.main_axis_owner_size,
            context.owner_width,
        );
        if style.min_dimension(dimension(main_axis)).is_defined() && is_defined(resolved_min) {
            let min_available_main_dim =
                resolved_min - leading_padding_and_border_main - trailing_padding_and_border_main;
            let occupied = context.available_inner_main_dim - line.layout.remaining_free_space;
            line.layout.remaining_free_space =
                max_or_defined(0.0, min_available_main_dim - occupied);
        } else {
            line.layout.remaining_free_space = 0.0;
        }
    }

    let remaining = line.layout.remaining_free_space;
    let mut leading_main_dim = 0.0;
    let mut between_main_dim = gap;
    let justify_content = if remaining >= 0.0 {
        style.justify_content
    } else {
        fallback_justify(style.justify_content)
    };
    let count = line.items_in_flow.len();
    if line.number_of_auto_margins == 0 {
        match justify_content {
            Justify::Center => leading_main_dim = remaining / 2.0,
            Justify::FlexEnd => leading_main_dim = remaining,
            Justify::SpaceBetween if count > 1 => {
                between_main_dim += remaining / (count - 1) as f32
            }
            Justify::SpaceEvenly => {
                leading_main_dim = remaining / (count + 1) as f32;
                between_main_dim += leading_main_dim;
            }
            Justify::SpaceAround if count > 0 => {
                leading_main_dim = 0.5 * remaining / count as f32;
                between_main_dim += leading_main_dim * 2.0;
            }
            _ => {}
        }
    }

    line.layout.main_dim = leading_padding_and_border_main + leading_main_dim;
    line.layout.cross_dim = 0.0;
    let mut max_ascent = 0.0;
    let mut max_descent = 0.0;
    let last = line.items_in_flow.last().copied();
    for &child_ptr in &line.items_in_flow {
        let child = node(child_ptr);
        if child.style.flex_start_margin_is_auto(main_axis, direction) && remaining > 0.0 {
            line.layout.main_dim += remaining / line.number_of_auto_margins as f32;
        }
        if context.perform_layout {
            let position = child.layout.position(flex_start_edge(main_axis)) + line.layout.main_dim;
            child.set_layout_position(position, flex_start_edge(main_axis));
        }
        if Some(child_ptr) != last {
            line.layout.main_dim += between_main_dim;
        }
        if child.style.flex_end_margin_is_auto(main_axis, direction) && remaining > 0.0 {
            line.layout.main_dim += remaining / line.number_of_auto_margins as f32;
        }
        let can_skip_flex =
            !context.perform_layout && context.sizing_mode_cross_dim == SizingMode::StretchFit;
        if can_skip_flex {
            line.layout.main_dim += child
                .style
                .compute_margin_for_axis(main_axis, context.available_inner_width)
                + bound_axis_within_min_and_max(
                    child,
                    direction,
                    main_axis,
                    child.layout.computed_flex_basis,
                    context.item_owner_main_size,
                    context.item_owner_width,
                );
            line.layout.cross_dim = context.available_inner_cross_dim;
        } else {
            line.layout.main_dim +=
                child.dimension_with_margin(main_axis, context.available_inner_width);
            if context.is_node_baseline_layout
                && resolve_child_alignment(node(container_ptr), child) == Align::Baseline
            {
                let ascent = calculate_baseline(child)
                    + child.style.compute_flex_start_margin(
                        FlexDirection::Column,
                        direction,
                        context.available_inner_width,
                    );
                let descent = child.layout.measured_dimension(Dimension::Height)
                    + child.style.compute_margin_for_axis(
                        FlexDirection::Column,
                        context.available_inner_width,
                    )
                    - ascent;
                max_ascent = max_or_defined(max_ascent, ascent);
                max_descent = max_or_defined(max_descent, descent);
            } else {
                line.layout.cross_dim = max_or_defined(
                    line.layout.cross_dim,
                    child.dimension_with_margin(context.cross_axis, context.available_inner_width),
                );
            }
        }
    }
    line.layout.main_dim += trailing_padding_and_border_main;
    if context.is_node_baseline_layout {
        line.layout.cross_dim = max_or_defined(line.layout.cross_dim, max_ascent + max_descent);
    }
}

pub fn size_flex_line(
    use_row_contributions: bool,
    container_ptr: *mut Node,
    direction: Direction,
    main_axis: FlexDirection,
    main_axis_owner_size: f32,
    owner_width: f32,
    padding_and_border_axis_main: f32,
    sizing_mode_main_dim: SizingMode,
    content_main_dim: f32,
    total_flex_grow_factors: f32,
    available_inner_main_dim: &mut f32,
    owner_direction: Direction,
    owner_height: f32,
    available_inner_width: f32,
    generation: u32,
) -> bool {
    if sizing_mode_main_dim == SizingMode::StretchFit {
        return false;
    }
    let container = node(container_ptr);
    let main_dimension = dimension(main_axis);
    let min_inner_main_dim = container.style.resolved_min_dimension(
        direction,
        main_dimension,
        main_axis_owner_size,
        owner_width,
    ) - padding_and_border_axis_main;
    let max_inner_main_dim = container.style.resolved_max_dimension(
        direction,
        main_dimension,
        main_axis_owner_size,
        owner_width,
    ) - padding_and_border_axis_main;
    if is_defined(min_inner_main_dim) && content_main_dim < min_inner_main_dim {
        *available_inner_main_dim = min_inner_main_dim;
        return false;
    }
    if is_defined(max_inner_main_dim) && content_main_dim > max_inner_main_dim {
        *available_inner_main_dim = max_inner_main_dim;
        return false;
    }
    if container.has_errata(Errata::STRETCH_FLEX_BASIS) {
        return false;
    }
    if is_row(main_axis)
        && sizing_mode_main_dim == SizingMode::FitContent
        && content_main_dim > *available_inner_main_dim
        && !container.has_errata(Errata::FIT_CONTENT_ROW_KEEPS_MAX_CONTENT_WIDTH)
    {
        let mut min_content_inner_width = UNDEFINED;
        if use_row_contributions {
            min_content_inner_width = compute_min_content_inner_width_of_flexed_row(
                container_ptr,
                main_axis,
                direction,
                owner_width,
                owner_height,
                available_inner_width,
                generation,
            );
        }
        if is_undefined(min_content_inner_width) {
            min_content_inner_width = compute_min_content_main_size(
                container_ptr,
                main_axis,
                owner_direction,
                owner_width,
                owner_height,
                generation,
            )
            .size
                - padding_and_border_axis_main;
        }
        *available_inner_main_dim =
            max_or_defined(*available_inner_main_dim, min_content_inner_width);
        return false;
    }
    if total_flex_grow_factors == 0.0 || node(container_ptr).resolve_flex_grow() == 0.0 {
        *available_inner_main_dim = content_main_dim;
    }
    true
}

pub fn content_sized_row_width(
    container_ptr: *mut Node,
    direction: Direction,
    owner_direction: Direction,
    main_axis: FlexDirection,
    width_sizing_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    item_owner_main_size: f32,
    item_owner_width: f32,
    available_inner_width: f32,
    padding_and_border_axis_main: f32,
    margin_axis_row: f32,
    is_node_flex_wrap: bool,
    generation: u32,
) -> f32 {
    let mut sizing_mode_main_dim = width_sizing_mode;
    let mut available_inner_main_dim = available_inner_width;
    let content_main_dim_of_wrapping_row = if is_node_flex_wrap {
        wrapping_row_content_width(
            node(container_ptr),
            main_axis,
            direction,
            item_owner_main_size,
            item_owner_width,
            available_inner_width,
            available_inner_main_dim,
        )
    } else {
        UNDEFINED
    };
    if is_node_flex_wrap
        && sizing_mode_main_dim == SizingMode::FitContent
        && content_main_dim_of_wrapping_row > available_inner_main_dim
    {
        sizing_mode_main_dim = SizingMode::StretchFit;
    }
    let children = ordered_children(node(container_ptr));
    let mut cursor = 0;
    let line = calculate_flex_line(
        node(container_ptr),
        owner_direction,
        item_owner_width,
        item_owner_main_size,
        available_inner_width,
        available_inner_main_dim,
        &children,
        &mut cursor,
        0,
    );
    let content_main_dim = if is_defined(content_main_dim_of_wrapping_row) {
        content_main_dim_of_wrapping_row
    } else {
        line.size_consumed
    };
    let size_based_on_content = size_flex_line(
        true,
        container_ptr,
        direction,
        main_axis,
        owner_width,
        owner_width,
        padding_and_border_axis_main,
        sizing_mode_main_dim,
        content_main_dim,
        line.layout.total_flex_grow_factors,
        &mut available_inner_main_dim,
        owner_direction,
        owner_height,
        available_inner_width,
        generation,
    );
    let mut inner_width = content_main_dim;
    if !size_based_on_content && is_defined(available_inner_main_dim) {
        inner_width = available_inner_main_dim;
    }
    if node(container_ptr).style.overflow == Overflow::Scroll {
        inner_width = min_or_defined(inner_width, available_inner_main_dim);
    }
    if is_node_flex_wrap && width_sizing_mode == SizingMode::FitContent {
        inner_width = max_or_defined(
            inner_width,
            compute_min_content_main_size(
                container_ptr,
                main_axis,
                owner_direction,
                owner_width,
                owner_height,
                generation,
            )
            .size
                - padding_and_border_axis_main,
        );
    }
    inner_width + padding_and_border_axis_main + margin_axis_row
}
