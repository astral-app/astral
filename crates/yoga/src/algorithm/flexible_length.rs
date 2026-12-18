use crate::algorithm::align::resolve_child_alignment;
use crate::algorithm::bound_axis::{bound_axis, bound_axis_within_min_and_max};
use crate::algorithm::calculate_layout::{
    LayoutData, LayoutPassReason, calculate_layout_internal, constrain_max_size_for_mode, node,
};
use crate::algorithm::flex_basis::{
    can_stretch_indefinite_cross_size, has_stretchable_aspect_ratio_cross_size,
    is_automatic_cross_size, transfer_content_box_aspect_ratio, uses_content_box_aspect_ratio,
};
use crate::algorithm::flex_direction::{dimension, is_row};
use crate::algorithm::flex_line::{FlexFactorInUse, FlexLine};
use crate::algorithm::min_content::bound_axis_with_auto_min;
use crate::enums::{Align, Direction, Errata, FlexDirection, Wrap};
use crate::node::{FlexFreeze, Node, SizingMode};
use crate::numeric::{UNDEFINED, is_defined, is_undefined};

pub struct FlexContext {
    pub main_axis: FlexDirection,
    pub cross_axis: FlexDirection,
    pub direction: Direction,
    pub item_owner_width: f32,
    pub item_owner_main_size: f32,
    pub available_inner_cross_dim: f32,
    pub owner_main_dim_for_children: f32,
    pub available_inner_width: f32,
    pub owner_height_for_children: f32,
    pub main_axis_overflows: bool,
    pub sizing_mode_cross_dim: SizingMode,
    pub perform_layout: bool,
    pub depth: u32,
    pub generation: u32,
}

pub fn starts_frozen_with_flex_factor(
    container: &Node,
    child: &Node,
    main_axis: FlexDirection,
    direction: Direction,
    in_use: FlexFactorInUse,
    main_axis_owner_size: f32,
    owner_width: f32,
) -> bool {
    if in_use == FlexFactorInUse::None || container.has_errata(Errata::FLEX_FROM_CLAMPED_FLEX_BASIS)
    {
        return false;
    }
    let grows = in_use == FlexFactorInUse::Grow;
    let factor = if grows {
        child.resolve_flex_grow()
    } else {
        child.resolve_flex_shrink()
    };
    if is_undefined(factor) || factor == 0.0 {
        return false;
    }
    let base = child.layout.computed_flex_basis;
    let hypothetical = bound_axis_within_min_and_max(
        child,
        direction,
        main_axis,
        base,
        main_axis_owner_size,
        owner_width,
    );
    if grows {
        base > hypothetical
    } else {
        base < hypothetical
    }
}

pub fn flex_start_size(
    container: &Node,
    child: &Node,
    main_axis: FlexDirection,
    direction: Direction,
    in_use: FlexFactorInUse,
    main_axis_owner_size: f32,
    owner_width: f32,
) -> f32 {
    let base = child.layout.computed_flex_basis;
    let hypothetical = bound_axis_within_min_and_max(
        child,
        direction,
        main_axis,
        base,
        main_axis_owner_size,
        owner_width,
    );
    if in_use == FlexFactorInUse::None || container.has_errata(Errata::FLEX_FROM_CLAMPED_FLEX_BASIS)
    {
        return hypothetical;
    }
    let grows = in_use == FlexFactorInUse::Grow;
    let factor = if grows {
        child.resolve_flex_grow()
    } else {
        child.resolve_flex_shrink()
    };
    let is_frozen = is_undefined(factor)
        || factor == 0.0
        || if grows {
            base > hypothetical
        } else {
            base < hypothetical
        };
    if is_frozen { hypothetical } else { base }
}

