use astral_yoga::*;

use crate::support::*;

#[test]
fn align_items_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_display_none_first() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 30.0);
    node_style_set_display(root_child0_child0, Display::None);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(-50.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_self_baseline_display_none_is_not_baseline_layout() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin(root_child1, Edge::Bottom, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 20.0);
    node_style_set_align_self(root_child2, Align::Baseline);
    node_style_set_display(root_child2, Display::None);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_row_of_fixed_size_items_in_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::Baseline);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(350.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(300.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_row_of_content_sized_items_in_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::Baseline);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 30.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child1, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(350.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(300.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_self_baseline_line_stretches_items_to_its_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin(root_child1, Edge::Bottom, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_style_set_align_self(root_child2, Align::Baseline);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(150.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(60.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(150.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(60.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_self_baseline_multiline_fits_lines() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin(root_child1, Edge::Bottom, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_style_set_align_self(root_child2, Align::Baseline);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(70.0, node_layout_get_left(root_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(20.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_line_fits_taller_flex_end_item() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin(root_child1, Edge::Top, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 70.0);
    node_style_set_align_self(root_child2, Align::FlexEnd);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(70.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(150.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(70.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_multiline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 25.0);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 25.0);
    node_style_set_height(root_child1_child0, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 25.0);
    node_style_set_height(root_child1_child1, 10.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_width(root_child1_child2, 25.0);
    node_style_set_height(root_child1_child2, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_width(root_child1_child3, 25.0);
    node_style_set_height(root_child1_child3, 10.0);
    node_insert_child(root_child1, root_child1_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_multiline_override() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 25.0);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 25.0);
    node_style_set_height(root_child1_child0, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 25.0);
    node_style_set_height(root_child1_child1, 10.0);
    node_style_set_align_self(root_child1_child1, Align::Baseline);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_width(root_child1_child2, 25.0);
    node_style_set_height(root_child1_child2, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_width(root_child1_child3, 25.0);
    node_style_set_height(root_child1_child3, 10.0);
    node_style_set_align_self(root_child1_child3, Align::Baseline);
    node_insert_child(root_child1, root_child1_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_multiline_no_override_on_secondline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 25.0);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 25.0);
    node_style_set_height(root_child1_child0, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 25.0);
    node_style_set_height(root_child1_child1, 10.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_width(root_child1_child2, 25.0);
    node_style_set_height(root_child1_child2, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_width(root_child1_child3, 25.0);
    node_style_set_height(root_child1_child3, 10.0);
    node_style_set_align_self(root_child1_child3, Align::Baseline);
    node_insert_child(root_child1, root_child1_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_top() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_style_set_position(root_child0, Edge::Top, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_top2() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_position(root_child1, Edge::Top, 5.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(45.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(45.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_double_nested_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 15.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(15.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(15.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_style_set_margin(root_child0, Edge::All, 5.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_style_set_margin(root_child1_child0, Edge::All, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(44.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(1.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(1.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child1));
    assert_float_eq(44.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(-1.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(1.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_child_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_padding(root_child1, Edge::All, 5.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(55.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(5.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(-5.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(-5.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_multiline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0, 50.0);
    node_style_set_height(root_child2_child0, 10.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_baseline_multiline_row_and_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0, 50.0);
    node_style_set_height(root_child2_child0, 10.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_center_child_with_margin_bigger_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 52.0);
    node_style_set_width(root, 52.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::Center);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 52.0);
    node_style_set_height(root_child0_child0, 52.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 10.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_flex_end_child_with_margin_bigger_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 52.0);
    node_style_set_width(root, 52.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::FlexEnd);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 52.0);
    node_style_set_height(root_child0_child0, 52.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 10.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_center_child_without_margin_bigger_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 52.0);
    node_style_set_width(root, 52.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::Center);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 72.0);
    node_style_set_height(root_child0_child0, 72.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(-10.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(-10.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_flex_end_child_without_margin_bigger_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 52.0);
    node_style_set_width(root, 52.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::FlexEnd);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 72.0);
    node_style_set_height(root_child0_child0, 72.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(-10.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(52.0, node_layout_get_width(root));
    assert_float_eq(52.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(-10.0, node_layout_get_top(root_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(72.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_center_should_size_based_on_content() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_margin(root, Edge::Top, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 20.0);
    node_style_set_height(root_child0_child0_child0, 20.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(20.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(20.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_stretch_should_size_based_on_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_margin(root, Edge::Top, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 20.0);
    node_style_set_height(root_child0_child0_child0, 20.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(20.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(20.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_flex_start_with_shrinking_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 500.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0_child0, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(500.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_flex_start_with_stretching_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 500.0);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0_child0, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_flex_start_with_shrinking_children_with_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 500.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0_child0, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(500.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_flex_end_with_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 75.0);
    node_style_set_align_items(root, Align::FlexEnd);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_style_set_margin(root_child0, Edge::Right, 5.0);
    node_style_set_margin(root_child0, Edge::Left, 3.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(3.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(58.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(-8.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_stretch_with_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 75.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_style_set_margin(root_child0, Edge::Right, 5.0);
    node_style_set_margin(root_child0, Edge::Left, 3.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(3.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(58.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(-8.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_items_non_stretch_s526008() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 400.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0_child0, Align::FlexStart);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 0.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(400.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}
