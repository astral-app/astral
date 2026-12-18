use std::sync::atomic::{AtomicU32, Ordering};

use crate::algorithm::absolute_layout::layout_absolute_descendants;
use crate::algorithm::align::{fallback_align, resolve_child_alignment};
use crate::algorithm::baseline::{calculate_baseline, is_baseline_layout};
use crate::algorithm::bound_axis::{
    bound_axis, bound_axis_within_min_and_max, padding_and_border_for_axis,
};
use crate::algorithm::cache::can_use_cached_measurement;
use crate::algorithm::flex_basis::{
    aspect_ratio_respects_cross_size, compute_flex_basis_for_children,
    has_conflicting_width_bounds, has_stretchable_cross_size, is_automatic_cross_size,
    transfer_content_box_aspect_ratio, uses_content_box_aspect_ratio,
};
use crate::algorithm::flex_direction::{
    dimension, flex_end_edge, flex_start_edge, is_column, is_row, resolve_cross_direction,
    resolve_direction,
};
use crate::algorithm::flex_line::{FlexFactorInUse, calculate_flex_line};
use crate::algorithm::flexible_length::{
    FlexContext, flex_start_size, resolve_flexible_length, starts_frozen_with_flex_factor,
};
use crate::algorithm::main_axis::{
    JustifyContext, content_sized_row_width, justify_main_axis, size_flex_line,
};
use crate::algorithm::min_content::{calculate_available_inner_dimension, is_cache_stale};
use crate::algorithm::ordered_children::ordered_children;
use crate::algorithm::pixel_grid::{round_layout_results_to_pixel_grid, round_node_to_pixel_grid};
use crate::algorithm::trailing_position::{needs_trailing_position, set_child_trailing_position};
use crate::enums::{
    Align, Dimension, Direction, Display, Errata, ExperimentalFeature, FlexDirection, Overflow,
    PhysicalEdge, PositionType, Wrap,
};
use crate::node::{
    CachedMeasurement, LayoutResults, MAX_CACHED_MEASUREMENTS, Node, SizingMode,
    inexact_equals_array, measure_mode,
};
use crate::numeric::{
    UNDEFINED, inexact_equals, is_defined, is_undefined, max_or_defined, min_or_defined,
};

pub static CURRENT_GENERATION: AtomicU32 = AtomicU32::new(0);

