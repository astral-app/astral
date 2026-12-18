use astral_yoga::*;

use crate::support::*;

#[test]
fn static_position_insets_have_no_effect_left_top() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_position_type(root_child0, PositionType::Static);
    node_style_set_position(root_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0, Edge::Left, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_insets_have_no_effect_right_bottom() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_position_type(root_child0, PositionType::Static);
    node_style_set_position(root_child0, Edge::Bottom, 50.0);
    node_style_set_position(root_child0, Edge::Right, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_insets_relative_to_positioned_ancestor() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Left, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_insets_relative_to_positioned_ancestor_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::RowReverse);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Left, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_reverse_static_position_absolute_child_insets_relative_to_positioned_ancestor_row_reverse()
 {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::RowReverse);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::ColumnReverse);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Left, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_insets_relative_to_positioned_ancestor_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_reverse_static_position_absolute_child_insets_relative_to_positioned_ancestor_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::ColumnReverse);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_insets_relative_to_positioned_ancestor_column_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::ColumnReverse);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_reverse_static_position_absolute_child_insets_relative_to_positioned_ancestor_column_reverse()
 {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_flex_direction(root_child0, FlexDirection::ColumnReverse);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::ColumnReverse);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_insets_relative_to_positioned_ancestor_deep() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0, 100.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 100.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 100.0);
    node_style_set_position_type(root_child0_child0_child0_child0, PositionType::Static);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0_child0_child0, 100.0);
    node_style_set_margin(root_child0_child0_child0_child0_child0, Edge::Left, 100.0);
    node_style_set_position_type(
        root_child0_child0_child0_child0_child0,
        PositionType::Static,
    );
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0_child0_child0_child0, 50.0);
    node_style_set_position_type(
        root_child0_child0_child0_child0_child0_child0,
        PositionType::Absolute,
    );
    node_style_set_position(
        root_child0_child0_child0_child0_child0_child0,
        Edge::Top,
        50.0,
    );
    node_style_set_position(
        root_child0_child0_child0_child0_child0_child0,
        Edge::Left,
        50.0,
    );
    node_insert_child(
        root_child0_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        100.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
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
        100.0,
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

    assert_float_eq(
        -350.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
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

    assert_float_eq(
        -50.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_width_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_width_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_width_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_height_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_height_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_height_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_left_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_left_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_left_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_right_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Right, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_right_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Right, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_right_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Right, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_top_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_top_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Top, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_top_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Top, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_bottom_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Bottom, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_bottom_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Bottom, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_bottom_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Bottom, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_margin_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_margin_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_margin_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_margin_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_margin_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_margin_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_padding_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_padding_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_padding_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_padding_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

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
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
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
fn static_position_static_child_padding_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_padding_percent(root_child0_child0_child0, Edge::All, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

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
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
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
fn static_position_absolute_child_border_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_border_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_border_percentage() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 200.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_containing_block_padding_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-100.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_containing_block_padding_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_containing_block_padding_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Static);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_containing_block_content_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_relative_child_containing_block_content_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_child_containing_block_content_box() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0, 50.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_containing_block_padding_and_border() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::Top, 8.0);
    node_style_set_padding(root_child0, Edge::Right, 1.0);
    node_style_set_padding(root_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0, Edge::Top, 5.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 4.0);
    node_style_set_border(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 61.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(11.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(13.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(239.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(292.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(13.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-60.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(239.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 200.0);
    node_style_set_width(root_child0_child0, 200.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 63.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(1.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(279.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-2.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_no_position_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 200.0);
    node_style_set_width(root_child0_child0, 200.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 63.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(279.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_zero_for_inset_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 200.0);
    node_style_set_width(root_child0_child0, 200.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 63.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 0.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-1.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(279.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-265.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_start_inset_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 200.0);
    node_style_set_width(root_child0_child0, 200.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 63.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::Start, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(11.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(279.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-2.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_end_inset_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 200.0);
    node_style_set_width(root_child0_child0, 200.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0_child0_child0, 63.0);
    node_style_set_width_percent(root_child0_child0_child0, 41.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position(root_child0_child0_child0, Edge::End, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(270.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(513.0, node_layout_get_width(root));
    assert_float_eq(506.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0));
    assert_float_eq(500.0, node_layout_get_height(root_child0));

    assert_float_eq(279.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-261.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(306.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_row_reverse_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::RowReverse);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_height_percent(root_child0_child0_child0, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-128.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(133.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(133.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_column_reverse_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::ColumnReverse);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-82.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(-82.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_justify_flex_start_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_justify_content(root_child0_child0, Justify::FlexStart);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(111.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_justify_flex_start_position_set_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_justify_content(root_child0_child0, Justify::FlexStart);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 30.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(106.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(106.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_no_definite_size_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 23.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(133.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(133.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_both_insets_set_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_position_percent(root_child0_child0_child0, Edge::Left, 23.0);
    node_style_set_position(root_child0_child0_child0, Edge::Right, 13.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(69.0, node_layout_get_width(root));
    assert_float_eq(79.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child0));
    assert_float_eq(73.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-3.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_justify_center_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_justify_content(root_child0_child0, Justify::Center);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(85.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(111.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(85.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_justify_flex_end_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_justify_content(root_child0_child0, Justify::FlexEnd);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(111.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_align_flex_start_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_align_items(root_child0_child0, Align::FlexStart);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(111.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_align_center_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_align_items(root_child0_child0, Align::Center);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(65.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(39.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(75.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(75.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(65.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(39.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(75.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(75.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_align_flex_end_amalgamation() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_style_set_margin(root_child0, Edge::Right, 9.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 4.0);
    node_style_set_border(root_child0, Edge::Top, 6.0);
    node_style_set_border(root_child0, Edge::Right, 7.0);
    node_style_set_border(root_child0, Edge::Bottom, 8.0);
    node_style_set_border(root_child0, Edge::Left, 5.0);
    node_style_set_padding(root_child0, Edge::Top, 9.0);
    node_style_set_padding(root_child0, Edge::Right, 11.0);
    node_style_set_padding(root_child0, Edge::Bottom, 13.0);
    node_style_set_padding(root_child0, Edge::Left, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_style_set_margin(root_child0_child0, Edge::Top, 6.0);
    node_style_set_margin(root_child0_child0, Edge::Right, 3.0);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 9.0);
    node_style_set_margin(root_child0_child0, Edge::Left, 8.0);
    node_style_set_border(root_child0_child0, Edge::Top, 10.0);
    node_style_set_border(root_child0_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0_child0, Edge::Left, 8.0);
    node_style_set_padding(root_child0_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0_child0, Edge::Right, 9.0);
    node_style_set_padding(root_child0_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0_child0, Edge::Left, 1.0);
    node_style_set_align_items(root_child0_child0, Align::FlexEnd);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_style_set_width_percent(root_child0_child0_child0, 21.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 50.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child0_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child0_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child1, 10.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child0_child1_child0, 50.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child1_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child1_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0_child2, 10.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2, Edge::Left, 5.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child2_child0, 100.0);
    node_style_set_height(root_child0_child0_child2_child0, 50.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Top, 12.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Right, 4.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Bottom, 7.0);
    node_style_set_margin(root_child0_child0_child2_child0, Edge::Left, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Top, 1.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Right, 5.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Bottom, 9.0);
    node_style_set_border(root_child0_child0_child2_child0, Edge::Left, 2.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Top, 3.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Right, 8.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Bottom, 10.0);
    node_style_set_padding(root_child0_child0_child2_child0, Edge::Left, 5.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(111.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(131.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(16.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(215.0, node_layout_get_width(root));
    assert_float_eq(301.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(202.0, node_layout_get_width(root_child0));
    assert_float_eq(295.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(166.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(244.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -77.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(29.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(18.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(92.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(
        -97.0,
        node_layout_get_left(root_child0_child0_child2_child0),
    );
    assert_float_eq(16.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        50.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_static_root() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_height(root, 200.0);
    node_style_set_width(root, 100.0);
    node_style_set_position_type(root, PositionType::Static);
    node_style_set_padding(root, Edge::Top, 1.0);
    node_style_set_padding(root, Edge::Right, 11.0);
    node_style_set_padding(root, Edge::Bottom, 4.0);
    node_style_set_padding(root, Edge::Left, 6.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0, 50.0);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_border(root_child0, Edge::Top, 3.0);
    node_style_set_border(root_child0, Edge::Right, 2.0);
    node_style_set_border(root_child0, Edge::Bottom, 1.0);
    node_style_set_border(root_child0, Edge::Left, 4.0);
    node_style_set_padding(root_child0, Edge::Top, 7.0);
    node_style_set_padding(root_child0, Edge::Right, 5.0);
    node_style_set_padding(root_child0, Edge::Bottom, 4.0);
    node_style_set_padding(root_child0, Edge::Left, 3.0);
    node_style_set_margin(root_child0, Edge::Top, 11.0);
    node_style_set_margin(root_child0, Edge::Right, 15.0);
    node_style_set_margin(root_child0, Edge::Bottom, 1.0);
    node_style_set_margin(root_child0, Edge::Left, 12.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(18.0, node_layout_get_left(root_child0));
    assert_float_eq(12.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(24.0, node_layout_get_left(root_child0));
    assert_float_eq(12.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn static_position_absolute_child_multiple() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 400.0);
    node_style_set_padding(root_child0, Edge::All, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 100.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_style_set_position_type(root_child0_child0, PositionType::Static);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 50.0);
    node_style_set_width_percent(root_child0_child0_child0, 10.0);
    node_style_set_position_type(root_child0_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 100.0);
    node_style_set_width(root_child0_child1, 100.0);
    node_style_set_position_type(root_child0_child1, PositionType::Static);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 50.0);
    node_style_set_width_percent(root_child0_child1_child0, 50.0);
    node_style_set_position_type(root_child0_child1_child0, PositionType::Absolute);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child1, 50.0);
    node_style_set_width_percent(root_child0_child1_child1, 50.0);
    node_style_set_position_type(root_child0_child1_child1, PositionType::Absolute);
    node_insert_child(root_child0_child1, root_child0_child1_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_height(root_child0_child2, 50.0);
    node_style_set_width(root_child0_child2, 25.0);
    node_style_set_position_type(root_child0_child2, PositionType::Absolute);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(-100.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(-100.0, node_layout_get_left(root_child0_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1_child1));

    assert_float_eq(275.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}
