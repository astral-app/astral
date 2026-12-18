use astral_yoga::*;

use crate::support::*;

#[test]
fn percentage_width_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 30.0);
    node_style_set_height_percent(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(140.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_position_left_top() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 45.0);
    node_style_set_height_percent(root_child0, 55.0);
    node_style_set_position_percent(root_child0, Edge::Left, 10.0);
    node_style_set_position_percent(root_child0, Edge::Top, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(80.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(220.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(260.0, node_layout_get_left(root_child0));
    assert_float_eq(80.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(220.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_position_bottom_right() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 55.0);
    node_style_set_height_percent(root_child0, 15.0);
    node_style_set_position_percent(root_child0, Edge::Bottom, 10.0);
    node_style_set_position_percent(root_child0, Edge::Right, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(-100.0, node_layout_get_left(root_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0));
    assert_float_eq(275.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(125.0, node_layout_get_left(root_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0));
    assert_float_eq(275.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(125.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(125.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(75.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(75.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(125.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(75.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_cross() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(125.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(125.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(75.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(125.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(125.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(75.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_main_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 10.0);
    node_style_set_max_height_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 10.0);
    node_style_set_max_height_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(52.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(148.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(148.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(52.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(148.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_cross_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 10.0);
    node_style_set_max_height_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 10.0);
    node_style_set_max_height_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(120.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(120.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_main_max_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 15.0);
    node_style_set_max_width_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 10.0);
    node_style_set_max_width_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_cross_max_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 10.0);
    node_style_set_max_width_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 15.0);
    node_style_set_max_width_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(160.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_main_min_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 15.0);
    node_style_set_min_width_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 10.0);
    node_style_set_min_width_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_flex_basis_cross_min_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 10.0);
    node_style_set_min_width_percent(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 15.0);
    node_style_set_min_width_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_multiple_nested_with_padding_margin_and_percentage_values() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 10.0);
    node_style_set_min_width_percent(root_child0, 60.0);
    node_style_set_margin(root_child0, Edge::All, 5.0);
    node_style_set_padding(root_child0, Edge::All, 3.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0, Edge::All, 5.0);
    node_style_set_padding_percent(root_child0_child0, Edge::All, 3.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child0, 45.0);
    node_style_set_margin_percent(root_child0_child0_child0, Edge::All, 5.0);
    node_style_set_padding(root_child0_child0_child0, Edge::All, 3.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 4.0);
    node_style_set_flex_basis_percent(root_child1, 15.0);
    node_style_set_min_width_percent(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(190.0, node_layout_get_width(root_child0));
    assert_float_eq(48.0, node_layout_get_height(root_child0));

    assert_float_eq(8.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(8.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(92.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(36.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(6.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(58.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(142.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(190.0, node_layout_get_width(root_child0));
    assert_float_eq(48.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(8.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(92.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(36.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(6.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(58.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(142.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_margin_should_calculate_based_only_on_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_margin_percent(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_padding_should_calculate_based_only_on_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_padding_percent(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(170.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_absolute_position() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_position_percent(root_child0, Edge::Top, 10.0);
    node_style_set_position_percent(root_child0, Edge::Left, 30.0);
    node_style_set_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_width_height_undefined_parent_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_within_flex_grow() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 350.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child1_child0, 100.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(350.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(250.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(350.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percentage_container_in_wrapping_container() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_align_items(root, Align::Center);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_justify_content(root_child0_child0, Justify::Center);
    node_style_set_width_percent(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1, 50.0);
    node_style_set_height(root_child0_child0_child1, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(75.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(75.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_absolute_position() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width_percent(root_child0, 100.0);
    node_style_set_position_percent(root_child0, Edge::Left, 50.0);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 100.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-60.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_of_minmax_main() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_min_width(root, 60.0);
    node_style_set_max_width(root, 60.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_of_minmax_cross_stretched() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_width(root, 60.0);
    node_style_set_max_width(root, 60.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_absolute_of_minmax_cross_stretched() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_width(root, 60.0);
    node_style_set_max_width(root, 60.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_of_minmax_cross_unstretched() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_width(root, 60.0);
    node_style_set_max_width(root, 60.0);
    node_style_set_height(root, 50.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_of_max_cross_unstretched() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_max_width(root, 60.0);
    node_style_set_height(root, 50.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_width_of_child_in_root_with_no_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_width_of_child_in_row_root_with_no_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 40.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_margin_and_padding_of_child_in_root_with_no_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_margin_percent(root_child0, Edge::Left, 10.0);
    node_style_set_padding_percent(root_child0, Edge::Right, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_width_of_child_in_padded_root_with_no_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_padding(root, Edge::All, 10.0);
    node_style_set_margin(root, Edge::All, 5.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_min_width_percent(root_child0, 150.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(5.0, node_layout_get_left(root));
    assert_float_eq(5.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(5.0, node_layout_get_left(root));
    assert_float_eq(5.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(-40.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_width_of_child_in_root_with_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_max_width(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_offset_of_child_in_root_with_no_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 20.0);
    node_style_set_position_percent(root_child0, Edge::Left, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_width_of_child_in_row_root_with_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_max_width(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 40.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_margin_of_child_in_root_with_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_max_width(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_margin_percent(root_child0, Edge::Left, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 40.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_auto_height_item_is_auto() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_in_column_with_tall_sibling() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 40.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 200.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        40.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        40.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_stretched_item() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_stretched_item_in_auto_height_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_height(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_display(root_child0_child1, Display::Contents);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 100.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child1_child0_child0, 50.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0_child0_child0, 20.0);
    node_insert_child(
        root_child0_child1_child0_child0,
        root_child0_child1_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child1_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child1_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_definite_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_auto_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0_child0, 50.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0_child0_child0, 100.0);
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0,
        0,
    );

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 100.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 100.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child1_child0_child0, 50.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 100.0);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child2_child0, 100.0);
    node_insert_child(root_child0_child2, root_child0_child2_child0, 0);

    let root_child0_child2_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child2_child0_child0, 50.0);
    node_insert_child(
        root_child0_child2_child0,
        root_child0_child2_child0_child0,
        0,
    );

    let root_child0_child2_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child2_child0_child0_child0, 80.0);
    node_insert_child(
        root_child0_child2_child0_child0,
        root_child0_child2_child0_child0_child0,
        0,
    );

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_width(root_child0_child3, 100.0);
    node_style_set_min_height(root_child0_child3, 200.0);
    node_insert_child(root_child0, root_child0_child3, 3);

    let root_child0_child3_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child3_child0, 1.0);
    node_insert_child(root_child0_child3, root_child0_child3_child0, 0);

    let root_child0_child3_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child3_child0_child0, 50.0);
    node_insert_child(
        root_child0_child3_child0,
        root_child0_child3_child0_child0,
        0,
    );

    let root_child0_child3_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child3_child0_child0_child0, 80.0);
    node_insert_child(
        root_child0_child3_child0_child0,
        root_child0_child3_child0_child0_child0,
        0,
    );

    let root_child0_child4 = node_new_with_config(config);
    node_style_set_width(root_child0_child4, 100.0);
    node_insert_child(root_child0, root_child0_child4, 4);

    let root_child0_child4_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child4_child0, 60.0);
    node_style_set_aspect_ratio(root_child0_child4_child0, 1.0);
    node_style_set_align_self(root_child0_child4_child0, Align::FlexStart);
    node_insert_child(root_child0_child4, root_child0_child4_child0, 0);

    let root_child0_child4_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child4_child0_child0, 50.0);
    node_insert_child(
        root_child0_child4_child0,
        root_child0_child4_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(200.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child2_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child2_child0_child0_child0),
    );

    assert_float_eq(300.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child3_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child3_child0_child0_child0),
    );

    assert_float_eq(400.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child4_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child0_child4_child0_child0),
    );
    assert_float_eq(
        30.0,
        node_layout_get_height(root_child0_child4_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(400.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(300.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(200.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child2_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child2_child0_child0_child0),
    );

    assert_float_eq(100.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child3_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0_child0),
    );
    assert_float_eq(
        80.0,
        node_layout_get_height(root_child0_child3_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child4_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child0_child4_child0_child0),
    );
    assert_float_eq(
        30.0,
        node_layout_get_height(root_child0_child4_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_max_height_of_auto_height_item() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_max_height_percent(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_min_height_percent(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 20.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_flex_basis_in_auto_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_flex_basis_percent(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child1_child0, 50.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0_child0, 40.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(140.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        40.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(140.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        40.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_absolute_child_of_auto_height_item() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child1, PositionType::Absolute);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height_percent(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_stretched_item_in_wrapping_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 150.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 150.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child1_child0, 50.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0_child0, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(145.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(145.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(155.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(78.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(145.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(145.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(155.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(78.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_auto_height_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height_percent(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 20.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 50.0);
    node_style_set_height_percent(root_child0_child2, 50.0);
    node_style_set_align_self(root_child0_child2, Align::FlexStart);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child2_child0, 20.0);
    node_insert_child(root_child0_child2, root_child0_child2_child0, 0);

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_width(root_child0_child3, 50.0);
    node_style_set_max_height_percent(root_child0_child3, 10.0);
    node_insert_child(root_child0, root_child0_child3, 3);

    let root_child0_child3_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child3_child0, 20.0);
    node_insert_child(root_child0_child3, root_child0_child3_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child3_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child3_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_auto_height_wrapping_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height_percent(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 20.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 50.0);
    node_style_set_min_height_percent(root_child0_child2, 80.0);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child2_child0, 20.0);
    node_insert_child(root_child0_child2, root_child0_child2_child0, 0);

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_width(root_child0_child3, 50.0);
    node_style_set_height(root_child0_child3, 30.0);
    node_insert_child(root_child0, root_child0_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(130.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(130.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_row_in_auto_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1, 50.0);
    node_style_set_height_percent(root_child0_child0_child1, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child1_child0, 20.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_max_height_of_item_in_auto_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_max_height_percent(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0_child0, 100.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_max_height_of_growing_item_in_min_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_min_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_max_height_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 20.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_height_of_shrinking_item_in_max_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_max_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_min_height_percent(root_child0_child0, 80.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 80.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 80.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_max_width_of_growing_item_in_auto_height_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_max_width_percent(root_child0, 25.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_row_with_no_available_height() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height_percent(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_max_height_percent(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child2_child0, 20.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_min_height_percent(root_child3, 50.0);
    node_style_set_max_height_percent(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_height(root_child3_child0, 20.0);
    node_insert_child(root_child3, root_child3_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child3_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child3_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_measured_in_row_of_indefinite_height() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child1, 50.0);
    node_style_set_aspect_ratio(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_height_of_item_in_wrapping_row_with_no_available_height() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height_percent(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height_percent(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child2_child0, 20.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_max_height_of_item_resolves_against_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_min_height_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 120.0);
    node_style_set_max_height_percent(root_child0_child1, 25.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child2, 1.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_max_width_of_item_resolves_against_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_min_width_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 120.0);
    node_style_set_max_width_percent(root_child0_child1, 25.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child2, 1.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_width_of_item_resolves_against_wrapping_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_min_width_percent(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_min_width_percent(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_min_width_percent(root_child0_child2, 50.0);
    node_style_set_height(root_child0_child2, 10.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_padding_in_min_height_of_item_resolves_against_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_min_height(root_child0_child0, 50.0);
    node_style_set_padding_percent(root_child0_child0, Edge::Top, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(130.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(130.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_max_height_of_growing_item_resolves_against_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_height(root_child0_child0, 80.0);
    node_style_set_max_height_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_height_of_item_resolves_against_content_box_of_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 200.0);
    node_style_set_padding(root_child0, Edge::All, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_min_height_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_min_max_height_of_item_in_auto_height_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_min_height_percent(root_child0_child0, 25.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_padding(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_min_height_percent(root_child1_child0, 50.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child2_child0, 120.0);
    node_style_set_max_height_percent(root_child2_child0, 25.0);
    node_insert_child(root_child2, root_child2_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(120.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child2_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(120.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child2_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn percent_max_width_of_growing_item_in_content_sized_root() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_max_width_percent(root_child0, 20.0);
    node_style_set_height(root_child0, 10.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(160.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