pub fn next_generation() -> u32 {
    let mut current = CURRENT_GENERATION.load(Ordering::Relaxed);
    loop {
        let next = if current.wrapping_add(1) == 0 {
            1
        } else {
            current + 1
        };
        match CURRENT_GENERATION.compare_exchange_weak(
            current,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return next,
            Err(actual) => current = actual,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutPassReason {
    Initial,
    AbsLayout,
    Stretch,
    MultilineStretch,
    FlexLayout,
    MeasureChild,
    AbsMeasureChild,
    FlexMeasure,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutData {
    pub layouts: u32,
    pub measures: u32,
    pub max_measure_cache: u32,
    pub cached_layouts: u32,
    pub cached_measures: u32,
    pub measure_callbacks: u32,
}

pub(crate) fn node<'a>(pointer: *mut Node) -> &'a mut Node {
    unsafe { &mut *pointer }
}

pub(crate) fn is_indefinite_main_size_of_column_item(item: &Node, owner_height: f32) -> bool {
    if is_defined(owner_height) {
        return false;
    }
    let mut owner = item.owner();
    while !owner.is_null() && node(owner).style.display == Display::Contents {
        owner = node(owner).owner();
    }
    !owner.is_null()
        && is_column(node(owner).style.flex_direction)
        && is_undefined(
            item.processed_dimension(Dimension::Height)
                .resolve(owner_height),
        )
        && is_undefined(item.style.flex_basis.resolve(owner_height))
        && is_undefined(item.style.aspect_ratio())
}

pub fn constrain_max_size_for_mode(
    item: &Node,
    direction: Direction,
    axis: FlexDirection,
    owner_axis_size: f32,
    owner_width: f32,
    mode: &mut SizingMode,
    size: &mut f32,
) {
    let max_dimension =
        item.style
            .resolved_max_dimension(direction, dimension(axis), owner_axis_size, owner_width);
    if is_undefined(max_dimension) {
        return;
    }
    let max_size = max_dimension + item.style.compute_margin_for_axis(axis, owner_width);
    match *mode {
        SizingMode::StretchFit | SizingMode::FitContent => {
            if !(is_undefined(max_size) || *size < max_size) {
                *size = max_size;
            }
        }
        SizingMode::MaxContent => {
            if is_defined(max_size) {
                *mode = SizingMode::FitContent;
                *size = max_size;
            }
        }
    }
}

fn row_padding_and_border(layout: &LayoutResults) -> f32 {
    layout.padding(PhysicalEdge::Left)
        + layout.padding(PhysicalEdge::Right)
        + layout.border(PhysicalEdge::Left)
        + layout.border(PhysicalEdge::Right)
}

fn column_padding_and_border(layout: &LayoutResults) -> f32 {
    layout.padding(PhysicalEdge::Top)
        + layout.padding(PhysicalEdge::Bottom)
        + layout.border(PhysicalEdge::Top)
        + layout.border(PhysicalEdge::Bottom)
}

pub(crate) fn measure_node_with_measure_func(
    item: &mut Node,
    direction: Direction,
    mut available_width: f32,
    mut available_height: f32,
    width_mode: SizingMode,
    height_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    data: &mut LayoutData,
) {
    assert!(
        item.has_measure_func(),
        "Expected node to have custom measure function"
    );
    if width_mode == SizingMode::MaxContent {
        available_width = UNDEFINED;
    }
    if height_mode == SizingMode::MaxContent {
        available_height = UNDEFINED;
    }
    let padding_and_border_row = row_padding_and_border(&item.layout);
    let padding_and_border_column = column_padding_and_border(&item.layout);
    let inner_width = if is_undefined(available_width) {
        available_width
    } else {
        max_or_defined(0.0, available_width - padding_and_border_row)
    };
    let inner_height = if is_undefined(available_height) {
        available_height
    } else {
        max_or_defined(0.0, available_height - padding_and_border_column)
    };

    if width_mode == SizingMode::StretchFit && height_mode == SizingMode::StretchFit {
        let width = bound_axis(
            item,
            FlexDirection::Row,
            direction,
            available_width,
            owner_width,
            owner_width,
        );
        item.set_layout_measured_dimension(width, Dimension::Width);
        let height = bound_axis(
            item,
            FlexDirection::Column,
            direction,
            available_height,
            owner_height,
            owner_width,
        );
        item.set_layout_measured_dimension(height, Dimension::Height);
    } else {
        let measured = item.measure(
            inner_width,
            measure_mode(width_mode),
            inner_height,
            measure_mode(height_mode),
        );
        data.measure_callbacks += 1;
        let width = bound_axis(
            item,
            FlexDirection::Row,
            direction,
            if matches!(width_mode, SizingMode::MaxContent | SizingMode::FitContent) {
                measured.width + padding_and_border_row
            } else {
                available_width
            },
            owner_width,
            owner_width,
        );
        item.set_layout_measured_dimension(width, Dimension::Width);
        let height = bound_axis(
            item,
            FlexDirection::Column,
            direction,
            if matches!(height_mode, SizingMode::MaxContent | SizingMode::FitContent) {
                measured.height + padding_and_border_column
            } else {
                available_height
            },
            owner_height,
            owner_width,
        );
        item.set_layout_measured_dimension(height, Dimension::Height);
    }
}

pub(crate) fn measure_node_without_children(
    item: &mut Node,
    direction: Direction,
    available_width: f32,
    available_height: f32,
    width_mode: SizingMode,
    height_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
) {
    let bound = |item: &Node, axis: FlexDirection, size: f32, owner_size: f32| {
        let start = flex_start_edge(axis);
        let end = flex_end_edge(axis);
        let layout = &item.layout;
        let padding_and_border = (layout.padding(start) + layout.border(start))
            + (layout.padding(end) + layout.border(end));
        max_or_defined(
            bound_axis_within_min_and_max(item, direction, axis, size, owner_size, owner_width),
            padding_and_border,
        )
    };
    let width = if matches!(width_mode, SizingMode::MaxContent | SizingMode::FitContent) {
        row_padding_and_border(&item.layout)
    } else {
        available_width
    };
    let measured_width = bound(item, FlexDirection::Row, width, owner_width);
    item.set_layout_measured_dimension(measured_width, Dimension::Width);
    let height = if matches!(height_mode, SizingMode::MaxContent | SizingMode::FitContent) {
        column_padding_and_border(&item.layout)
    } else {
        available_height
    };
    let measured_height = bound(item, FlexDirection::Column, height, owner_height);
    item.set_layout_measured_dimension(measured_height, Dimension::Height);
}

fn is_fixed_size(dim: f32, mode: SizingMode) -> bool {
    mode == SizingMode::StretchFit
        || (is_defined(dim) && mode == SizingMode::FitContent && dim <= 0.0)
}

pub(crate) fn measure_node_with_fixed_size(
    item: &mut Node,
    direction: Direction,
    available_width: f32,
    available_height: f32,
    width_mode: SizingMode,
    height_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
) -> bool {
    if !(is_fixed_size(available_width, width_mode) && is_fixed_size(available_height, height_mode))
    {
        return false;
    }
    let edge =
        |item: &Node, edge: PhysicalEdge| item.layout.padding(edge) + item.layout.border(edge);
    let width_value = if is_undefined(available_width)
        || (width_mode == SizingMode::FitContent && available_width < 0.0)
    {
        0.0
    } else {
        available_width
    };
    let width = max_or_defined(
        bound_axis_within_min_and_max(
            item,
            direction,
            FlexDirection::Row,
            width_value,
            owner_width,
            owner_width,
        ),
        edge(item, PhysicalEdge::Left) + edge(item, PhysicalEdge::Right),
    );
    item.set_layout_measured_dimension(width, Dimension::Width);
    let height_value = if is_undefined(available_height)
        || (height_mode == SizingMode::FitContent && available_height < 0.0)
    {
        0.0
    } else {
        available_height
    };
    let height = max_or_defined(
        bound_axis_within_min_and_max(
            item,
            direction,
            FlexDirection::Column,
            height_value,
            owner_height,
            owner_width,
        ),
        edge(item, PhysicalEdge::Top) + edge(item, PhysicalEdge::Bottom),
    );
    item.set_layout_measured_dimension(height, Dimension::Height);
    true
}

fn cached_measurement_equals(a: &CachedMeasurement, b: &CachedMeasurement) -> bool {
    let close = |x: f32, y: f32| (is_undefined(x) && is_undefined(y)) || x == y;
    a.width_sizing_mode == b.width_sizing_mode
        && a.height_sizing_mode == b.height_sizing_mode
        && a.has_definite_height == b.has_definite_height
        && close(a.available_width, b.available_width)
        && close(a.available_height, b.available_height)
        && close(a.computed_width, b.computed_width)
        && close(a.computed_height, b.computed_height)
        && close(a.owner_width, b.owner_width)
        && close(a.owner_height, b.owner_height)
}

fn layout_equals(a: &LayoutResults, b: &LayoutResults) -> bool {
    let edges = [
        PhysicalEdge::Left,
        PhysicalEdge::Top,
        PhysicalEdge::Right,
        PhysicalEdge::Bottom,
    ];
    let collect = |layout: &LayoutResults,
                   read: fn(&LayoutResults, PhysicalEdge) -> f32|
     -> [f32; 4] { edges.map(|edge| read(layout, edge)) };
    let dims = |layout: &LayoutResults| {
        [
            layout.dimension(Dimension::Width),
            layout.dimension(Dimension::Height),
        ]
    };
    let close = |x: f32, y: f32| (is_undefined(x) && is_undefined(y)) || x == y;
    inexact_equals_array(
        &collect(a, LayoutResults::position),
        &collect(b, LayoutResults::position),
    ) && inexact_equals_array(&dims(a), &dims(b))
        && inexact_equals_array(
            &collect(a, LayoutResults::margin),
            &collect(b, LayoutResults::margin),
        )
        && inexact_equals_array(
            &collect(a, LayoutResults::border),
            &collect(b, LayoutResults::border),
        )
        && inexact_equals_array(
            &collect(a, LayoutResults::padding),
            &collect(b, LayoutResults::padding),
        )
        && a.direction == b.direction
        && a.had_overflow == b.had_overflow
        && a.last_owner_direction == b.last_owner_direction
        && a.config_version == b.config_version
        && a.next_cached_measurements_index == b.next_cached_measurements_index
        && cached_measurement_equals(&a.cached_layout, &b.cached_layout)
        && close(a.computed_flex_basis, b.computed_flex_basis)
        && a.cached_measurements
            .iter()
            .zip(&b.cached_measurements)
            .all(|(x, y)| cached_measurement_equals(x, y))
        && close(
            a.measured_dimension(Dimension::Width),
            b.measured_dimension(Dimension::Width),
        )
        && close(
            a.measured_dimension(Dimension::Height),
            b.measured_dimension(Dimension::Height),
        )
}

fn is_layout_zeroed_out_recursively(item: &Node) -> bool {
    if !item.has_new_layout {
        return false;
    }
    let mut zeroed = LayoutResults::default();
    zeroed.set_dimension(Dimension::Width, 0.0);
    zeroed.set_dimension(Dimension::Height, 0.0);
    zeroed.config_version = item.layout.config_version;
    if !layout_equals(&item.layout, &zeroed) {
        return false;
    }
    item.children()
        .iter()
        .all(|child| is_layout_zeroed_out_recursively(node(*child)))
}

fn reset_to_zero(item: &mut Node) {
    item.layout = LayoutResults::default();
    item.set_layout_dimension(0.0, Dimension::Width);
    item.set_layout_dimension(0.0, Dimension::Height);
}

pub fn zero_out_layout_recursively(pointer: *mut Node) {
    let item = node(pointer);
    reset_to_zero(item);
    item.has_new_layout = true;
    for index in 0..item.child_count() {
        if is_layout_zeroed_out_recursively(node(item.child(index))) {
            continue;
        }
        item.clone_child_if_needed(index);
        zero_out_layout_recursively(item.child(index));
    }
}

pub fn cleanup_contents_nodes_recursively(pointer: *mut Node, did_perform_layout: bool) {
    let item = node(pointer);
    if !item.has_contents_children() {
        return;
    }
    item.clone_contents_children_if_needed();
    for child_pointer in item.children().to_vec() {
        let child = node(child_pointer);
        if child.style.display == Display::Contents {
            reset_to_zero(child);
            if did_perform_layout {
                child.has_new_layout = true;
            }
            child.set_dirty(false);
            child.clone_children_if_needed();
            cleanup_contents_nodes_recursively(child_pointer, did_perform_layout);
        }
    }
}

fn set_box_edges(item: &mut Node, direction: Direction, owner_width: f32) -> (f32, f32) {
    let row = resolve_direction(FlexDirection::Row, direction);
    let column = resolve_direction(FlexDirection::Column, direction);
    let start_edge = if direction == Direction::Ltr {
        PhysicalEdge::Left
    } else {
        PhysicalEdge::Right
    };
    let end_edge = if direction == Direction::Ltr {
        PhysicalEdge::Right
    } else {
        PhysicalEdge::Left
    };
    let style = &item.style;
    let margin_row_leading = style.compute_inline_start_margin(row, direction, owner_width);
    let margin_row_trailing = style.compute_inline_end_margin(row, direction, owner_width);
    let margin_column_leading = style.compute_inline_start_margin(column, direction, owner_width);
    let margin_column_trailing = style.compute_inline_end_margin(column, direction, owner_width);
    let borders = [
        (
            style.compute_inline_start_border(row, direction),
            start_edge,
        ),
        (style.compute_inline_end_border(row, direction), end_edge),
        (
            style.compute_inline_start_border(column, direction),
            PhysicalEdge::Top,
        ),
        (
            style.compute_inline_end_border(column, direction),
            PhysicalEdge::Bottom,
        ),
    ];
    let paddings = [
        (
            style.compute_inline_start_padding(row, direction, owner_width),
            start_edge,
        ),
        (
            style.compute_inline_end_padding(row, direction, owner_width),
            end_edge,
        ),
        (
            style.compute_inline_start_padding(column, direction, owner_width),
            PhysicalEdge::Top,
        ),
        (
            style.compute_inline_end_padding(column, direction, owner_width),
            PhysicalEdge::Bottom,
        ),
    ];
    item.layout.set_margin(start_edge, margin_row_leading);
    item.layout.set_margin(end_edge, margin_row_trailing);
    item.layout
        .set_margin(PhysicalEdge::Top, margin_column_leading);
    item.layout
        .set_margin(PhysicalEdge::Bottom, margin_column_trailing);
    for (value, edge) in borders {
        item.layout.set_border(edge, value);
    }
    for (value, edge) in paddings {
        item.layout.set_padding(edge, value);
    }
    (
        margin_row_leading + margin_row_trailing,
        margin_column_leading + margin_column_trailing,
    )
}

fn bounded_with_padding(
    item: &Node,
    direction: Direction,
    axis: FlexDirection,
    value: f32,
    owner_size: f32,
    owner_width: f32,
    padding_and_border: f32,
) -> f32 {
    max_or_defined(
        bound_axis_within_min_and_max(item, direction, axis, value, owner_size, owner_width),
        padding_and_border,
    )
}

fn calculate_layout_impl(
    pointer: *mut Node,
    available_width: f32,
    available_height: f32,
    owner_direction: Direction,
    width_sizing_mode: SizingMode,
    height_sizing_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    has_definite_height: bool,
    perform_layout: bool,
    data: &mut LayoutData,
    depth: u32,
    generation: u32,
) -> Option<f32> {
    assert!(
        !is_undefined(available_width) || width_sizing_mode == SizingMode::MaxContent,
        "availableWidth is indefinite so widthSizingMode must be SizingMode::MaxContent"
    );
    assert!(
        !is_undefined(available_height) || height_sizing_mode == SizingMode::MaxContent,
        "availableHeight is indefinite so heightSizingMode must be SizingMode::MaxContent"
    );
    if perform_layout {
        data.layouts += 1;
    } else {
        data.measures += 1;
    }
    let item = node(pointer);
    let direction = item.resolve_direction(owner_direction);
    item.layout.direction = direction;
    let fix_flex_basis_fit_content = item
        .config()
        .is_experimental_feature_enabled(ExperimentalFeature::FixFlexBasisFitContent);
    if fix_flex_basis_fit_content && perform_layout {
        item.layout.had_overflow = false;
    }
    let (margin_axis_row, margin_axis_column) = set_box_edges(item, direction, owner_width);

    if item.has_measure_func() {
        measure_node_with_measure_func(
            item,
            direction,
            available_width - margin_axis_row,
            available_height - margin_axis_column,
            width_sizing_mode,
            height_sizing_mode,
            owner_width,
            owner_height,
            data,
        );
        cleanup_contents_nodes_recursively(pointer, perform_layout);
        return None;
    }
    let child_count = item.layout_child_count();
    if child_count == 0 {
        measure_node_without_children(
            item,
            direction,
            available_width - margin_axis_row,
            available_height - margin_axis_column,
            width_sizing_mode,
            height_sizing_mode,
            owner_width,
            owner_height,
        );
        cleanup_contents_nodes_recursively(pointer, perform_layout);
        return None;
    }
    if !perform_layout
        && measure_node_with_fixed_size(
            item,
            direction,
            available_width - margin_axis_row,
            available_height - margin_axis_column,
            width_sizing_mode,
            height_sizing_mode,
            owner_width,
            owner_height,
        )
    {
        cleanup_contents_nodes_recursively(pointer, false);
        return None;
    }
    item.clone_children_if_needed();
    if !fix_flex_basis_fit_content || !perform_layout {
        item.layout.had_overflow = false;
    }
    cleanup_contents_nodes_recursively(pointer, perform_layout);

    let item = node(pointer);
    let main_axis = resolve_direction(item.style.flex_direction, direction);
    let cross_axis = resolve_cross_direction(main_axis, direction);
    let is_main_axis_row = is_row(main_axis);
    let is_node_flex_wrap = item.style.flex_wrap != Wrap::NoWrap;
    let main_axis_owner_size = if is_main_axis_row {
        owner_width
    } else {
        owner_height
    };
    let cross_axis_owner_size = if is_main_axis_row {
        owner_height
    } else {
        owner_width
    };
    let padding_and_border_axis_main =
        padding_and_border_for_axis(item, main_axis, direction, owner_width);
    let leading_padding_and_border_cross =
        item.style
            .compute_flex_start_padding_and_border(cross_axis, direction, owner_width);
    let padding_and_border_axis_cross = leading_padding_and_border_cross
        + item
            .style
            .compute_flex_end_padding_and_border(cross_axis, direction, owner_width);
    let mut sizing_mode_main_dim = if is_main_axis_row {
        width_sizing_mode
    } else {
        height_sizing_mode
    };
    let sizing_mode_cross_dim = if is_main_axis_row {
        height_sizing_mode
    } else {
        width_sizing_mode
    };
    let padding_and_border_axis_row = if is_main_axis_row {
        padding_and_border_axis_main
    } else {
        padding_and_border_axis_cross
    };
    let padding_and_border_axis_column = if is_main_axis_row {
        padding_and_border_axis_cross
    } else {
        padding_and_border_axis_main
    };

    let available_inner_width = calculate_available_inner_dimension(
        item,
        direction,
        Dimension::Width,
        available_width - margin_axis_row,
        padding_and_border_axis_row,
        owner_width,
        owner_width,
    );
    let available_inner_height = calculate_available_inner_dimension(
        item,
        direction,
        Dimension::Height,
        available_height - margin_axis_column,
        padding_and_border_axis_column,
        owner_height,
        owner_width,
    );
    let mut available_inner_main_dim = if is_main_axis_row {
        available_inner_width
    } else {
        available_inner_height
    };
    let available_inner_cross_dim = if is_main_axis_row {
        available_inner_height
    } else {
        available_inner_width
    };
    let owner_height_for_children = if has_definite_height {
        available_inner_height
    } else {
        UNDEFINED
    };
    let owner_cross_dim_for_children = if is_main_axis_row {
        owner_height_for_children
    } else {
        available_inner_width
    };
    let mut item_owner_main_size = if is_main_axis_row {
        available_inner_width
    } else {
        owner_height_for_children
    };
    let mut item_owner_width = available_inner_width;
    let use_legacy_item_owner_size =
        item.has_errata(Errata::FLEX_ITEM_PERCENT_MIN_MAX_AGAINST_CONTAINER_OWNER);
    if use_legacy_item_owner_size {
        item_owner_main_size = main_axis_owner_size;
        item_owner_width = owner_width;
    }
    let can_take_row_contributions = item.config().use_web_flex_basis()
        && is_main_axis_row
        && sizing_mode_main_dim != SizingMode::StretchFit
        && !item.has_contents_children()
        && !has_conflicting_width_bounds(item, direction, owner_width);

    let compute_bases = |use_row_contributions: bool, data: &mut LayoutData| {
        compute_flex_basis_for_children(
            use_row_contributions,
            pointer,
            available_inner_width,
            available_inner_height,
            available_inner_width,
            owner_height_for_children,
            width_sizing_mode,
            height_sizing_mode,
            direction,
            main_axis,
            perform_layout,
            data,
            depth,
            generation,
        )
    };
    let mut total_main_dim;
    if can_take_row_contributions {
        let bases = compute_bases(true, data);
        if bases.has_row_contribution {
            return Some(content_sized_row_width(
                pointer,
                direction,
                owner_direction,
                main_axis,
                width_sizing_mode,
                owner_width,
                owner_height,
                item_owner_main_size,
                item_owner_width,
                available_inner_width,
                padding_and_border_axis_main,
                margin_axis_row,
                is_node_flex_wrap,
                generation,
            ));
        }
        total_main_dim = bases.total_outer_flex_basis;
    } else {
        total_main_dim = compute_bases(false, data).total_outer_flex_basis;
    }
    if child_count > 1 {
        total_main_dim += node(pointer)
            .style
            .compute_gap_for_axis(main_axis, available_inner_main_dim)
            * (child_count - 1) as f32;
    }
    let main_axis_overflows =
        sizing_mode_main_dim != SizingMode::MaxContent && total_main_dim > available_inner_main_dim;
    if is_node_flex_wrap && main_axis_overflows && sizing_mode_main_dim == SizingMode::FitContent {
        sizing_mode_main_dim = SizingMode::StretchFit;
    }

    let ordered = ordered_children(node(pointer));
    let mut cursor = 0usize;
    let mut line_count = 0usize;
    let mut total_line_cross_dim = 0.0;
    let cross_axis_gap = node(pointer)
        .style
        .compute_gap_for_axis(cross_axis, available_inner_cross_dim);
    let mut max_line_main_dim = 0.0;
    let is_node_baseline_layout = is_baseline_layout(node(pointer));

    while cursor < ordered.len() {
        let mut line = calculate_flex_line(
            node(pointer),
            owner_direction,
            item_owner_width,
            item_owner_main_size,
            available_inner_width,
            available_inner_main_dim,
            &ordered,
            &mut cursor,
            line_count,
        );
        let can_skip_flex = !perform_layout && sizing_mode_cross_dim == SizingMode::StretchFit;
        let size_based_on_content = size_flex_line(
            false,
            pointer,
            direction,
            main_axis,
            main_axis_owner_size,
            owner_width,
            padding_and_border_axis_main,
            sizing_mode_main_dim,
            line.size_consumed,
            line.layout.total_flex_grow_factors,
            &mut available_inner_main_dim,
            owner_direction,
            owner_height,
            available_inner_width,
            generation,
        );
        if !size_based_on_content && is_defined(available_inner_main_dim) {
            line.layout.remaining_free_space = available_inner_main_dim - line.size_consumed;
        } else if line.size_consumed < 0.0 {
            line.layout.remaining_free_space = -line.size_consumed;
        }
        if line.layout.remaining_free_space > 0.0 {
            line.layout.flex_factor_in_use = FlexFactorInUse::Grow;
        } else if line.layout.remaining_free_space < 0.0 {
            line.layout.flex_factor_in_use = FlexFactorInUse::Shrink;
        }
        if !node(pointer).has_errata(Errata::FLEX_FROM_CLAMPED_FLEX_BASIS) {
            for &child_ptr in &line.items_in_flow {
                let container = node(pointer);
                let child = node(child_ptr);
                let in_use = line.layout.flex_factor_in_use;
                if starts_frozen_with_flex_factor(
                    container,
                    child,
                    main_axis,
                    direction,
                    in_use,
                    item_owner_main_size,
                    item_owner_width,
                ) {
                    if in_use == FlexFactorInUse::Grow {
                        line.layout.total_flex_grow_factors -= child.resolve_flex_grow();
                    } else {
                        line.layout.total_flex_shrink_scaled_factors -=
                            -child.resolve_flex_shrink() * child.layout.computed_flex_basis;
                    }
                }
                let hypothetical = flex_start_size(
                    container,
                    child,
                    main_axis,
                    direction,
                    FlexFactorInUse::None,
                    item_owner_main_size,
                    item_owner_width,
                );
                let start = flex_start_size(
                    container,
                    child,
                    main_axis,
                    direction,
                    in_use,
                    item_owner_main_size,
                    item_owner_width,
                );
                if start != hypothetical {
                    line.layout.remaining_free_space += hypothetical - start;
                }
            }
        }
        let owner_main_dim_for_children = if use_legacy_item_owner_size {
            if is_main_axis_row || has_definite_height {
                available_inner_main_dim
            } else {
                UNDEFINED
            }
        } else {
            item_owner_main_size
        };
        if !can_skip_flex {
            let context = FlexContext {
                main_axis,
                cross_axis,
                direction,
                item_owner_width,
                item_owner_main_size,
                available_inner_cross_dim,
                owner_main_dim_for_children,
                available_inner_width,
                owner_height_for_children,
                main_axis_overflows,
                sizing_mode_cross_dim,
                perform_layout,
                depth,
                generation,
            };
            resolve_flexible_length(pointer, &mut line, &context, data);
        }
        {
            let container = node(pointer);
            container.layout.had_overflow =
                container.layout.had_overflow || line.layout.remaining_free_space < 0.0;
        }
        justify_main_axis(
            pointer,
            &mut line,
            &JustifyContext {
                main_axis,
                cross_axis,
                direction,
                sizing_mode_main_dim,
                sizing_mode_cross_dim,
                main_axis_owner_size,
                owner_width,
                available_inner_main_dim,
                available_inner_cross_dim,
                available_inner_width,
                item_owner_main_size,
                item_owner_width,
                perform_layout,
                is_node_baseline_layout,
            },
        );

        let mut container_cross_axis = available_inner_cross_dim;
        if matches!(
            sizing_mode_cross_dim,
            SizingMode::MaxContent | SizingMode::FitContent
        ) {
            container_cross_axis = bounded_with_padding(
                node(pointer),
                direction,
                cross_axis,
                line.layout.cross_dim + padding_and_border_axis_cross,
                cross_axis_owner_size,
                owner_width,
                padding_and_border_axis_cross,
            ) - padding_and_border_axis_cross;
        }
        if !is_node_flex_wrap {
            line.layout.cross_dim = if sizing_mode_cross_dim == SizingMode::StretchFit {
                bounded_with_padding(
                    node(pointer),
                    direction,
                    cross_axis,
                    available_inner_cross_dim + padding_and_border_axis_cross,
                    cross_axis_owner_size,
                    owner_width,
                    padding_and_border_axis_cross,
                ) - padding_and_border_axis_cross
            } else {
                container_cross_axis
            };
        }

        if perform_layout {
            for &child_ptr in &line.items_in_flow {
                let mut leading_cross_dim = leading_padding_and_border_cross;
                let container = node(pointer);
                let child = node(child_ptr);
                let align_item = resolve_child_alignment(container, child);
                if align_item == Align::Stretch
                    && !child.style.flex_start_margin_is_auto(cross_axis, direction)
                    && !child.style.flex_end_margin_is_auto(cross_axis, direction)
                {
                    let can_stretch = has_stretchable_cross_size(
                        container,
                        child,
                        cross_axis,
                        available_inner_cross_dim,
                    );
                    let aspect_ratio = if can_stretch {
                        child.style.aspect_ratio()
                    } else {
                        UNDEFINED
                    };
                    let respect_cross_size = is_defined(aspect_ratio)
                        && !child.has_errata(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE);
                    if can_stretch
                        && (!respect_cross_size || is_automatic_cross_size(child, cross_axis))
                    {
                        let mut child_main_size =
                            child.layout.measured_dimension(dimension(main_axis));
                        let mut child_cross_size = line.layout.cross_dim;
                        if respect_cross_size {
                            if is_node_flex_wrap {
                                child_cross_size = child
                                    .layout
                                    .measured_dimension(dimension(cross_axis))
                                    + child
                                        .style
                                        .compute_margin_for_axis(cross_axis, available_inner_width);
                            }
                        } else if is_defined(aspect_ratio) {
                            let margin = child
                                .style
                                .compute_margin_for_axis(cross_axis, available_inner_width);
                            child_cross_size = if uses_content_box_aspect_ratio(child) {
                                margin
                                    + transfer_content_box_aspect_ratio(
                                        &child.style,
                                        child_main_size,
                                        dimension(main_axis),
                                        direction,
                                        available_inner_width,
                                    )
                            } else {
                                margin
                                    + if is_main_axis_row {
                                        child_main_size / aspect_ratio
                                    } else {
                                        child_main_size * aspect_ratio
                                    }
                            };
                        }
                        child_main_size += child
                            .style
                            .compute_margin_for_axis(main_axis, available_inner_width);
                        let mut child_main_mode = SizingMode::StretchFit;
                        let mut child_cross_mode = SizingMode::StretchFit;
                        constrain_max_size_for_mode(
                            child,
                            direction,
                            main_axis,
                            owner_main_dim_for_children,
                            available_inner_width,
                            &mut child_main_mode,
                            &mut child_main_size,
                        );
                        constrain_max_size_for_mode(
                            child,
                            direction,
                            cross_axis,
                            owner_cross_dim_for_children,
                            available_inner_width,
                            &mut child_cross_mode,
                            &mut child_cross_size,
                        );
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
                        let cross_axis_does_not_grow = container.style.align_content
                            != Align::Stretch
                            && is_node_flex_wrap
                            && !respect_cross_size;
                        let child_width_mode = if is_undefined(child_width)
                            || (!is_main_axis_row && cross_axis_does_not_grow)
                        {
                            SizingMode::MaxContent
                        } else {
                            SizingMode::StretchFit
                        };
                        let child_height_mode = if is_undefined(child_height)
                            || (is_main_axis_row && cross_axis_does_not_grow)
                        {
                            SizingMode::MaxContent
                        } else {
                            SizingMode::StretchFit
                        };
                        calculate_layout_internal(
                            child_ptr,
                            child_width,
                            child_height,
                            direction,
                            child_width_mode,
                            child_height_mode,
                            available_inner_width,
                            owner_height_for_children,
                            true,
                            LayoutPassReason::Stretch,
                            data,
                            depth,
                            generation,
                        );
                    }
                } else {
                    let remaining_cross_dim = container_cross_axis
                        - child.dimension_with_margin(cross_axis, available_inner_width);
                    let start_auto = child.style.flex_start_margin_is_auto(cross_axis, direction);
                    let end_auto = child.style.flex_end_margin_is_auto(cross_axis, direction);
                    if start_auto && end_auto {
                        leading_cross_dim += max_or_defined(0.0, remaining_cross_dim / 2.0);
                    } else if end_auto {
                    } else if start_auto {
                        leading_cross_dim += max_or_defined(0.0, remaining_cross_dim);
                    } else if align_item == Align::FlexStart {
                    } else if align_item == Align::Center {
                        leading_cross_dim += remaining_cross_dim / 2.0;
                    } else {
                        leading_cross_dim += remaining_cross_dim;
                    }
                }
                let child = node(child_ptr);
                let position = child.layout.position(flex_start_edge(cross_axis))
                    + total_line_cross_dim
                    + leading_cross_dim;
                child.set_layout_position(position, flex_start_edge(cross_axis));
            }
        }
        let applied_cross_gap = if line_count != 0 { cross_axis_gap } else { 0.0 };
        total_line_cross_dim += line.layout.cross_dim + applied_cross_gap;
        max_line_main_dim = max_or_defined(max_line_main_dim, line.layout.main_dim);
        line_count += 1;
    }

    if perform_layout && (is_node_flex_wrap || is_node_baseline_layout) {
        align_lines(
            pointer,
            &ordered,
            &LinesContext {
                main_axis,
                cross_axis,
                direction,
                is_main_axis_row,
                sizing_mode_cross_dim,
                available_inner_cross_dim,
                available_inner_width,
                owner_height_for_children,
                padding_and_border_axis_cross,
                leading_padding_and_border_cross,
                cross_axis_owner_size,
                owner_width,
                cross_axis_gap,
                line_count,
                total_line_cross_dim,
                depth,
                generation,
            },
            data,
        );
    }

    let item = node(pointer);
    let width = bounded_with_padding(
        item,
        direction,
        FlexDirection::Row,
        available_width - margin_axis_row,
        owner_width,
        owner_width,
        padding_and_border_axis_row,
    );
    item.set_layout_measured_dimension(width, Dimension::Width);
    let height = bounded_with_padding(
        item,
        direction,
        FlexDirection::Column,
        available_height - margin_axis_column,
        owner_height,
        owner_width,
        padding_and_border_axis_column,
    );
    item.set_layout_measured_dimension(height, Dimension::Height);

    let overflow_scroll = item.style.overflow == Overflow::Scroll;
    if sizing_mode_main_dim == SizingMode::MaxContent
        || (!overflow_scroll && sizing_mode_main_dim == SizingMode::FitContent)
    {
        let size = bounded_with_padding(
            item,
            direction,
            main_axis,
            max_line_main_dim,
            main_axis_owner_size,
            owner_width,
            padding_and_border_axis_main,
        );
        item.set_layout_measured_dimension(size, dimension(main_axis));
    } else if sizing_mode_main_dim == SizingMode::FitContent && overflow_scroll {
        let size = max_or_defined(
            min_or_defined(
                available_inner_main_dim + padding_and_border_axis_main,
                bound_axis_within_min_and_max(
                    item,
                    direction,
                    main_axis,
                    max_line_main_dim,
                    main_axis_owner_size,
                    owner_width,
                ),
            ),
            padding_and_border_axis_main,
        );
        item.set_layout_measured_dimension(size, dimension(main_axis));
    }
    if sizing_mode_cross_dim == SizingMode::MaxContent
        || (!overflow_scroll && sizing_mode_cross_dim == SizingMode::FitContent)
    {
        let size = bounded_with_padding(
            item,
            direction,
            cross_axis,
            total_line_cross_dim + padding_and_border_axis_cross,
            cross_axis_owner_size,
            owner_width,
            padding_and_border_axis_cross,
        );
        item.set_layout_measured_dimension(size, dimension(cross_axis));
    } else if sizing_mode_cross_dim == SizingMode::FitContent && overflow_scroll {
        let size = max_or_defined(
            min_or_defined(
                available_inner_cross_dim + padding_and_border_axis_cross,
                bound_axis_within_min_and_max(
                    item,
                    direction,
                    cross_axis,
                    total_line_cross_dim + padding_and_border_axis_cross,
                    cross_axis_owner_size,
                    owner_width,
                ),
            ),
            padding_and_border_axis_cross,
        );
        item.set_layout_measured_dimension(size, dimension(cross_axis));
    }

    if perform_layout && item.style.flex_wrap == Wrap::WrapReverse {
        let trailing_padding_and_border_cross =
            padding_and_border_axis_cross - leading_padding_and_border_cross;
        let measured_cross = item.layout.measured_dimension(dimension(cross_axis));
        for child_ptr in item.layout_children() {
            let child = node(child_ptr);
            if child.style.display != Display::None
                && child.style.position_type != PositionType::Absolute
            {
                let margin_start = child.style.compute_flex_start_margin(
                    cross_axis,
                    direction,
                    available_inner_width,
                );
                let margin_end = child.style.compute_flex_end_margin(
                    cross_axis,
                    direction,
                    available_inner_width,
                );
                let relative_offset =
                    child.relative_position(cross_axis, direction, available_inner_cross_dim);
                let position = measured_cross
                    - child.layout.position(flex_start_edge(cross_axis))
                    - child.layout.measured_dimension(dimension(cross_axis))
                    + margin_start
                    - margin_end
                    + 2.0 * relative_offset
                    + leading_padding_and_border_cross
                    - trailing_padding_and_border_cross;
                child.set_layout_position(position, flex_start_edge(cross_axis));
            }
        }
    }

    if perform_layout {
        let needs_main_trailing = needs_trailing_position(main_axis);
        let needs_cross_trailing = needs_trailing_position(cross_axis);
        if needs_main_trailing || needs_cross_trailing {
            for child_ptr in node(pointer).layout_children() {
                let child = node(child_ptr);
                if child.style.display == Display::None
                    || child.style.position_type == PositionType::Absolute
                {
                    continue;
                }
                if needs_main_trailing {
                    set_child_trailing_position(node(pointer), child, main_axis);
                }
                if needs_cross_trailing {
                    set_child_trailing_position(node(pointer), child, cross_axis);
                }
            }
        }
        let item = node(pointer);
        if item.style.position_type != PositionType::Static
            || item.always_forms_containing_block
            || depth == 1
        {
            layout_absolute_descendants(
                pointer,
                pointer,
                if is_main_axis_row {
                    sizing_mode_main_dim
                } else {
                    sizing_mode_cross_dim
                },
                direction,
                data,
                depth,
                generation,
                0.0,
                0.0,
                available_inner_width,
                available_inner_height,
            );
        }
    }
    None
}

struct LinesContext {
    main_axis: FlexDirection,
    cross_axis: FlexDirection,
    direction: Direction,
    is_main_axis_row: bool,
    sizing_mode_cross_dim: SizingMode,
    available_inner_cross_dim: f32,
    available_inner_width: f32,
    owner_height_for_children: f32,
    padding_and_border_axis_cross: f32,
    leading_padding_and_border_cross: f32,
    cross_axis_owner_size: f32,
    owner_width: f32,
    cross_axis_gap: f32,
    line_count: usize,
    total_line_cross_dim: f32,
    depth: u32,
    generation: u32,
}

fn align_lines(
    pointer: *mut Node,
    ordered: &[*mut Node],
    context: &LinesContext,
    data: &mut LayoutData,
) {
    let main_axis = context.main_axis;
    let cross_axis = context.cross_axis;
    let direction = context.direction;
    let line_count = context.line_count;
    let item = node(pointer);
    let mut lead_per_line = 0.0;
    let mut current_lead = context.leading_padding_and_border_cross;
    let mut extra_space_per_line = 0.0;
    let unclamped_cross_dim = if context.sizing_mode_cross_dim == SizingMode::StretchFit {
        context.available_inner_cross_dim + context.padding_and_border_axis_cross
    } else if item.has_definite_length(dimension(cross_axis), context.cross_axis_owner_size) {
        item.resolved_dimension(
            direction,
            dimension(cross_axis),
            context.cross_axis_owner_size,
            context.owner_width,
        )
    } else {
        context.total_line_cross_dim + context.padding_and_border_axis_cross
    };
    let inner_cross_dim = bound_axis(
        item,
        cross_axis,
        direction,
        unclamped_cross_dim,
        context.cross_axis_owner_size,
        context.owner_width,
    ) - context.padding_and_border_axis_cross;
    let remaining = inner_cross_dim - context.total_line_cross_dim;
    let align_content = if remaining >= 0.0 {
        item.style.align_content
    } else {
        fallback_align(item.style.align_content)
    };
    let lines = line_count as f32;
    match align_content {
        Align::FlexEnd => current_lead += remaining,
        Align::Center => current_lead += remaining / 2.0,
        Align::Stretch => extra_space_per_line = remaining / lines,
        Align::SpaceAround => {
            current_lead += remaining / (2.0 * lines);
            lead_per_line = remaining / lines;
        }
        Align::SpaceEvenly => {
            current_lead += remaining / (lines + 1.0);
            lead_per_line = remaining / (lines + 1.0);
        }
        Align::SpaceBetween if line_count > 1 => lead_per_line = remaining / (lines - 1.0),
        _ => {}
    }

    let width = context.available_inner_width;
    let mut end = 0usize;
    for line in 0..line_count {
        let start = end;
        let mut index = start;
        let mut line_height = 0.0;
        let mut max_ascent = 0.0;
        let mut max_descent = 0.0;
        while index < ordered.len() {
            let child = node(ordered[index]);
            if child.style.display == Display::None {
                index += 1;
                continue;
            }
            if child.style.position_type != PositionType::Absolute {
                if child.line_index != line {
                    break;
                }
                if child.is_layout_dimension_defined(cross_axis) {
                    line_height = max_or_defined(
                        line_height,
                        child.layout.measured_dimension(dimension(cross_axis))
                            + child.style.compute_margin_for_axis(cross_axis, width),
                    );
                }
                if resolve_child_alignment(node(pointer), child) == Align::Baseline {
                    let ascent = calculate_baseline(child)
                        + child.style.compute_flex_start_margin(
                            FlexDirection::Column,
                            direction,
                            width,
                        );
                    let descent = child.layout.measured_dimension(Dimension::Height)
                        + child
                            .style
                            .compute_margin_for_axis(FlexDirection::Column, width)
                        - ascent;
                    max_ascent = max_or_defined(max_ascent, ascent);
                    max_descent = max_or_defined(max_descent, descent);
                    line_height = max_or_defined(line_height, max_ascent + max_descent);
                }
            }
            index += 1;
        }
        end = index;
        current_lead += if line != 0 {
            context.cross_axis_gap
        } else {
            0.0
        };
        line_height += extra_space_per_line;

        for &child_ptr in &ordered[start..end] {
            let child = node(child_ptr);
            if child.style.display == Display::None
                || child.style.position_type == PositionType::Absolute
            {
                continue;
            }
            let margin_start = child
                .style
                .compute_flex_start_margin(cross_axis, direction, width);
            let margin_end = child
                .style
                .compute_flex_end_margin(cross_axis, direction, width);
            let line_start = current_lead
                + child.relative_position(cross_axis, direction, context.available_inner_cross_dim);
            let respect_cross_size = aspect_ratio_respects_cross_size(child);
            if respect_cross_size {
                let auto_start = child.style.flex_start_margin_is_auto(cross_axis, direction);
                let auto_end = child.style.flex_end_margin_is_auto(cross_axis, direction);
                if auto_start || auto_end {
                    let free_space = max_or_defined(
                        0.0,
                        line_height - child.dimension_with_margin(cross_axis, width),
                    );
                    let offset = if auto_start {
                        if auto_end {
                            free_space / 2.0
                        } else {
                            free_space
                        }
                    } else {
                        0.0
                    };
                    child.set_layout_position(
                        line_start + margin_start + offset,
                        flex_start_edge(cross_axis),
                    );
                    continue;
                }
            }
            match resolve_child_alignment(node(pointer), child) {
                Align::FlexStart => child
                    .set_layout_position(line_start + margin_start, flex_start_edge(cross_axis)),
                Align::FlexEnd => {
                    let position = line_start + line_height
                        - margin_end
                        - child.layout.measured_dimension(dimension(cross_axis));
                    child.set_layout_position(position, flex_start_edge(cross_axis));
                }
                Align::Center => {
                    let outer_size = margin_start
                        + margin_end
                        + child.layout.measured_dimension(dimension(cross_axis));
                    child.set_layout_position(
                        line_start + margin_start + (line_height - outer_size) / 2.0,
                        flex_start_edge(cross_axis),
                    );
                }
                Align::Stretch => {
                    child.set_layout_position(
                        line_start + margin_start,
                        flex_start_edge(cross_axis),
                    );
                    if has_stretchable_cross_size(
                        node(pointer),
                        child,
                        cross_axis,
                        context.available_inner_cross_dim,
                    ) && (!respect_cross_size || is_automatic_cross_size(child, cross_axis))
                    {
                        let stretched = if respect_cross_size {
                            line_height
                        } else {
                            lead_per_line + line_height
                        };
                        let child_width = if context.is_main_axis_row {
                            child.layout.measured_dimension(Dimension::Width)
                                + child.style.compute_margin_for_axis(main_axis, width)
                        } else {
                            stretched
                        };
                        let child_height = if !context.is_main_axis_row {
                            child.layout.measured_dimension(Dimension::Height)
                                + child.style.compute_margin_for_axis(
                                    if respect_cross_size {
                                        main_axis
                                    } else {
                                        cross_axis
                                    },
                                    width,
                                )
                        } else {
                            stretched
                        };
                        if !(inexact_equals(
                            child_width,
                            child.layout.measured_dimension(Dimension::Width),
                        ) && inexact_equals(
                            child_height,
                            child.layout.measured_dimension(Dimension::Height),
                        )) {
                            calculate_layout_internal(
                                child_ptr,
                                child_width,
                                child_height,
                                direction,
                                SizingMode::StretchFit,
                                SizingMode::StretchFit,
                                width,
                                context.owner_height_for_children,
                                true,
                                LayoutPassReason::MultilineStretch,
                                data,
                                context.depth,
                                context.generation,
                            );
                        }
                    }
                }
                Align::Baseline => {
                    let position = line_start + max_ascent - calculate_baseline(child);
                    child.set_layout_position(position, PhysicalEdge::Top);
                }
                _ => {}
            }
        }
        current_lead = current_lead + lead_per_line + line_height;
    }
}

fn is_cached_for_owner_size(
    item: &Node,
    cached: &CachedMeasurement,
    owner_width: f32,
    owner_height: f32,
    has_definite_height: bool,
) -> bool {
    (!item.style.resolves_against_owner_width() || inexact_equals(cached.owner_width, owner_width))
        && (!item.style.resolves_against_owner_height()
            || inexact_equals(cached.owner_height, owner_height))
        && (item.child_count() == 0 || cached.has_definite_height == has_definite_height)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CacheSlot {
    Layout,
    Measurement(usize),
}

fn find_cached_result(
    item: &Node,
    available_width: f32,
    available_height: f32,
    width_mode: SizingMode,
    height_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    has_definite_height: bool,
    perform_layout: bool,
) -> Option<CacheSlot> {
    let layout = &item.layout;
    let owner_ok = |cached: &CachedMeasurement| {
        is_cached_for_owner_size(item, cached, owner_width, owner_height, has_definite_height)
    };
    if item.has_measure_func() {
        let margin_row = item
            .style
            .compute_margin_for_axis(FlexDirection::Row, owner_width);
        let margin_column = item
            .style
            .compute_margin_for_axis(FlexDirection::Column, owner_width);
        let usable = |cached: &CachedMeasurement| {
            can_use_cached_measurement(
                width_mode,
                available_width,
                height_mode,
                available_height,
                cached.width_sizing_mode,
                cached.available_width,
                cached.height_sizing_mode,
                cached.available_height,
                cached.computed_width,
                cached.computed_height,
                margin_row,
                margin_column,
                item.config(),
            ) && owner_ok(cached)
        };
        if usable(&layout.cached_layout) {
            return Some(CacheSlot::Layout);
        }
        return (0..layout.next_cached_measurements_index)
            .find(|index| usable(&layout.cached_measurements[*index]))
            .map(CacheSlot::Measurement);
    }
    let matches = |cached: &CachedMeasurement| {
        cached.width_sizing_mode == width_mode
            && cached.height_sizing_mode == height_mode
            && inexact_equals(cached.available_width, available_width)
            && inexact_equals(cached.available_height, available_height)
            && owner_ok(cached)
    };
    if perform_layout {
        return matches(&layout.cached_layout).then_some(CacheSlot::Layout);
    }
    (0..layout.next_cached_measurements_index)
        .find(|index| matches(&layout.cached_measurements[*index]))
        .map(CacheSlot::Measurement)
}

pub fn calculate_layout_internal(
    pointer: *mut Node,
    available_width: f32,
    available_height: f32,
    owner_direction: Direction,
    width_sizing_mode: SizingMode,
    height_sizing_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    perform_layout: bool,
    _reason: LayoutPassReason,
    data: &mut LayoutData,
    depth: u32,
    generation: u32,
) -> bool {
    let depth = depth + 1;
    let item = node(pointer);
    let has_definite_height = item.has_errata(Errata::PERCENT_HEIGHT_AGAINST_INDEFINITE_OWNER)
        || (height_sizing_mode == SizingMode::StretchFit
            && !is_indefinite_main_size_of_column_item(item, owner_height));
    let need_to_visit_node = is_cache_stale(item, owner_direction, generation);
    let mut cached = None;
    if need_to_visit_node {
        let layout = &mut item.layout;
        layout.next_cached_measurements_index = 0;
        layout.cached_layout.available_width = -1.0;
        layout.cached_layout.available_height = -1.0;
        layout.cached_layout.width_sizing_mode = SizingMode::MaxContent;
        layout.cached_layout.height_sizing_mode = SizingMode::MaxContent;
        layout.cached_layout.computed_width = -1.0;
        layout.cached_layout.computed_height = -1.0;
        layout.cached_layout.owner_width = -1.0;
        layout.cached_layout.owner_height = -1.0;
        for min_content_generation in &mut layout.min_content_generation {
            if *min_content_generation != generation {
                *min_content_generation = 0;
            }
        }
    } else {
        cached = find_cached_result(
            item,
            available_width,
            available_height,
            width_sizing_mode,
            height_sizing_mode,
            owner_width,
            owner_height,
            has_definite_height,
            perform_layout,
        );
    }

    if let Some(slot) = cached {
        let layout = &mut node(pointer).layout;
        let entry = match slot {
            CacheSlot::Layout => layout.cached_layout,
            CacheSlot::Measurement(index) => layout.cached_measurements[index],
        };
        layout.set_measured_dimension(Dimension::Width, entry.computed_width);
        layout.set_measured_dimension(Dimension::Height, entry.computed_height);
        if perform_layout {
            data.cached_layouts += 1;
        } else {
            data.cached_measures += 1;
        }
    } else {
        let mut pass_width = available_width;
        let mut pass_width_mode = width_sizing_mode;
        while let Some(exact_width) = calculate_layout_impl(
            pointer,
            pass_width,
            available_height,
            owner_direction,
            pass_width_mode,
            height_sizing_mode,
            owner_width,
            owner_height,
            has_definite_height,
            perform_layout,
            data,
            depth,
            generation,
        ) {
            pass_width = exact_width;
            pass_width_mode = SizingMode::StretchFit;
        }
        let item = node(pointer);
        let config_version = item.config().version();
        let layout = &mut item.layout;
        layout.last_owner_direction = owner_direction;
        layout.config_version = config_version;
        data.max_measure_cache = data
            .max_measure_cache
            .max(layout.next_cached_measurements_index as u32 + 1);
        if layout.next_cached_measurements_index == MAX_CACHED_MEASUREMENTS {
            layout.next_cached_measurements_index = 0;
        }
        let entry = CachedMeasurement {
            available_width,
            available_height,
            width_sizing_mode,
            height_sizing_mode,
            computed_width: layout.measured_dimension(Dimension::Width),
            computed_height: layout.measured_dimension(Dimension::Height),
            owner_width,
            owner_height,
            has_definite_height,
        };
        if perform_layout {
            layout.cached_layout = entry;
        } else {
            layout.cached_measurements[layout.next_cached_measurements_index] = entry;
            layout.next_cached_measurements_index += 1;
        }
    }

    let item = node(pointer);
    if perform_layout {
        let width = item.layout.measured_dimension(Dimension::Width);
        let height = item.layout.measured_dimension(Dimension::Height);
        item.set_layout_dimension(width, Dimension::Width);
        item.set_layout_dimension(height, Dimension::Height);
        item.has_new_layout = true;
        item.set_dirty(false);
    }
    item.layout.generation_count = generation;
    cached.is_none()
}

fn has_child_with_percentage_of_width(item: &Node) -> bool {
    item.layout_children().into_iter().any(|child| {
        let style = &node(child).style;
        style.display != Display::None
            && style.position_type != PositionType::Absolute
            && (style.resolves_against_owner_width() || style.has_percent_horizontal_position())
    })
}

pub fn calculate_layout(
    pointer: *mut Node,
    owner_width: f32,
    owner_height: f32,
    owner_direction: Direction,
) {
    let mut data = LayoutData::default();
    let generation = next_generation();
    let item = node(pointer);
    item.process_dimensions();
    let direction = item.resolve_direction(owner_direction);

    let (mut width, mut width_mode);
    if item.has_definite_length(Dimension::Width, owner_width) {
        width = item.resolved_dimension(direction, Dimension::Width, owner_width, owner_width)
            + item
                .style
                .compute_margin_for_axis(FlexDirection::Row, owner_width);
        width_mode = SizingMode::StretchFit;
    } else if is_defined(item.style.resolved_max_dimension(
        direction,
        Dimension::Width,
        owner_width,
        owner_width,
    )) {
        width = item.style.resolved_max_dimension(
            direction,
            Dimension::Width,
            owner_width,
            owner_width,
        );
        width_mode = SizingMode::FitContent;
    } else {
        width = owner_width;
        width_mode = if is_undefined(width) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
    }

    let (height, height_mode);
    if item.has_definite_length(Dimension::Height, owner_height) {
        height = item.resolved_dimension(direction, Dimension::Height, owner_height, owner_width)
            + item
                .style
                .compute_margin_for_axis(FlexDirection::Column, owner_width);
        height_mode = SizingMode::StretchFit;
    } else if is_defined(item.style.resolved_max_dimension(
        direction,
        Dimension::Height,
        owner_height,
        owner_width,
    )) {
        height = item.style.resolved_max_dimension(
            direction,
            Dimension::Height,
            owner_height,
            owner_width,
        );
        height_mode = SizingMode::FitContent;
    } else {
        height = owner_height;
        height_mode = if is_undefined(height) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
    }

    if width_mode != SizingMode::StretchFit
        && !item.has_errata(Errata::CONTENT_SIZED_PERCENT_WIDTH_UNRESOLVED)
        && has_child_with_percentage_of_width(item)
    {
        calculate_layout_internal(
            pointer,
            UNDEFINED,
            height,
            owner_direction,
            SizingMode::MaxContent,
            height_mode,
            owner_width,
            owner_height,
            false,
            LayoutPassReason::Initial,
            &mut data,
            0,
            generation,
        );
        let item = node(pointer);
        width = item.layout.measured_dimension(Dimension::Width)
            + item
                .style
                .compute_margin_for_axis(FlexDirection::Row, owner_width);
        width_mode = SizingMode::StretchFit;
    }

    let did_layout = calculate_layout_internal(
        pointer,
        width,
        height,
        owner_direction,
        width_mode,
        height_mode,
        owner_width,
        owner_height,
        true,
        LayoutPassReason::Initial,
        &mut data,
        0,
        generation,
    );
    let item = node(pointer);
    if did_layout {
        let layout_direction = item.layout.direction;
        item.set_position(layout_direction, owner_width, owner_height);
        round_layout_results_to_pixel_grid(pointer, 0.0, 0.0);
    } else if item.owner().is_null() {
        let layout_direction = item.layout.direction;
        item.set_position(layout_direction, owner_width, owner_height);
        round_node_to_pixel_grid(pointer);
    }
}
