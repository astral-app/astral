use crate::algorithm::align::resolve_child_alignment;
use crate::algorithm::bound_axis::{
    bound_axis, bound_axis_within_min_and_max, padding_and_border_for_axis,
};
use crate::algorithm::calculate_layout::{
    LayoutData, LayoutPassReason, calculate_layout_internal, constrain_max_size_for_mode,
    zero_out_layout_recursively,
};
use crate::algorithm::flex_direction::{dimension, is_column, is_row, resolve_direction};
use crate::enums::{
    Align, BoxSizing, Dimension, Direction, Display, Edge, Errata, ExperimentalFeature,
    FlexDirection, Gutter, Justify, Overflow, PositionType, Wrap,
};
use crate::length::Length;
use crate::node::{Node, SizingMode};
use crate::numeric::{
    UNDEFINED, inexact_equals, is_defined, is_undefined, max_or_defined, min_or_defined,
    optional_at_least,
};
use crate::style::Style;

#[derive(Clone, Copy, Debug, Default)]
pub struct FlexBasisResult {
    pub total_outer_flex_basis: f32,
    pub has_row_contribution: bool,
}

pub fn has_auto_horizontal_margin(style: &Style) -> bool {
    [Direction::Ltr, Direction::Rtl].iter().any(|direction| {
        style.flex_start_margin_is_auto(FlexDirection::Row, *direction)
            || style.flex_end_margin_is_auto(FlexDirection::Row, *direction)
    })
}

pub fn is_column_stretch_edge(owner: Option<&Node>, child: Option<&Node>) -> bool {
    let (Some(owner), Some(child)) = (owner, child) else {
        return false;
    };
    let owner_style = &owner.style;
    let child_style = &child.style;
    let child_width = child.processed_dimension(Dimension::Width);
    owner_style.display == Display::Flex
        && is_column(owner_style.flex_direction)
        && owner_style.flex_wrap == Wrap::NoWrap
        && child_style.position_type != PositionType::Absolute
        && !is_defined(child_style.aspect_ratio())
        && (child_width.is_auto() || child_width.is_undefined())
        && !has_auto_horizontal_margin(child_style)
        && resolve_child_alignment(owner, child) == Align::Stretch
}

pub fn is_in_column_stretch_scroll_subtree(node: &Node) -> bool {
    let mut current: *const Node = node;
    while !current.is_null() {
        let mut owner = unsafe { (*current).owner() } as *const Node;
        while !owner.is_null() && unsafe { (*owner).style.display } == Display::Contents {
            owner = unsafe { (*owner).owner() };
        }
        if owner.is_null()
            || !is_column_stretch_edge(unsafe { owner.as_ref() }, unsafe { current.as_ref() })
        {
            return false;
        }
        if unsafe { (*owner).style.overflow } == Overflow::Scroll {
            return true;
        }
        current = owner;
    }
    false
}

pub fn aspect_ratio_respects_cross_size(child: &Node) -> bool {
    is_defined(child.style.aspect_ratio())
        && !child.has_errata(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE)
}

pub fn can_stretch_indefinite_cross_size(
    node: &Node,
    child: &Node,
    cross_axis: FlexDirection,
) -> bool {
    is_row(cross_axis)
        || node.has_errata(Errata::PERCENT_HEIGHT_AGAINST_INDEFINITE_OWNER)
        || !child.style.dimension(Dimension::Height).is_percent()
}

pub fn has_stretchable_cross_size(
    node: &Node,
    child: &Node,
    cross_axis: FlexDirection,
    available_inner_cross_dim: f32,
) -> bool {
    !child.has_definite_length(dimension(cross_axis), available_inner_cross_dim)
        && can_stretch_indefinite_cross_size(node, child, cross_axis)
}

pub fn is_automatic_cross_size(child: &Node, cross_axis: FlexDirection) -> bool {
    let size = child.style.dimension(dimension(cross_axis));
    size.is_auto() || size.is_undefined()
}

