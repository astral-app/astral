use astral_yoga::*;

use crate::support::*;

#[test]
fn justify_content_row_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(92.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(82.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(72.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(72.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(82.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(92.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(36.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(56.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(56.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(36.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_space_between() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(92.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(92.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(12.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(12.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(72.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(82.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(92.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(72.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(82.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(92.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(36.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(56.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(36.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(56.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_space_between() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(92.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(92.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(12.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(12.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_min_width_and_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_width(root, 50.0);
    node_style_set_margin(root, Edge::Left, 100.0);
    node_style_set_justify_content(root, Justify::Center);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.0);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(100.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(15.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(100.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(15.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_max_width_and_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_max_width(root, 80.0);
    node_style_set_margin(root, Edge::Left, 100.0);
    node_style_set_justify_content(root, Justify::Center);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.0);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(100.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(100.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_min_height_and_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_height(root, 50.0);
    node_style_set_margin(root, Edge::Top, 100.0);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.0);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(100.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(100.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_max_height_and_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 100.0);
    node_style_set_max_height(root, 80.0);
    node_style_set_margin(root, Edge::Top, 100.0);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.0);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(100.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(30.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(100.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(30.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_space_evenly() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(74.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(46.0, node_layout_get_top(root_child1));
    assert_float_eq(102.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(74.0, node_layout_get_top(root_child2));
    assert_float_eq(102.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_space_evenly() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_justify_content(root, Justify::SpaceEvenly);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(26.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(51.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(77.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(77.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(51.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(26.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_min_width_with_padding_child_width_greater_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 1000.0);
    node_style_set_height(root, 1584.0);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_content(root_child0, Align::Stretch);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_justify_content(root_child0_child0, Justify::Center);
    node_style_set_align_content(root_child0_child0, Align::Stretch);
    node_style_set_min_width(root_child0_child0, 400.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 100.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0, 300.0);
    node_style_set_align_content(root_child0_child0_child0, Align::Stretch);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1000.0, node_layout_get_width(root));
    assert_float_eq(1584.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1000.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1000.0, node_layout_get_width(root));
    assert_float_eq(1584.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1000.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(500.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_min_width_with_padding_child_width_lower_than_parent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 1080.0);
    node_style_set_height(root, 1584.0);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_content(root_child0, Align::Stretch);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_justify_content(root_child0_child0, Justify::Center);
    node_style_set_align_content(root_child0_child0, Align::Stretch);
    node_style_set_min_width(root_child0_child0, 400.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 100.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0, 199.0);
    node_style_set_align_content(root_child0_child0_child0, Align::Stretch);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1080.0, node_layout_get_width(root));
    assert_float_eq(1584.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(101.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(199.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1080.0, node_layout_get_width(root));
    assert_float_eq(1584.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(680.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(101.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(199.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_space_between_indefinite_container_dim_with_free_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_min_width(root_child0, 200.0);
    node_style_set_justify_content(root_child0, Justify::SpaceBetween);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_flex_start_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::RowReverse);
    node_style_set_justify_content(root, Justify::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_flex_end_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::RowReverse);
    node_style_set_justify_content(root, Justify::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-18.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(-18.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(62.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(-9.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(31.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(71.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(71.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(31.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-9.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_space_between() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-18.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-18.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_space_evenly() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-18.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_overflow_row_space_evenly_auto_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 102.0);
    node_style_set_height(root, 102.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_style_set_margin_auto(root_child0, Edge::Right);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(102.0, node_layout_get_width(root));
    assert_float_eq(102.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(102.0, node_layout_get_height(root_child0));

    assert_float_eq(22.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(102.0, node_layout_get_height(root_child1));

    assert_float_eq(-18.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(102.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_space_around_only_absolute_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceAround);
    node_style_set_min_width(root, 56.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(56.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(23.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(56.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(23.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_column_space_around_only_absolute_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_justify_content(root, Justify::SpaceAround);
    node_style_set_min_height(root, 56.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(56.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(23.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(56.0, node_layout_get_height(root));

    assert_float_eq(-10.0, node_layout_get_left(root_child0));
    assert_float_eq(23.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn justify_content_row_space_around_only_display_none_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceAround);
    node_style_set_min_width(root, 56.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_display(root_child0, Display::None);
    node_style_set_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(56.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(56.0, node_layout_get_width(root));
    assert_float_eq(0.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}
