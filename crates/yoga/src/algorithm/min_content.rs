use crate::algorithm::bound_axis::{bound_axis, bound_axis_within_min_and_max};
use crate::algorithm::calculate_layout::node;
use crate::algorithm::flex_basis::{
    transfer_bounded_content_box_cross_size, uses_content_box_aspect_ratio,
};
use crate::algorithm::flex_direction::{dimension, is_row};
use crate::enums::{
    BoxSizing, Dimension, Direction, Display, Errata, FlexDirection, MeasureMode, Overflow,
    PositionType, Wrap,
};
use crate::node::Node;
use crate::numeric::{
    UNDEFINED, cpp_max, inexact_equals, is_defined, is_undefined, max_or_defined, min_or_defined,
};
use crate::style::Style;

#[derive(Clone, Copy, Debug)]
pub struct MinContentSize {
    pub size: f32,
    pub resolves_against_owner_width: bool,
}

pub fn calculate_available_inner_dimension(
    item: &Node,
    direction: Direction,
    axis: Dimension,
    available: f32,
    padding_and_border: f32,
    owner: f32,
    owner_width: f32,
) -> f32 {
    let mut inner = available - padding_and_border;
    if is_defined(inner) {
        let min = item
            .style
            .resolved_min_dimension(direction, axis, owner, owner_width);
        let min_inner = if is_undefined(min) {
            0.0
        } else {
            min - padding_and_border
        };
        let max = item
            .style
            .resolved_max_dimension(direction, axis, owner, owner_width);
        let max_inner = if is_undefined(max) {
            f32::MAX
        } else {
            max - padding_and_border
        };
        inner = max_or_defined(min_or_defined(inner, max_inner), min_inner);
    }
    inner
}

pub fn is_cache_stale(item: &Node, owner_direction: Direction, generation: u32) -> bool {
    let layout = &item.layout;
    (item.is_dirty() && layout.generation_count != generation)
        || layout.config_version != item.config().version()
        || layout.last_owner_direction != owner_direction
}

fn has_memoized_min_content(
    item: &Node,
    axis: Dimension,
    owner_direction: Direction,
    generation: u32,
) -> bool {
    let memoized = item.layout.min_content_generation[axis as usize];
    memoized == generation || (memoized != 0 && !is_cache_stale(item, owner_direction, generation))
}

fn leaf_min_content_size(
    item: &Node,
    axis: FlexDirection,
    owner_direction: Direction,
    owner_width: f32,
) -> MinContentSize {
    let direction = item.resolve_direction(owner_direction);
    let padding_and_border =
        item.style
            .compute_flex_start_padding_and_border(axis, direction, owner_width)
            + item
                .style
                .compute_flex_end_padding_and_border(axis, direction, owner_width);
    let axis_dimension = dimension(axis);
    MinContentSize {
        size: item.layout.min_content[axis_dimension as usize] + padding_and_border,
        resolves_against_owner_width: item.style.has_percent_padding()
            || item.layout.min_content_resolves_against_owner_width[axis_dimension as usize],
    }
}

fn read_min_content_main_size(
    item: &Node,
    axis: FlexDirection,
    owner_direction: Direction,
    owner_width: f32,
    generation: u32,
) -> Option<MinContentSize> {
    let static_min = if is_row(axis) {
        item.min_content_width
    } else {
        item.min_content_height
    };
    if is_defined(static_min) {
        return Some(MinContentSize {
            size: static_min,
            resolves_against_owner_width: false,
        });
    }
    if !item.has_measure_func() && item.child_count() == 0 {
        return Some(MinContentSize {
            size: 0.0,
            resolves_against_owner_width: false,
        });
    }
    let axis_dimension = dimension(axis);
    let index = axis_dimension as usize;
    let layout = &item.layout;
    if !has_memoized_min_content(item, axis_dimension, owner_direction, generation)
        || (layout.min_content_resolves_against_owner_width[index]
            && !inexact_equals(layout.min_content_owner_width[index], owner_width))
    {
        return None;
    }
    if item.has_measure_func() {
        return Some(leaf_min_content_size(
            item,
            axis,
            owner_direction,
            owner_width,
        ));
    }
    Some(MinContentSize {
        size: layout.min_content[index],
        resolves_against_owner_width: layout.min_content_resolves_against_owner_width[index],
    })
}

