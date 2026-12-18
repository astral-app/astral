use astral_yoga::*;

use crate::support::*;

#[test]
fn measure_cache_remeasures_when_width_grows_with_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0_child0, Edge::Left, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("AB CD"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_margin(root_child1, Edge::Left, -10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn measure_cache_remeasures_when_height_grows_with_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_max_height(root, 40.0);
    node_style_set_min_height(root, 20.0);
    node_style_set_margin(root, Edge::Top, 35.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_min_width(root_child0, 120.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0_child0, Edge::Top, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("XX XX XX XX"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_min_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_set_context(root_child0_child1, text_context("XX XX XX XX"));
    node_set_measure_func(root_child0_child1, Some(intrinsic_size_measure));
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(35.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(35.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}