fn resolve_cross_size_before_aspect_ratio(
    container: &Node,
    child: &Node,
    cross_axis: FlexDirection,
    direction: Direction,
    owner_cross_size: f32,
    available_inner_cross_dim: f32,
    available_inner_width: f32,
    margin_cross: f32,
    is_node_flex_wrap: bool,
    sizing_mode_cross_dim: SizingMode,
) -> Option<(f32, SizingMode)> {
    let style = &child.style;
    if !is_node_flex_wrap
        && is_defined(available_inner_cross_dim)
        && sizing_mode_cross_dim == SizingMode::StretchFit
        && has_stretchable_aspect_ratio_cross_size(child, cross_axis, owner_cross_size)
        && resolve_child_alignment(container, child) == Align::Stretch
        && !style.flex_start_margin_is_auto(cross_axis, direction)
        && !style.flex_end_margin_is_auto(cross_axis, direction)
    {
        return Some((available_inner_cross_dim, SizingMode::StretchFit));
    }
    let cross_dimension = dimension(cross_axis);
    if !child.has_definite_length(cross_dimension, owner_cross_size)
        || (child.processed_dimension(cross_dimension).is_percent()
            && sizing_mode_cross_dim != SizingMode::StretchFit)
    {
        return None;
    }
    let size = child.resolved_dimension(
        direction,
        cross_dimension,
        owner_cross_size,
        available_inner_width,
    ) + margin_cross;
    let mode = if is_undefined(size) {
        SizingMode::MaxContent
    } else {
        SizingMode::StretchFit
    };
    Some((size, mode))
}

