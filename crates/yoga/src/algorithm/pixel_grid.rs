use crate::enums::{Dimension, NodeType, PhysicalEdge};
use crate::node::Node;
use crate::numeric::{UNDEFINED, inexact_equals_f64};

fn round_to_pixel_grid_f64(value: f64, scale: f64, force_ceil: bool, force_floor: bool) -> f64 {
    let mut scaled = value * scale;
    let mut fractional = (scaled - scaled.trunc()).copysign(scaled);
    if fractional < 0.0 {
        fractional += 1.0;
    }
    if inexact_equals_f64(fractional, 0.0) {
        scaled -= fractional;
    } else if inexact_equals_f64(fractional, 1.0) || force_ceil {
        scaled = scaled - fractional + 1.0;
    } else if force_floor {
        scaled -= fractional;
    } else {
        let rounds_up =
            !fractional.is_nan() && (fractional > 0.5 || inexact_equals_f64(fractional, 0.5));
        scaled = scaled - fractional + if rounds_up { 1.0 } else { 0.0 };
    }
    if scaled.is_nan() || scale.is_nan() {
        f64::from(UNDEFINED)
    } else {
        scaled / scale
    }
}

pub fn round_value_to_pixel_grid(
    value: f64,
    scale: f64,
    force_ceil: bool,
    force_floor: bool,
) -> f32 {
    round_to_pixel_grid_f64(value, scale, force_ceil, force_floor) as f32
}

fn round_layout_results(
    node: *mut Node,
    absolute_left: f64,
    absolute_top: f64,
    with_subtree: bool,
) {
    let node_ref = unsafe { &mut *node };
    let scale = f64::from(node_ref.config().point_scale_factor());
    let left = f64::from(node_ref.layout.position(PhysicalEdge::Left));
    let top = f64::from(node_ref.layout.position(PhysicalEdge::Top));
    let width = f64::from(node_ref.layout.dimension(Dimension::Width));
    let height = f64::from(node_ref.layout.dimension(Dimension::Height));
    let absolute_node_left = absolute_left + left;
    let absolute_node_top = absolute_top + top;
    let absolute_node_right = absolute_node_left + width;
    let absolute_node_bottom = absolute_node_top + height;

    if scale != 0.0 {
        let text = node_ref.node_type == NodeType::Text;
        node_ref.set_layout_position(
            round_value_to_pixel_grid(left, scale, false, text),
            PhysicalEdge::Left,
        );
        node_ref.set_layout_position(
            round_value_to_pixel_grid(top, scale, false, text),
            PhysicalEdge::Top,
        );
        let scaled_width = width * scale;
        let fractional_width = !inexact_equals_f64(scaled_width.round(), scaled_width);
        let scaled_height = height * scale;
        let fractional_height = !inexact_equals_f64(scaled_height.round(), scaled_height);
        let rounded_width = if text && !fractional_width {
            (scaled_width.round() / scale) as f32
        } else {
            (round_to_pixel_grid_f64(absolute_node_right, scale, text, false)
                - round_to_pixel_grid_f64(absolute_node_left, scale, false, text))
                as f32
        };
        let rounded_height = if text && !fractional_height {
            (scaled_height.round() / scale) as f32
        } else {
            (round_to_pixel_grid_f64(absolute_node_bottom, scale, text, false)
                - round_to_pixel_grid_f64(absolute_node_top, scale, false, text)) as f32
        };
        node_ref
            .layout
            .set_dimension(Dimension::Width, rounded_width);
        node_ref
            .layout
            .set_dimension(Dimension::Height, rounded_height);
    }

    if with_subtree {
        for &child in node_ref.children() {
            if unsafe { (*child).owner() } != node {
                continue;
            }
            round_layout_results(child, absolute_node_left, absolute_node_top, true);
        }
    }
}

pub fn round_node_to_pixel_grid(node: *mut Node) {
    round_layout_results(node, 0.0, 0.0, false);
}

pub fn round_layout_results_to_pixel_grid(node: *mut Node, absolute_left: f64, absolute_top: f64) {
    round_layout_results(node, absolute_left, absolute_top, true);
}
