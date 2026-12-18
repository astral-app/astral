use crate::algorithm::bound_axis::bound_axis_within_min_and_max;
use crate::algorithm::flex_direction::resolve_direction;
use crate::enums::{Direction, Display, PositionType, Wrap};
use crate::node::Node;
use crate::numeric::inexact_equals;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FlexFactorInUse {
    #[default]
    None,
    Grow,
    Shrink,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FlexLineRunningLayout {
    pub total_flex_grow_factors: f32,
    pub total_flex_shrink_scaled_factors: f32,
    pub remaining_free_space: f32,
    pub flex_factor_in_use: FlexFactorInUse,
    pub main_dim: f32,
    pub cross_dim: f32,
}

pub struct FlexLine {
    pub items_in_flow: Vec<*mut Node>,
    pub size_consumed: f32,
    pub number_of_auto_margins: usize,
    pub layout: FlexLineRunningLayout,
}

pub fn calculate_flex_line(
    node: &Node,
    owner_direction: Direction,
    item_owner_width: f32,
    item_owner_main_size: f32,
    available_inner_width: f32,
    available_inner_main_dim: f32,
    children: &[*mut Node],
    cursor: &mut usize,
    line_count: usize,
) -> FlexLine {
    let mut items_in_flow = Vec::with_capacity(node.child_count());
    let mut size_consumed = 0.0;
    let mut total_flex_grow_factors = 0.0;
    let mut total_flex_shrink_scaled_factors = 0.0;
    let mut number_of_auto_margins = 0;
    let mut first_element: *mut Node = std::ptr::null_mut();
    let mut size_consumed_including_min_constraint = 0.0;
    let direction = node.resolve_direction(owner_direction);
    let main_axis = resolve_direction(node.style.flex_direction, direction);
    let is_node_flex_wrap = node.style.flex_wrap != Wrap::NoWrap;
    let gap = node
        .style
        .compute_gap_for_axis(main_axis, available_inner_main_dim);

    while *cursor < children.len() {
        let child_ptr = children[*cursor];
        let child = unsafe { &mut *child_ptr };
        if child.style.display == Display::None
            || child.style.position_type == PositionType::Absolute
        {
            *cursor += 1;
            continue;
        }
        if first_element.is_null() {
            first_element = child_ptr;
        }
        if child
            .style
            .flex_start_margin_is_auto(main_axis, owner_direction)
        {
            number_of_auto_margins += 1;
        }
        if child
            .style
            .flex_end_margin_is_auto(main_axis, owner_direction)
        {
            number_of_auto_margins += 1;
        }
        child.line_index = line_count;
        let child_margin_main_axis = child
            .style
            .compute_margin_for_axis(main_axis, available_inner_width);
        let leading_gap = if child_ptr == first_element { 0.0 } else { gap };
        let flex_basis_with_min_and_max = bound_axis_within_min_and_max(
            child,
            direction,
            main_axis,
            child.layout.computed_flex_basis,
            item_owner_main_size,
            item_owner_width,
        );
        let required_main_dim = size_consumed_including_min_constraint
            + flex_basis_with_min_and_max
            + child_margin_main_axis
            + leading_gap;
        if required_main_dim > available_inner_main_dim
            && !inexact_equals(required_main_dim, available_inner_main_dim)
            && is_node_flex_wrap
            && !items_in_flow.is_empty()
        {
            break;
        }
        size_consumed_including_min_constraint +=
            flex_basis_with_min_and_max + child_margin_main_axis + leading_gap;
        size_consumed += flex_basis_with_min_and_max + child_margin_main_axis + leading_gap;
        if child.is_node_flexible() {
            total_flex_grow_factors += child.resolve_flex_grow();
            total_flex_shrink_scaled_factors +=
                -child.resolve_flex_shrink() * child.layout.computed_flex_basis;
        }
        items_in_flow.push(child_ptr);
        *cursor += 1;
    }

    if total_flex_grow_factors > 0.0 && total_flex_grow_factors < 1.0 {
        total_flex_grow_factors = 1.0;
    }
    if total_flex_shrink_scaled_factors > 0.0 && total_flex_shrink_scaled_factors < 1.0 {
        total_flex_shrink_scaled_factors = 1.0;
    }

    FlexLine {
        items_in_flow,
        size_consumed,
        number_of_auto_margins,
        layout: FlexLineRunningLayout {
            total_flex_grow_factors,
            total_flex_shrink_scaled_factors,
            ..FlexLineRunningLayout::default()
        },
    }
}