fn distribute_free_space_second_pass(
    line: &mut FlexLine,
    container_ptr: *mut Node,
    context: &FlexContext,
    data: &mut LayoutData,
    factors_sum_below_one: bool,
) -> f32 {
    let main_axis = context.main_axis;
    let cross_axis = context.cross_axis;
    let direction = context.direction;
    let mut delta_free_space = 0.0;
    let is_main_axis_row = is_row(main_axis);
    let is_node_flex_wrap = node(container_ptr).style.flex_wrap != Wrap::NoWrap;
    let owner_cross_dim_for_children = if is_main_axis_row {
        context.owner_height_for_children
    } else {
        context.available_inner_cross_dim
    };

    for &child_ptr in &line.items_in_flow {
        let container = node(container_ptr);
        let child = node(child_ptr);
        let in_use = line.layout.flex_factor_in_use;
        let child_flex_basis = flex_start_size(
            container,
            child,
            main_axis,
            direction,
            in_use,
            context.item_owner_main_size,
            context.item_owner_width,
        );
        let mut updated_main_size = child_flex_basis;
        let starts_frozen = starts_frozen_with_flex_factor(
            container,
            child,
            main_axis,
            direction,
            in_use,
            context.item_owner_main_size,
            context.item_owner_width,
        );
        let remaining = line.layout.remaining_free_space;
        let bound_with_auto_min = |value: f32| {
            bound_axis_with_auto_min(
                child_ptr,
                main_axis,
                direction,
                value,
                context.owner_main_dim_for_children,
                context.item_owner_main_size,
                context.available_inner_width,
                context.owner_height_for_children,
                context.generation,
            )
        };

        if factors_sum_below_one && child.layout.flex_freeze != FlexFreeze::None {
            let target = if child.layout.flex_freeze == FlexFreeze::AtMaximum {
                f32::INFINITY
            } else {
                f32::NEG_INFINITY
            };
            updated_main_size = bound_with_auto_min(target);
        } else if !starts_frozen && is_defined(remaining) && remaining < 0.0 {
            let flex_shrink_scaled_factor = -child.resolve_flex_shrink() * child_flex_basis;
            if flex_shrink_scaled_factor != 0.0 {
                let total = line.layout.total_flex_shrink_scaled_factors;
                let child_size = if is_defined(total)
                    && ((!factors_sum_below_one && total.abs() < 1e-6) || total >= 0.0)
                {
                    child_flex_basis + flex_shrink_scaled_factor
                } else {
                    child_flex_basis + (remaining / total) * flex_shrink_scaled_factor
                };
                updated_main_size = bound_with_auto_min(child_size);
            }
        } else if !starts_frozen && is_defined(remaining) && remaining > 0.0 {
            let flex_grow_factor = node(child_ptr).resolve_flex_grow();
            if !flex_grow_factor.is_nan() && flex_grow_factor != 0.0 {
                updated_main_size = bound_with_auto_min(
                    child_flex_basis
                        + remaining / line.layout.total_flex_grow_factors * flex_grow_factor,
                );
            }
        }

        delta_free_space += updated_main_size - child_flex_basis;

        let container = node(container_ptr);
        let child = node(child_ptr);
        let margin_main = child
            .style
            .compute_margin_for_axis(main_axis, context.available_inner_width);
        let margin_cross = child
            .style
            .compute_margin_for_axis(cross_axis, context.available_inner_width);
        let mut child_cross_size;
        let mut child_main_size = updated_main_size + margin_main;
        let mut child_cross_mode;
        let mut child_main_mode = SizingMode::StretchFit;
        let align_item = resolve_child_alignment(container, child);
        let has_definite_cross_size =
            child.has_definite_length(dimension(cross_axis), context.available_inner_cross_dim);
        let aspect_ratio = child.style.aspect_ratio();
        let respect_cross_size = is_defined(aspect_ratio)
            && !child.has_errata(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE);

        if is_defined(aspect_ratio) {
            let resolved = if respect_cross_size {
                resolve_cross_size_before_aspect_ratio(
                    container,
                    child,
                    cross_axis,
                    direction,
                    owner_cross_dim_for_children,
                    context.available_inner_cross_dim,
                    context.available_inner_width,
                    margin_cross,
                    is_node_flex_wrap,
                    context.sizing_mode_cross_dim,
                )
            } else {
                None
            };
            match resolved {
                Some((size, mode)) => {
                    child_cross_size = size;
                    child_cross_mode = mode;
                }
                None => {
                    child_cross_size = if uses_content_box_aspect_ratio(child) {
                        transfer_content_box_aspect_ratio(
                            &child.style,
                            child_main_size - margin_main,
                            dimension(main_axis),
                            direction,
                            context.available_inner_width,
                        )
                    } else if is_main_axis_row {
                        (child_main_size - margin_main) / aspect_ratio
                    } else {
                        (child_main_size - margin_main) * aspect_ratio
                    };
                    child_cross_mode = SizingMode::StretchFit;
                    child_cross_size += margin_cross;
                }
            }
        } else if !context.available_inner_cross_dim.is_nan()
            && !has_definite_cross_size
            && context.sizing_mode_cross_dim == SizingMode::StretchFit
            && !(is_node_flex_wrap && context.main_axis_overflows)
            && align_item == Align::Stretch
            && !child.style.flex_start_margin_is_auto(cross_axis, direction)
            && !child.style.flex_end_margin_is_auto(cross_axis, direction)
        {
            child_cross_size = context.available_inner_cross_dim;
            child_cross_mode = SizingMode::StretchFit;
        } else if !has_definite_cross_size {
            child_cross_size = context.available_inner_cross_dim;
            child_cross_mode = if is_undefined(child_cross_size) {
                SizingMode::MaxContent
            } else {
                SizingMode::FitContent
            };
        } else {
            child_cross_size = child.resolved_dimension(
                direction,
                dimension(cross_axis),
                owner_cross_dim_for_children,
                context.available_inner_width,
            ) + margin_cross;
            let is_loose_percentage_measurement = child
                .processed_dimension(dimension(cross_axis))
                .is_percent()
                && context.sizing_mode_cross_dim != SizingMode::StretchFit;
            child_cross_mode = if is_undefined(child_cross_size) || is_loose_percentage_measurement
            {
                SizingMode::MaxContent
            } else {
                SizingMode::StretchFit
            };
        }

        constrain_max_size_for_mode(
            child,
            direction,
            main_axis,
            context.owner_main_dim_for_children,
            context.available_inner_width,
            &mut child_main_mode,
            &mut child_main_size,
        );
        constrain_max_size_for_mode(
            child,
            direction,
            cross_axis,
            owner_cross_dim_for_children,
            context.available_inner_width,
            &mut child_cross_mode,
            &mut child_cross_size,
        );

        let requires_stretch_layout = !has_definite_cross_size
            && (if respect_cross_size {
                is_automatic_cross_size(child, cross_axis)
            } else {
                can_stretch_indefinite_cross_size(container, child, cross_axis)
            })
            && align_item == Align::Stretch
            && !child.style.flex_start_margin_is_auto(cross_axis, direction)
            && !child.style.flex_end_margin_is_auto(cross_axis, direction);

        let child_width = if is_main_axis_row {
            child_main_size
        } else {
            child_cross_size
        };
        let child_height = if !is_main_axis_row {
            child_main_size
        } else {
            child_cross_size
        };
        let child_width_mode = if is_main_axis_row {
            child_main_mode
        } else {
            child_cross_mode
        };
        let child_height_mode = if !is_main_axis_row {
            child_main_mode
        } else {
            child_cross_mode
        };
        let needs_layout_for_baseline = container.is_dirty()
            && align_item == Align::Baseline
            && !child.has_baseline_func()
            && child.layout_child_count() != 0;
        let is_layout_pass =
            (context.perform_layout && !requires_stretch_layout) || needs_layout_for_baseline;
        let container_direction = container.layout.direction;

        calculate_layout_internal(
            child_ptr,
            child_width,
            child_height,
            container_direction,
            child_width_mode,
            child_height_mode,
            context.available_inner_width,
            context.owner_height_for_children,
            is_layout_pass,
            if is_layout_pass {
                LayoutPassReason::FlexLayout
            } else {
                LayoutPassReason::FlexMeasure
            },
            data,
            context.depth,
            context.generation,
        );
        let child_overflow = node(child_ptr).layout.had_overflow;
        let container = node(container_ptr);
        container.layout.had_overflow = container.layout.had_overflow || child_overflow;
    }
    delta_free_space
}