pub fn has_stretchable_aspect_ratio_cross_size(
    child: &Node,
    cross_axis: FlexDirection,
    available_inner_cross_dim: f32,
) -> bool {
    !child.has_definite_length(dimension(cross_axis), available_inner_cross_dim)
        && is_automatic_cross_size(child, cross_axis)
}

fn is_non_zero_length(length: Length) -> bool {
    match length {
        Length::Auto => true,
        Length::Points(value) | Length::Percent(value) => value != 0.0,
        Length::Undefined => false,
    }
}

fn has_non_zero_vertical_spacing(style: &Style) -> bool {
    [Edge::Top, Edge::Bottom, Edge::Vertical, Edge::All]
        .iter()
        .any(|edge| {
            is_non_zero_length(style.margin(*edge))
                || is_non_zero_length(style.padding(*edge))
                || is_non_zero_length(style.border(*edge))
        })
}

fn has_percentage_length(style: &Style) -> bool {
    let edges = [
        Edge::Left,
        Edge::Top,
        Edge::Right,
        Edge::Bottom,
        Edge::Start,
        Edge::End,
        Edge::Horizontal,
        Edge::Vertical,
        Edge::All,
    ];
    if edges.iter().any(|edge| {
        style.margin(*edge).is_percent()
            || style.position(*edge).is_percent()
            || style.padding(*edge).is_percent()
            || style.border(*edge).is_percent()
    }) {
        return true;
    }
    if [Dimension::Width, Dimension::Height]
        .iter()
        .any(|dimension| {
            style.dimension(*dimension).is_percent()
                || style.min_dimension(*dimension).is_percent()
                || style.max_dimension(*dimension).is_percent()
        })
    {
        return true;
    }
    style.flex_basis.is_percent()
        || style.gap(Gutter::Column).is_percent()
        || style.gap(Gutter::Row).is_percent()
        || style.gap(Gutter::All).is_percent()
}

fn has_non_zero_flex(node: &Node) -> bool {
    let style = &node.style;
    let can_grow = if is_defined(style.flex_grow) {
        style.flex_grow != 0.0
    } else {
        is_defined(style.flex) && style.flex > 0.0
    };
    let can_shrink = if is_defined(style.flex_shrink) {
        style.flex_shrink != 0.0
    } else {
        node.config().use_web_defaults() || (is_defined(style.flex) && style.flex < 0.0)
    };
    can_grow || can_shrink
}

fn is_height_fit_content_independent(node: &Node) -> bool {
    let style = &node.style;
    let height = style.dimension(Dimension::Height);
    let flex_basis = style.flex_basis;
    let has_relative_percent_position = style.position(Edge::Top).is_percent()
        || style.position(Edge::Bottom).is_percent()
        || style.position(Edge::Vertical).is_percent()
        || style.position(Edge::All).is_percent();
    !node.has_measure_func()
        && !node.has_min_content_measure_func()
        && !node.has_baseline_func()
        && !node.is_reference_baseline
        && (height.is_auto() || height.is_undefined())
        && style.min_dimension(Dimension::Height).is_undefined()
        && style.max_dimension(Dimension::Height).is_undefined()
        && (flex_basis.is_auto() || flex_basis.is_undefined())
        && !has_non_zero_flex(node)
        && style.box_sizing == BoxSizing::BorderBox
        && !is_defined(style.aspect_ratio())
        && style.position_type != PositionType::Absolute
        && style.overflow != Overflow::Scroll
        && style.display == Display::Flex
        && is_column(style.flex_direction)
        && style.align_items == Align::Stretch
        && (style.align_self == Align::Auto || style.align_self == Align::Stretch)
        && matches!(style.justify_content, Justify::Auto | Justify::FlexStart)
        && style.flex_wrap == Wrap::NoWrap
        && !style.gap(Gutter::All).is_defined()
        && !style.gap(Gutter::Row).is_defined()
        && !has_relative_percent_position
        && !has_non_zero_vertical_spacing(style)
        && !has_percentage_length(style)
}