fn content_width_under_owner(item: &Node, direction: Direction, owner_width: f32) -> f32 {
    let style = &item.style;
    let padding_and_border =
        style.compute_padding_and_border_for_dimension(direction, Dimension::Width, owner_width);
    let mut border_box_width = style.resolved_dimension(Dimension::Width, owner_width);
    if is_defined(border_box_width) {
        if style.box_sizing == BoxSizing::ContentBox {
            border_box_width += padding_and_border;
        }
    } else if is_defined(owner_width) {
        border_box_width =
            owner_width - style.compute_margin_for_axis(FlexDirection::Row, owner_width);
    }
    if is_undefined(border_box_width) {
        border_box_width =
            style.resolved_max_dimension(direction, Dimension::Width, owner_width, owner_width);
    }
    border_box_width = bound_axis_within_min_and_max(
        item,
        direction,
        FlexDirection::Row,
        border_box_width,
        owner_width,
        owner_width,
    );
    if is_undefined(border_box_width) {
        return UNDEFINED;
    }
    max_or_defined(border_box_width - padding_and_border, 0.0)
}

fn measure_or_walk_min_content_main_size(
    pointer: *mut Node,
    axis: FlexDirection,
    owner_direction: Direction,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> MinContentSize {
    let item = node(pointer);
    let want_row = is_row(axis);
    let index = dimension(axis) as usize;
    if item.has_measure_func() {
        let width = if want_row {
            0.0
        } else {
            content_width_under_owner(item, item.resolve_direction(owner_direction), owner_width)
        };
        let width_mode = if is_defined(width) {
            MeasureMode::AtMost
        } else {
            MeasureMode::Undefined
        };
        let size = if item.has_min_content_measure_func() {
            item.measure_min_content(width, width_mode, UNDEFINED, MeasureMode::Undefined)
        } else {
            item.measure(width, width_mode, UNDEFINED, MeasureMode::Undefined)
        };
        item.layout.min_content[index] = if want_row { size.width } else { size.height };
        item.layout.min_content_owner_width[index] = owner_width;
        item.layout.min_content_resolves_against_owner_width[index] = !want_row;
        item.layout.min_content_generation[index] = generation;
        return leaf_min_content_size(item, axis, owner_direction, owner_width);
    }

    let direction = item.resolve_direction(owner_direction);
    let children_add_up = is_row(item.style.flex_direction) == want_row
        && (item.style.flex_wrap == Wrap::NoWrap || !want_row);
    let mut child_owner_width = owner_width;
    if !want_row {
        child_owner_width = if children_add_up {
            content_width_under_owner(item, direction, owner_width)
        } else {
            UNDEFINED
        };
    }
    let mut min_content = 0.0;
    let mut item_count = 0usize;
    let mut resolves_against_owner_width = item.style.has_percent_padding();
    for index in 0..item.child_count() {
        let child_style = &node(item.child(index)).style;
        if child_style.display == Display::None
            || child_style.position_type == PositionType::Absolute
        {
            continue;
        }
        item_count += 1;
        let child = compute_child_min_content_contribution(
            pointer,
            index,
            axis,
            direction,
            child_owner_width,
            owner_height,
            generation,
        );
        let child_style = &node(node(pointer).child(index)).style;
        let child_size = child.size + child_style.compute_margin_for_axis(axis, child_owner_width);
        min_content = if children_add_up {
            min_content + child_size
        } else {
            cpp_max(min_content, child_size)
        };
        resolves_against_owner_width = resolves_against_owner_width
            || child.resolves_against_owner_width
            || child_style.has_percent_margin();
    }
    let item = node(pointer);
    if children_add_up && item_count > 1 {
        min_content += item.style.compute_gap_for_axis(axis, 0.0) * (item_count - 1) as f32;
    }
    min_content += item
        .style
        .compute_flex_start_padding_and_border(axis, direction, owner_width)
        + item
            .style
            .compute_flex_end_padding_and_border(axis, direction, owner_width);
    item.layout.min_content[index] = min_content;
    item.layout.min_content_owner_width[index] = owner_width;
    item.layout.min_content_resolves_against_owner_width[index] = resolves_against_owner_width;
    item.layout.min_content_generation[index] = generation;
    MinContentSize {
        size: min_content,
        resolves_against_owner_width,
    }
}

fn compute_child_min_content_main_size(
    pointer: *mut Node,
    index: usize,
    axis: FlexDirection,
    owner_direction: Direction,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> MinContentSize {
    if let Some(read) = read_min_content_main_size(
        node(node(pointer).child(index)),
        axis,
        owner_direction,
        owner_width,
        generation,
    ) {
        return read;
    }
    node(pointer).clone_child_if_needed(index);
    measure_or_walk_min_content_main_size(
        node(pointer).child(index),
        axis,
        owner_direction,
        owner_width,
        owner_height,
        generation,
    )
}

fn stated_size(style: &Style, direction: Direction, axis: Dimension, owner_width: f32) -> f32 {
    let size = style.resolved_dimension(axis, UNDEFINED);
    if is_undefined(size) || style.box_sizing == BoxSizing::BorderBox {
        return size;
    }
    size + style.compute_padding_and_border_for_dimension(direction, axis, owner_width)
}

pub fn compute_child_min_content_contribution(
    pointer: *mut Node,
    index: usize,
    axis: FlexDirection,
    direction: Direction,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> MinContentSize {
    let style = node(node(pointer).child(index)).style.clone();
    let mut contribution;
    let stated = stated_size(&style, direction, dimension(axis), owner_width);
    if is_defined(stated) {
        contribution = MinContentSize {
            size: stated,
            resolves_against_owner_width: style.has_percent_padding(),
        };
    } else {
        contribution = compute_child_min_content_main_size(
            pointer,
            index,
            axis,
            direction,
            owner_width,
            owner_height,
            generation,
        );
        let aspect_ratio = style.aspect_ratio();
        let stated_across = if is_defined(aspect_ratio) {
            stated_size(
                &style,
                direction,
                if is_row(axis) {
                    Dimension::Height
                } else {
                    Dimension::Width
                },
                owner_width,
            )
        } else {
            UNDEFINED
        };
        if is_defined(stated_across) {
            let child = node(node(pointer).child(index));
            let transferred = if uses_content_box_aspect_ratio(child) {
                transfer_bounded_content_box_cross_size(
                    child,
                    stated_across,
                    if is_row(axis) {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    direction,
                    UNDEFINED,
                    owner_width,
                )
            } else if is_row(axis) {
                stated_across * aspect_ratio
            } else {
                stated_across / aspect_ratio
            };
            contribution.size = cpp_max(contribution.size, transferred);
        }
    }
    let child = node(node(pointer).child(index));
    let size = bound_axis(
        child,
        axis,
        direction,
        contribution.size,
        UNDEFINED,
        owner_width,
    );
    MinContentSize {
        size,
        resolves_against_owner_width: contribution.resolves_against_owner_width
            || style.has_percent_padding(),
    }
}

pub fn compute_min_content_main_size(
    pointer: *mut Node,
    axis: FlexDirection,
    owner_direction: Direction,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> MinContentSize {
    if let Some(read) = read_min_content_main_size(
        node(pointer),
        axis,
        owner_direction,
        owner_width,
        generation,
    ) {
        return read;
    }
    measure_or_walk_min_content_main_size(
        pointer,
        axis,
        owner_direction,
        owner_width,
        owner_height,
        generation,
    )
}

pub fn wrapping_row_content_width(
    item: &Node,
    main_axis: FlexDirection,
    direction: Direction,
    item_owner_main_size: f32,
    item_owner_width: f32,
    available_inner_width: f32,
    available_inner_main_dim: f32,
) -> f32 {
    let mut width = 0.0;
    let mut item_count = 0usize;
    for child in item.layout_children() {
        let child = node(child);
        if child.style.display == Display::None
            || child.style.position_type == PositionType::Absolute
        {
            continue;
        }
        width += bound_axis_within_min_and_max(
            child,
            direction,
            main_axis,
            child.layout.computed_flex_basis,
            item_owner_main_size,
            item_owner_width,
        ) + child
            .style
            .compute_margin_for_axis(main_axis, available_inner_width);
        item_count += 1;
    }
    if item_count > 1 {
        width += item
            .style
            .compute_gap_for_axis(main_axis, available_inner_main_dim)
            * (item_count - 1) as f32;
    }
    width
}

pub fn compute_min_content_inner_width_of_flexed_row(
    pointer: *mut Node,
    main_axis: FlexDirection,
    direction: Direction,
    owner_width: f32,
    owner_height: f32,
    available_inner_width: f32,
    generation: u32,
) -> f32 {
    if is_defined(node(pointer).min_content_width) {
        return UNDEFINED;
    }
    let mut min_content_inner_width = 0.0;
    let mut item_count = 0usize;
    for index in 0..node(pointer).child_count() {
        let child_style = &node(node(pointer).child(index)).style;
        if child_style.display == Display::None
            || child_style.position_type == PositionType::Absolute
        {
            continue;
        }
        let mut contribution = compute_child_min_content_contribution(
            pointer,
            index,
            main_axis,
            direction,
            owner_width,
            owner_height,
            generation,
        )
        .size;
        let child = node(node(pointer).child(index));
        let style_flex_basis = child.process_flex_basis();
        if style_flex_basis.is_points() && child.config().use_web_flex_basis() {
            let flex_basis = child.resolve_processed_flex_basis(
                style_flex_basis,
                direction,
                main_axis,
                available_inner_width,
                available_inner_width,
            );
            if child.resolve_flex_grow() == 0.0 {
                contribution = min_or_defined(contribution, flex_basis);
            }
            if child.resolve_flex_shrink() == 0.0 {
                contribution = max_or_defined(contribution, flex_basis);
            }
            contribution = bound_axis(
                child,
                main_axis,
                direction,
                contribution,
                UNDEFINED,
                owner_width,
            );
        }
        min_content_inner_width +=
            contribution + child.style.compute_margin_for_axis(main_axis, owner_width);
        item_count += 1;
    }
    if item_count > 1 {
        min_content_inner_width +=
            node(pointer).style.compute_gap_for_axis(main_axis, 0.0) * (item_count - 1) as f32;
    }
    min_content_inner_width
}

fn compute_auto_min_main_size(
    pointer: *mut Node,
    main_axis: FlexDirection,
    direction: Direction,
    owner_main_axis_size: f32,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> f32 {
    let child = node(pointer);
    if child.has_errata(Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO) {
        return UNDEFINED;
    }
    if child.style.display == Display::None {
        return UNDEFINED;
    }
    if child.style.min_dimension(dimension(main_axis)).is_defined() {
        return UNDEFINED;
    }
    if matches!(child.style.overflow, Overflow::Hidden | Overflow::Scroll) {
        return 0.0;
    }
    let main_dim = dimension(main_axis);
    let is_main_axis_row = is_row(main_axis);
    let cross_dim = if is_main_axis_row {
        Dimension::Height
    } else {
        Dimension::Width
    };
    let specified_main =
        child.resolved_dimension(direction, main_dim, owner_main_axis_size, owner_width);
    let mut transferred_main = UNDEFINED;
    let aspect_ratio = child.style.aspect_ratio();
    if is_defined(aspect_ratio) {
        let cross_owner = if is_main_axis_row {
            owner_height
        } else {
            owner_width
        };
        let cross_resolved =
            child.resolved_dimension(direction, cross_dim, cross_owner, owner_width);
        if is_defined(cross_resolved) {
            transferred_main = if uses_content_box_aspect_ratio(child) {
                transfer_bounded_content_box_cross_size(
                    child,
                    cross_resolved,
                    if is_main_axis_row {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    direction,
                    cross_owner,
                    owner_width,
                )
            } else if is_main_axis_row {
                cross_resolved * aspect_ratio
            } else {
                cross_resolved / aspect_ratio
            };
        }
    }
    let content_main = compute_min_content_main_size(
        pointer,
        main_axis,
        direction,
        owner_width,
        owner_height,
        generation,
    )
    .size;
    let child = node(pointer);
    let mut floor = content_main;
    if is_defined(specified_main) {
        if is_undefined(floor) || specified_main < floor {
            floor = specified_main;
        }
    } else if is_defined(transferred_main) && (is_undefined(floor) || transferred_main < floor) {
        floor = transferred_main;
    }
    let max_main =
        child
            .style
            .resolved_max_dimension(direction, main_dim, owner_main_axis_size, owner_width);
    if is_defined(max_main) && floor > max_main {
        floor = max_main;
    }
    if is_undefined(floor) || floor < 0.0 {
        floor = 0.0;
    }
    floor
}

pub fn bound_axis_with_auto_min(
    pointer: *mut Node,
    axis: FlexDirection,
    direction: Direction,
    value: f32,
    axis_size: f32,
    owner_main_axis_size: f32,
    owner_width: f32,
    owner_height: f32,
    generation: u32,
) -> f32 {
    let mut bounded = bound_axis(
        node(pointer),
        axis,
        direction,
        value,
        axis_size,
        owner_width,
    );
    if !node(pointer).layout.computed_auto_min_main_size_resolved {
        let auto_min = compute_auto_min_main_size(
            pointer,
            axis,
            direction,
            owner_main_axis_size,
            owner_width,
            owner_height,
            generation,
        );
        let child = node(pointer);
        child.layout.computed_auto_min_main_size = auto_min;
        child.layout.computed_auto_min_main_size_resolved = true;
    }
    let auto_min = node(pointer).layout.computed_auto_min_main_size;
    if is_defined(auto_min) && bounded < auto_min {
        bounded = auto_min;
    }
    bounded
}