struct FlexedSizes {
    basis: f32,
    proposed: f32,
    bounded: f32,
}

fn distribute_free_space_first_pass(
    container_ptr: *mut Node,
    line: &mut FlexLine,
    context: &FlexContext,
    use_running_totals: bool,
) -> f32 {
    let main_axis = context.main_axis;
    let direction = context.direction;
    let mut delta_free_space = 0.0;
    let original_total_grow = line.layout.total_flex_grow_factors;
    let original_total_shrink = line.layout.total_flex_shrink_scaled_factors;
    let free_space = line.layout.remaining_free_space;
    let shrinks = free_space < 0.0;
    let grows = free_space > 0.0;
    if !shrinks && !grows {
        return 0.0;
    }
    let skips_empty_shrink_total =
        !node(container_ptr).has_errata(Errata::FLEX_FACTOR_SUM_BELOW_ONE_IGNORED);
    let in_use = line.layout.flex_factor_in_use;

    let flexed_sizes =
        |child_ptr: *mut Node, total_grow: f32, total_shrink: f32| -> Option<FlexedSizes> {
            let container = node(container_ptr);
            let child = node(child_ptr);
            let factor = if shrinks {
                child.resolve_flex_shrink()
            } else {
                child.resolve_flex_grow()
            };
            if is_undefined(factor)
                || factor == 0.0
                || starts_frozen_with_flex_factor(
                    container,
                    child,
                    main_axis,
                    direction,
                    in_use,
                    context.item_owner_main_size,
                    context.item_owner_width,
                )
            {
                return None;
            }
            let child_flex_basis = flex_start_size(
                container,
                child,
                main_axis,
                direction,
                in_use,
                context.item_owner_main_size,
                context.item_owner_width,
            );
            if shrinks {
                let scaled = -factor * child_flex_basis;
                if is_undefined(scaled)
                    || scaled == 0.0
                    || (skips_empty_shrink_total && total_shrink == 0.0)
                {
                    return None;
                }
                let base_main_size = child_flex_basis + free_space / total_shrink * scaled;
                let bounded = bound_axis_with_auto_min(
                    child_ptr,
                    main_axis,
                    direction,
                    base_main_size,
                    context.owner_main_dim_for_children,
                    context.item_owner_main_size,
                    context.available_inner_width,
                    context.owner_height_for_children,
                    context.generation,
                );
                return Some(FlexedSizes {
                    basis: child_flex_basis,
                    proposed: base_main_size,
                    bounded,
                });
            }
            let base_main_size = child_flex_basis + free_space / total_grow * factor;
            let bounded = bound_axis(
                child,
                main_axis,
                direction,
                base_main_size,
                context.owner_main_dim_for_children,
                context.available_inner_width,
            );
            Some(FlexedSizes {
                basis: child_flex_basis,
                proposed: base_main_size,
                bounded,
            })
        };

    let mut total_violation = 0.0;
    if !node(container_ptr).has_errata(Errata::FLEX_FROM_CLAMPED_FLEX_BASIS) {
        for &child in &line.items_in_flow {
            if let Some(sizes) = flexed_sizes(child, original_total_grow, original_total_shrink)
                && is_defined(sizes.proposed)
                && is_defined(sizes.bounded)
                && sizes.proposed != sizes.bounded
            {
                total_violation += sizes.bounded - sizes.proposed;
            }
        }
        if total_violation == 0.0 {
            return 0.0;
        }
    }

    for index in 0..line.items_in_flow.len() {
        let child_ptr = line.items_in_flow[index];
        let (total_grow, total_shrink) = if use_running_totals {
            (
                line.layout.total_flex_grow_factors,
                line.layout.total_flex_shrink_scaled_factors,
            )
        } else {
            (original_total_grow, original_total_shrink)
        };
        let Some(sizes) = flexed_sizes(child_ptr, total_grow, total_shrink) else {
            continue;
        };
        if is_undefined(sizes.proposed) || is_undefined(sizes.bounded) {
            continue;
        }
        let violation = sizes.bounded - sizes.proposed;
        if sizes.proposed == sizes.bounded || violation * total_violation < 0.0 {
            continue;
        }
        delta_free_space += sizes.bounded - sizes.basis;
        let child = node(child_ptr);
        child.layout.flex_freeze = if violation > 0.0 {
            FlexFreeze::AtMinimum
        } else {
            FlexFreeze::AtMaximum
        };
        if shrinks {
            line.layout.total_flex_shrink_scaled_factors -=
                -child.resolve_flex_shrink() * child.layout.computed_flex_basis;
        } else {
            line.layout.total_flex_grow_factors -= child.resolve_flex_grow();
        }
    }
    delta_free_space
}