fn can_skip_height_fit_content(root: &Node) -> bool {
    const MAX_PENDING_NODES: usize = 64;
    let mut stack: Vec<*const Node> = vec![root];
    while let Some(node) = stack.pop() {
        let node = unsafe { &*node };
        if !is_height_fit_content_independent(node) {
            return false;
        }
        for child in node.layout_children() {
            if stack.len() == MAX_PENDING_NODES {
                return false;
            }
            stack.push(child);
        }
    }
    true
}

pub fn has_conflicting_width_bounds(node: &Node, direction: Direction, owner_width: f32) -> bool {
    let min =
        node.style
            .resolved_min_dimension(direction, Dimension::Width, owner_width, owner_width);
    let max =
        node.style
            .resolved_max_dimension(direction, Dimension::Width, owner_width, owner_width);
    optional_at_least(min, 0.0) && optional_at_least(max, 0.0) && min > max
}

fn has_item_with_conflicting_width_bounds(
    node: &Node,
    direction: Direction,
    available_inner_width: f32,
) -> bool {
    node.layout_children().into_iter().any(|child| {
        let child = unsafe { &*child };
        child.style.display != Display::None
            && child.style.position_type != PositionType::Absolute
            && has_conflicting_width_bounds(child, direction, available_inner_width)
    })
}

pub fn uses_content_box_aspect_ratio(node: &Node) -> bool {
    !node.has_errata(Errata::FLEX_ASPECT_RATIO_USES_BORDER_BOX)
        && node.style.box_sizing == BoxSizing::ContentBox
}

pub fn transfer_content_box_aspect_ratio(
    style: &Style,
    border_box_size: f32,
    from: Dimension,
    direction: Direction,
    owner_width: f32,
) -> f32 {
    let content_box_size = max_or_defined(
        0.0,
        border_box_size
            - style.compute_padding_and_border_for_dimension(direction, from, owner_width),
    );
    let ratio = style.aspect_ratio();
    let transferred = if from == Dimension::Width {
        content_box_size / ratio
    } else {
        content_box_size * ratio
    };
    let to = if from == Dimension::Width {
        Dimension::Height
    } else {
        Dimension::Width
    };
    transferred + style.compute_padding_and_border_for_dimension(direction, to, owner_width)
}

pub fn transfer_bounded_content_box_cross_size(
    node: &Node,
    cross_size: f32,
    cross_axis: FlexDirection,
    direction: Direction,
    owner_cross_size: f32,
    owner_width: f32,
) -> f32 {
    let cross_dimension = dimension(cross_axis);
    let maximum = node.style.resolved_max_dimension(
        direction,
        cross_dimension,
        owner_cross_size,
        owner_width,
    );
    let used = bound_axis(
        node,
        cross_axis,
        direction,
        min_or_defined(cross_size, maximum),
        owner_cross_size,
        owner_width,
    );
    transfer_content_box_aspect_ratio(&node.style, used, cross_dimension, direction, owner_width)
}

fn can_stretch_aspect_ratio_item_for_basis(
    node: &Node,
    child: &Node,
    cross_axis: FlexDirection,
    direction: Direction,
    owner_cross_size: f32,
) -> bool {
    node.style.flex_wrap == Wrap::NoWrap
        && has_stretchable_aspect_ratio_cross_size(child, cross_axis, owner_cross_size)
        && !child.style.flex_start_margin_is_auto(cross_axis, direction)
        && !child.style.flex_end_margin_is_auto(cross_axis, direction)
}