fn limit_free_space_to_flex_factor_sum(
    container: &Node,
    line: &mut FlexLine,
    initial_free_space: f32,
    main_axis: FlexDirection,
    direction: Direction,
    item_owner_main_size: f32,
    item_owner_width: f32,
) -> bool {
    let in_use = line.layout.flex_factor_in_use;
    let mut sum = 0.0;
    let mut scaled_sum = 0.0;
    for &child_ptr in &line.items_in_flow {
        let child = node(child_ptr);
        let factor = if in_use == FlexFactorInUse::Grow {
            child.resolve_flex_grow()
        } else {
            child.resolve_flex_shrink()
        };
        if factor > 0.0
            && child.layout.flex_freeze == FlexFreeze::None
            && !starts_frozen_with_flex_factor(
                container,
                child,
                main_axis,
                direction,
                in_use,
                item_owner_main_size,
                item_owner_width,
            )
        {
            sum += factor;
            if sum >= 1.0 {
                return false;
            }
            scaled_sum -= factor * child.layout.computed_flex_basis;
        }
    }
    if sum == 0.0 {
        return false;
    }
    if in_use == FlexFactorInUse::Grow {
        line.layout.total_flex_grow_factors = sum;
    } else {
        line.layout.total_flex_shrink_scaled_factors = scaled_sum;
    }
    let limit = initial_free_space * sum;
    if limit.abs() < line.layout.remaining_free_space.abs() {
        line.layout.remaining_free_space = limit;
    }
    true
}

pub fn resolve_flexible_length(
    container_ptr: *mut Node,
    line: &mut FlexLine,
    context: &FlexContext,
    data: &mut LayoutData,
) {
    let original_free_space = line.layout.remaining_free_space;
    let original_total_grow = line.layout.total_flex_grow_factors;
    let container = node(container_ptr);
    let auto_min_resolved = container.has_errata(Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO);
    for &child_ptr in &line.items_in_flow {
        let layout = &mut node(child_ptr).layout;
        layout.computed_auto_min_main_size = UNDEFINED;
        layout.computed_auto_min_main_size_resolved = auto_min_resolved;
        layout.flex_freeze = FlexFreeze::None;
    }
    let applies_flex_factor_sum = !container.has_errata(Errata::FLEX_FACTOR_SUM_BELOW_ONE_IGNORED)
        && line.layout.flex_factor_in_use != FlexFactorInUse::None;
    let limit = |line: &mut FlexLine| {
        limit_free_space_to_flex_factor_sum(
            node(container_ptr),
            line,
            original_free_space,
            context.main_axis,
            context.direction,
            context.item_owner_main_size,
            context.item_owner_width,
        )
    };
    let mut factors_sum_below_one = applies_flex_factor_sum && limit(line);
    let use_running_totals = container.has_errata(Errata::FLEX_FIRST_PASS_USES_RUNNING_TOTALS)
        && !applies_flex_factor_sum;
    let frozen_items_flex =
        distribute_free_space_first_pass(container_ptr, line, context, use_running_totals);
    line.layout.remaining_free_space = original_free_space - frozen_items_flex;
    if applies_flex_factor_sum && limit(line) {
        factors_sum_below_one = true;
    }
    if original_total_grow != 0.0
        && line.layout.total_flex_grow_factors == 0.0
        && !use_running_totals
    {
        line.layout.remaining_free_space = original_free_space;
        line.layout.total_flex_grow_factors = original_total_grow;
    }
    let distributed = distribute_free_space_second_pass(
        line,
        container_ptr,
        context,
        data,
        factors_sum_below_one,
    );
    line.layout.remaining_free_space = original_free_space - distributed;
}