fn compute_flex_basis_for_child(
    use_row_contributions: bool,
    node: *mut Node,
    child_ptr: *mut Node,
    width: f32,
    width_mode: SizingMode,
    height: f32,
    owner_width: f32,
    owner_height: f32,
    height_mode: SizingMode,
    direction: Direction,
    data: &mut LayoutData,
    depth: u32,
    generation: u32,
    style_flex_basis: crate::length::SizeLength,
    takes_row_contributions: bool,
) -> bool {
    let node_ref = unsafe { &*node };
    let child = unsafe { &mut *child_ptr };
    let main_axis = resolve_direction(node_ref.style.flex_direction, direction);
    let is_main_axis_row = is_row(main_axis);
    let main_axis_size = if is_main_axis_row { width } else { height };
    let main_axis_owner_size = if is_main_axis_row {
        owner_width
    } else {
        owner_height
    };
    let mut child_width = UNDEFINED;
    let mut child_height = UNDEFINED;
    let has_length_basis = style_flex_basis.is_points() || style_flex_basis.is_percent();
    let resolved_flex_basis = if has_length_basis {
        child.resolve_processed_flex_basis(
            style_flex_basis,
            direction,
            main_axis,
            main_axis_owner_size,
            owner_width,
        )
    } else {
        UNDEFINED
    };
    let web_flex_basis = has_length_basis && child.config().use_web_flex_basis();
    let has_exact_main_size = (if is_main_axis_row {
        width_mode
    } else {
        height_mode
    }) == SizingMode::StretchFit;
    let mut use_resolved_flex_basis = is_defined(resolved_flex_basis) && is_defined(main_axis_size);
    let mut is_flexible_length_in_content_sized_row = false;
    let mut uses_max_content_contribution = false;
    let mut flex_basis_caps_content = false;
    let mut flex_basis_floors_content = false;

    if web_flex_basis {
        let is_percentage_of_indefinite_main_size =
            !has_exact_main_size && style_flex_basis.is_percent();
        is_flexible_length_in_content_sized_row = use_row_contributions
            && takes_row_contributions
            && !node_ref.has_errata(Errata::STRETCH_FLEX_BASIS);
        use_resolved_flex_basis = use_resolved_flex_basis
            && !is_percentage_of_indefinite_main_size
            && !is_flexible_length_in_content_sized_row;
        uses_max_content_contribution = style_flex_basis.is_points()
            && (is_undefined(main_axis_size) || is_flexible_length_in_content_sized_row);
        flex_basis_caps_content = uses_max_content_contribution && child.resolve_flex_grow() == 0.0;
        flex_basis_floors_content =
            uses_max_content_contribution && child.resolve_flex_shrink() == 0.0;
    }

    if use_resolved_flex_basis {
        if is_undefined(child.layout.computed_flex_basis)
            || (web_flex_basis
                && (has_exact_main_size
                    || child.layout.computed_flex_basis_generation != generation))
        {
            let padding_and_border =
                padding_and_border_for_axis(child, main_axis, direction, owner_width);
            child.layout.computed_flex_basis =
                max_or_defined(resolved_flex_basis, padding_and_border);
        }
    } else if flex_basis_caps_content && flex_basis_floors_content {
        child.layout.computed_flex_basis = max_or_defined(
            resolved_flex_basis,
            padding_and_border_for_axis(child, main_axis, direction, owner_width),
        );
    } else {
        let is_row_style_dim_defined = child.has_definite_length(Dimension::Width, owner_width)
            && !(is_flexible_length_in_content_sized_row
                && child.processed_dimension(Dimension::Width).is_percent());
        let is_column_style_dim_defined =
            child.has_definite_length(Dimension::Height, owner_height);

        if is_main_axis_row && is_row_style_dim_defined {
            let padding_and_border =
                padding_and_border_for_axis(child, FlexDirection::Row, direction, owner_width);
            child.layout.computed_flex_basis = max_or_defined(
                child.resolved_dimension(direction, Dimension::Width, owner_width, owner_width),
                padding_and_border,
            );
        } else if !is_main_axis_row && is_column_style_dim_defined {
            let padding_and_border =
                padding_and_border_for_axis(child, FlexDirection::Column, direction, owner_width);
            child.layout.computed_flex_basis = max_or_defined(
                child.resolved_dimension(direction, Dimension::Height, owner_height, owner_width),
                padding_and_border,
            );
        } else {
            let mut child_width_mode = SizingMode::MaxContent;
            let mut child_height_mode = SizingMode::MaxContent;
            let aspect_ratio = child.style.aspect_ratio();
            let margin_row = child
                .style
                .compute_margin_for_axis(FlexDirection::Row, owner_width);
            let margin_column = child
                .style
                .compute_margin_for_axis(FlexDirection::Column, owner_width);

            if is_row_style_dim_defined {
                child_width =
                    child.resolved_dimension(direction, Dimension::Width, owner_width, owner_width)
                        + margin_row;
                child_width_mode = SizingMode::StretchFit;
            }
            if is_column_style_dim_defined {
                child_height = child.resolved_dimension(
                    direction,
                    Dimension::Height,
                    owner_height,
                    owner_width,
                ) + margin_column;
                child_height_mode = SizingMode::StretchFit;
            }

            let is_row_that_shrinks_to_fit = is_main_axis_row
                && is_row(child.style.flex_direction)
                && !child.has_measure_func()
                && !child.has_errata(Errata::STRETCH_FLEX_BASIS)
                && !child.has_errata(Errata::FIT_CONTENT_ROW_KEEPS_MAX_CONTENT_WIDTH);
            if !is_row_that_shrinks_to_fit
                && ((!is_main_axis_row && node_ref.style.overflow == Overflow::Scroll)
                    || node_ref.style.overflow != Overflow::Scroll)
                && is_undefined(child_width)
                && is_defined(width)
            {
                child_width = width;
                child_width_mode = SizingMode::FitContent;
            }

            let parent_does_not_scroll = node_ref.style.overflow != Overflow::Scroll;
            let mut apply_height_fit_content = is_main_axis_row || parent_does_not_scroll;
            if node_ref
                .config()
                .is_experimental_feature_enabled(ExperimentalFeature::FixFlexBasisFitContent)
            {
                let child_had_overflow = child.is_dirty() && child.layout.had_overflow;
                let has_height_independent_subtree = !is_main_axis_row
                    && parent_does_not_scroll
                    && is_undefined(child_height)
                    && is_defined(height)
                    && is_column_stretch_edge(Some(node_ref), Some(child))
                    && is_in_column_stretch_scroll_subtree(node_ref)
                    && can_skip_height_fit_content(child);
                if has_height_independent_subtree && child_had_overflow {
                    child.layout.had_overflow = false;
                }
                if has_height_independent_subtree {
                    apply_height_fit_content = false;
                }
            }
            if apply_height_fit_content && is_undefined(child_height) && is_defined(height) {
                child_height = height;
                child_height_mode = SizingMode::FitContent;
            }

            if is_defined(aspect_ratio) {
                if !is_main_axis_row && child_width_mode == SizingMode::StretchFit {
                    child_height = if uses_content_box_aspect_ratio(child) {
                        margin_column
                            + transfer_bounded_content_box_cross_size(
                                child,
                                child_width - margin_row,
                                FlexDirection::Row,
                                direction,
                                owner_width,
                                owner_width,
                            )
                    } else {
                        margin_column + (child_width - margin_row) / aspect_ratio
                    };
                    child_height_mode = SizingMode::StretchFit;
                } else if is_main_axis_row && child_height_mode == SizingMode::StretchFit {
                    child_width = if uses_content_box_aspect_ratio(child) {
                        margin_row
                            + transfer_bounded_content_box_cross_size(
                                child,
                                child_height - margin_column,
                                FlexDirection::Column,
                                direction,
                                owner_height,
                                owner_width,
                            )
                    } else {
                        margin_row + (child_height - margin_column) * aspect_ratio
                    };
                    child_width_mode = SizingMode::StretchFit;
                }
            }

            let has_exact_width = is_defined(width) && width_mode == SizingMode::StretchFit;
            let child_width_stretch = resolve_child_alignment(node_ref, child) == Align::Stretch
                && child_width_mode != SizingMode::StretchFit;
            if !is_main_axis_row
                && !is_row_style_dim_defined
                && has_exact_width
                && child_width_stretch
                && (!is_defined(aspect_ratio)
                    || child.has_errata(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE)
                    || can_stretch_aspect_ratio_item_for_basis(
                        node_ref,
                        child,
                        FlexDirection::Row,
                        direction,
                        owner_width,
                    ))
            {
                child_width = width;
                child_width_mode = SizingMode::StretchFit;
                if is_defined(aspect_ratio) {
                    child_height = if uses_content_box_aspect_ratio(child) {
                        margin_column
                            + transfer_bounded_content_box_cross_size(
                                child,
                                child_width - margin_row,
                                FlexDirection::Row,
                                direction,
                                owner_width,
                                owner_width,
                            )
                    } else {
                        (child_width - margin_row) / aspect_ratio
                    };
                    child_height_mode = SizingMode::StretchFit;
                }
            }

            let has_exact_height = is_defined(height) && height_mode == SizingMode::StretchFit;
            let child_height_stretch = resolve_child_alignment(node_ref, child) == Align::Stretch
                && child_height_mode != SizingMode::StretchFit;
            if is_main_axis_row
                && has_exact_height
                && child_height_stretch
                && has_stretchable_cross_size(node_ref, child, FlexDirection::Column, owner_height)
                && (!is_defined(aspect_ratio)
                    || child.has_errata(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE)
                    || can_stretch_aspect_ratio_item_for_basis(
                        node_ref,
                        child,
                        FlexDirection::Column,
                        direction,
                        owner_height,
                    ))
            {
                child_height = height;
                child_height_mode = SizingMode::StretchFit;
                if is_defined(aspect_ratio) {
                    child_width = if uses_content_box_aspect_ratio(child) {
                        margin_row
                            + transfer_bounded_content_box_cross_size(
                                child,
                                child_height - margin_column,
                                FlexDirection::Column,
                                direction,
                                owner_height,
                                owner_width,
                            )
                    } else {
                        (child_height - margin_column) * aspect_ratio
                    };
                    child_width_mode = SizingMode::StretchFit;
                }
            }

            constrain_max_size_for_mode(
                child,
                direction,
                FlexDirection::Row,
                owner_width,
                owner_width,
                &mut child_width_mode,
                &mut child_width,
            );
            constrain_max_size_for_mode(
                child,
                direction,
                FlexDirection::Column,
                owner_height,
                owner_width,
                &mut child_height_mode,
                &mut child_height,
            );

            calculate_layout_internal(
                child_ptr,
                child_width,
                child_height,
                direction,
                child_width_mode,
                child_height_mode,
                owner_width,
                owner_height,
                false,
                LayoutPassReason::MeasureChild,
                data,
                depth,
                generation,
            );

            let child = unsafe { &mut *child_ptr };
            child.layout.computed_flex_basis = max_or_defined(
                child.layout.measured_dimension(dimension(main_axis)),
                padding_and_border_for_axis(child, main_axis, direction, owner_width),
            );
        }
    }

    let child = unsafe { &mut *child_ptr };
    let mut is_row_contribution_in_place_of_flex_basis = false;
    if !use_row_contributions {
        if flex_basis_caps_content != flex_basis_floors_content {
            let flex_basis = max_or_defined(
                resolved_flex_basis,
                padding_and_border_for_axis(child, main_axis, direction, owner_width),
            );
            let content_size = child.layout.computed_flex_basis;
            child.layout.computed_flex_basis = if flex_basis_caps_content {
                min_or_defined(content_size, flex_basis)
            } else {
                max_or_defined(content_size, flex_basis)
            };
        }
    } else if uses_max_content_contribution
        && (takes_row_contributions || flex_basis_caps_content != flex_basis_floors_content)
    {
        let flex_basis = max_or_defined(
            resolved_flex_basis,
            padding_and_border_for_axis(child, main_axis, direction, owner_width),
        );
        let mut flex_base_size = child.layout.computed_flex_basis;
        if flex_basis_caps_content {
            flex_base_size = min_or_defined(flex_base_size, flex_basis);
        }
        if flex_basis_floors_content {
            flex_base_size = max_or_defined(flex_base_size, flex_basis);
        }
        if is_flexible_length_in_content_sized_row {
            let within = |size: f32| {
                bound_axis_within_min_and_max(
                    child,
                    direction,
                    main_axis,
                    size,
                    main_axis_owner_size,
                    owner_width,
                )
            };
            if within(flex_base_size) == within(flex_basis) {
                flex_base_size = flex_basis;
            }
        }
        child.layout.computed_flex_basis = flex_base_size;
        is_row_contribution_in_place_of_flex_basis =
            takes_row_contributions && flex_base_size != flex_basis;
    }
    child.layout.computed_flex_basis_generation = generation;
    is_row_contribution_in_place_of_flex_basis
}

pub fn compute_flex_basis_for_children(
    use_row_contributions: bool,
    node: *mut Node,
    available_inner_width: f32,
    available_inner_height: f32,
    owner_width: f32,
    owner_height: f32,
    width_sizing_mode: SizingMode,
    height_sizing_mode: SizingMode,
    direction: Direction,
    main_axis: FlexDirection,
    perform_layout: bool,
    data: &mut LayoutData,
    depth: u32,
    generation: u32,
) -> FlexBasisResult {
    let mut result = FlexBasisResult::default();
    let mut single_flex_child: *mut Node = std::ptr::null_mut();
    let children = unsafe { (*node).layout_children() };
    let main_mode = if is_row(main_axis) {
        width_sizing_mode
    } else {
        height_sizing_mode
    };

    if main_mode == SizingMode::StretchFit {
        for &child in &children {
            let child_ref = unsafe { &*child };
            if child_ref.is_node_flexible() {
                if !single_flex_child.is_null()
                    || inexact_equals(child_ref.resolve_flex_grow(), 0.0)
                    || inexact_equals(child_ref.resolve_flex_shrink(), 0.0)
                {
                    single_flex_child = std::ptr::null_mut();
                    break;
                }
                single_flex_child = child;
            }
        }
    }

    let mut has_conflicting_item: Option<bool> = None;
    for &child_ptr in &children {
        let child = unsafe { &mut *child_ptr };
        child.process_dimensions();
        if child.style.display == Display::None {
            if perform_layout {
                zero_out_layout_recursively(child_ptr);
                child.has_new_layout = true;
                child.set_dirty(false);
            }
            continue;
        }
        if perform_layout {
            let child_direction = child.resolve_direction(direction);
            child.set_position(
                child_direction,
                available_inner_width,
                available_inner_height,
            );
        }
        if child.style.position_type == PositionType::Absolute {
            continue;
        }
        let node_ref = unsafe { &*node };
        if child_ptr == single_flex_child
            && !node_ref.has_errata(Errata::FLEX_FACTOR_SUM_BELOW_ONE_IGNORED)
            && (child.resolve_flex_grow() < 1.0 || child.resolve_flex_shrink() < 1.0)
        {
            child.layout.computed_flex_basis = UNDEFINED;
            single_flex_child = std::ptr::null_mut();
        }
        if child_ptr == single_flex_child {
            child.layout.computed_flex_basis_generation = generation;
            child.layout.computed_flex_basis = 0.0;
        } else {
            let flex_basis = child.process_flex_basis();
            let mut takes_row_contributions = false;
            if use_row_contributions && flex_basis.is_points() && child.is_node_flexible() {
                let conflicting = *has_conflicting_item.get_or_insert_with(|| {
                    has_item_with_conflicting_width_bounds(
                        node_ref,
                        direction,
                        available_inner_width,
                    )
                });
                takes_row_contributions = !conflicting;
            }
            let took = compute_flex_basis_for_child(
                use_row_contributions,
                node,
                child_ptr,
                available_inner_width,
                width_sizing_mode,
                available_inner_height,
                owner_width,
                owner_height,
                height_sizing_mode,
                direction,
                data,
                depth,
                generation,
                flex_basis,
                takes_row_contributions,
            );
            result.has_row_contribution |= took;
        }
        let child = unsafe { &*child_ptr };
        result.total_outer_flex_basis += child.layout.computed_flex_basis
            + child
                .style
                .compute_margin_for_axis(main_axis, available_inner_width);
    }
    result
}
