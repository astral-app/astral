use astral_yoga::*;

use crate::support::*;

#[test]
fn flex_basis_flex_grow_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(75.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(75.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_flex_grow_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 500.0);
    node_style_set_height(root_child1, 100.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(250.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(250.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(250.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(250.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(250.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_flex_grow_child_flex_shrink_other_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 500.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 500.0);
    node_style_set_height(root_child1, 100.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(250.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(250.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(250.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(250.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(250.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_flex_grow_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(75.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(25.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(75.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_flex_shrink_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_flex_shrink_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_to_zero() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 75.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(75.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_overrides_main_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 100.0);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_shrink_at_most() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 100.0);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_less_than_factor_one() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 0.2);
    node_style_set_flex_basis(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 0.2);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 0.4);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(132.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(132.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(224.0, node_layout_get_top(root_child2));
    assert_float_eq(200.0, node_layout_get_width(root_child2));
    assert_float_eq(184.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(132.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(132.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(92.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(224.0, node_layout_get_top(root_child2));
    assert_float_eq(200.0, node_layout_get_width(root_child2));
    assert_float_eq(184.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_in_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_overflow(root, Overflow::Scroll);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_gap(root_child0, Gutter::All, 16.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 300.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 500.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 300.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 100.0);
    node_style_set_height(root_child0_child1_child0, 10.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child2, 300.0);
    node_style_set_width(root_child0_child2, 200.0);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child3, 10.0);
    node_style_set_padding(root_child0_child3, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0_child3, Edge::Horizontal, 20.0);
    node_insert_child(root_child0, root_child0_child3, 3);

    let root_child0_child4 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child4, 300.0);
    node_style_set_max_width(root_child0_child4, 200.0);
    node_insert_child(root_child0, root_child0_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1204.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(316.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(632.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(948.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(1004.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(-804.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1204.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(904.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-200.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(500.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(588.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(272.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(216.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_of_flexible_item_in_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_overflow(root, Overflow::Scroll);

    let root_child0 = node_new_with_config(config);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child0, 300.0);
    node_style_set_flex_shrink(root_child0_child0_child0, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child1, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1_child0, 0.0);
    node_style_set_flex_shrink(root_child0_child1_child0, 1.0);
    node_style_set_min_width(root_child0_child1_child0, 0.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child0, 100.0);
    node_style_set_height(root_child0_child1_child0_child0, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child2, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child2_child0, 300.0);
    node_style_set_flex_grow(root_child0_child2_child0, 1.0);
    node_insert_child(root_child0_child2, root_child0_child2_child0, 0);

    let root_child0_child2_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child2_child0_child0, 100.0);
    node_style_set_height(root_child0_child2_child0_child0, 10.0);
    node_insert_child(
        root_child0_child2_child0,
        root_child0_child2_child0_child0,
        0,
    );

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child3, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child3, 3);

    let root_child0_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child3_child0, 20.0);
    node_style_set_flex_grow(root_child0_child3_child0, 1.0);
    node_insert_child(root_child0_child3, root_child0_child3_child0, 0);

    let root_child0_child3_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child3_child0_child0, 100.0);
    node_style_set_height(root_child0_child3_child0_child0, 10.0);
    node_insert_child(
        root_child0_child3_child0,
        root_child0_child3_child0_child0,
        0,
    );

    let root_child0_child4 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child4, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child4, 4);

    let root_child0_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child4_child0, 50.0);
    node_insert_child(root_child0_child4, root_child0_child4_child0, 0);

    let root_child0_child4_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child4_child0_child0, 120.0);
    node_style_set_height(root_child0_child4_child0_child0, 10.0);
    node_insert_child(
        root_child0_child4_child0,
        root_child0_child4_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child2_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child3_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0_child0));
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child4_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child4_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(300.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(
        -100.0,
        node_layout_get_left(root_child0_child1_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0));
    assert_float_eq(300.0, node_layout_get_width(root_child0_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2_child0));

    assert_float_eq(
        200.0,
        node_layout_get_left(root_child0_child2_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child2_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child2_child0_child0),
    );

    assert_float_eq(200.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child3_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child3_child0_child0),
    );

    assert_float_eq(180.0, node_layout_get_left(root_child0_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child4));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child4_child0_child0));
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child4_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child4_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_in_column_measured_then_stretched() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 50.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_height(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 50.0);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child1_child0, 50.0);
    node_style_set_min_height(root_child1_child0, 0.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0_child0, 20.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 200.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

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
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(200.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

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
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(200.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_percent_in_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 50.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1_child0, FlexDirection::Row);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child1_child0_child0, 50.0);
    node_style_set_flex_grow(root_child1_child0_child0, 1.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0_child0, 10.0);
    node_insert_child(
        root_child1_child0_child0,
        root_child1_child0_child0_child0,
        0,
    );

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2, 50.0);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2_child0, FlexDirection::Row);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child2_child0_child0, 50.0);
    node_style_set_flex_grow(root_child2_child0_child0, 1.0);
    node_insert_child(root_child2_child0, root_child2_child0_child0, 0);

    let root_child2_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0_child0_child0, 10.0);
    node_style_set_height(root_child2_child0_child0_child0, 10.0);
    node_insert_child(
        root_child2_child0_child0,
        root_child2_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child2_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(140.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child2_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_percent_in_content_sized_column() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_max_width(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child1_child0, 50.0);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child2_child0, 50.0);
    node_style_set_flex_grow(root_child2_child0, 1.0);
    node_style_set_width(root_child2_child0, 30.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0_child0, 10.0);
    node_style_set_height(root_child2_child0_child0, 10.0);
    node_insert_child(root_child2_child0, root_child2_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(180.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_percent_in_row_with_known_width() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1_child0, FlexDirection::Row);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child1_child0_child0, 50.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0_child0, 10.0);
    node_insert_child(
        root_child1_child0_child0,
        root_child1_child0_child0_child0,
        0,
    );

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 100.0);
    node_insert_child(root_child1, root_child1_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(100.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_percent_in_grown_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_in_content_sized_column() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 300.0);
    node_style_set_overflow(root, Overflow::Scroll);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 50.0);
    node_style_set_min_height(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 120.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 50.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 20.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_from_flex_base_size() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_min_height(root_child0_child0, 50.0);
    node_style_set_max_height(root_child0_child0, 120.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_style_set_flex_basis(root_child1_child0, 0.0);
    node_style_set_min_height(root_child1_child0, 150.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1_child1, 1.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2_child0, 1.0);
    node_style_set_height(root_child2_child0, 300.0);
    node_style_set_max_height(root_child2_child0, 100.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2_child1, 1.0);
    node_insert_child(root_child2, root_child2_child1, 1);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 0.0);
    node_style_set_min_height(root_child3_child0, 50.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child3_child1, 1.0);
    node_style_set_flex_basis(root_child3_child1, 0.0);
    node_insert_child(root_child3, root_child3_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(150.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(200.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(150.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(200.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child3_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(150.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(200.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(200.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child3_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_with_minimum_beside_maximum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_height(root, 50.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_min_width(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_max_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_with_cancelling_violations() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 10.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_min_width(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_max_width(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_with_cancelling_violations() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 10.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_width(root_child0, 100.0);
    node_style_set_max_width(root_child0, 40.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_width(root_child1, 100.0);
    node_style_set_min_width(root_child1, 60.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_with_maximum_beside_minimum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 50.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_width(root_child0, 200.0);
    node_style_set_max_width(root_child0, 60.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_width(root_child1, 100.0);
    node_style_set_min_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_from_flex_base_size() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_width(root_child0_child0, 150.0);
    node_style_set_max_width(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_width(root_child0_child1, 150.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child1_child0, 1.0);
    node_style_set_width(root_child1_child0, 50.0);
    node_style_set_min_width(root_child1_child0, 180.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child1_child1, 1.0);
    node_style_set_width(root_child1_child1, 100.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child2_child0, 1.0);
    node_style_set_width(root_child2_child0, 150.0);
    node_style_set_max_width(root_child2_child0, 100.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_width(root_child2_child1, 150.0);
    node_insert_child(root_child2, root_child2_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(180.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(200.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child2_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(200.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(150.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child2_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_grow_beside_item_frozen_at_maximum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 10.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 150.0);
    node_style_set_max_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_min_width(root_child1, 110.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis(root_child2, 0.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(160.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_shrink_beside_item_frozen_at_minimum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 10.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_min_width(root_child0, 120.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis(root_child1, 100.0);
    node_style_set_max_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(150.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_percent_below_item_of_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_overflow(root, Overflow::Scroll);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 50.0);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0_child0_child0, 50.0);
    node_style_set_flex_grow(root_child0_child0_child0_child0, 1.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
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
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(350.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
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
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_item_in_baseline_row_of_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_overflow(root, Overflow::Scroll);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0_child0, Align::Baseline);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child0, 100.0);
    node_style_set_height(root_child0_child0_child0, 20.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0_child0_child0, 1.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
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
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(300.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        100.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_items_beside_baseline_item_in_content_sized_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 800.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_overflow(root_child0, Overflow::Scroll);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_align_self(root_child0_child0_child0, Align::Baseline);
    node_style_set_width(root_child0_child0_child0, 120.0);
    node_style_set_height(root_child0_child0_child0, 20.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child1, 160.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child1_child0, 100.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child1_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child1_child1, 20.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child1,
        1,
    );

    let root_child0_child0_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child2, 160.0);
    node_insert_child(root_child0_child0, root_child0_child0_child2, 2);

    let root_child0_child0_child2_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child2_child0, 100.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child0,
        0,
    );

    let root_child0_child0_child2_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child2_child1, 20.0);
    node_insert_child(
        root_child0_child0_child2,
        root_child0_child0_child2_child1,
        1,
    );

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(800.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(440.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child1_child1));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child1_child1),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child1_child1),
    );

    assert_float_eq(280.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child2_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child2_child1));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child2_child1),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child2_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(120.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(800.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0));

    assert_float_eq(-40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(440.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(320.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(160.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child1_child1));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child1_child1),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child1_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0_child2));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child2_child0));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child2_child0),
    );
    assert_float_eq(
        100.0,
        node_layout_get_height(root_child0_child0_child2_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child2_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child0_child0_child2_child1));
    assert_float_eq(
        160.0,
        node_layout_get_width(root_child0_child0_child2_child1),
    );
    assert_float_eq(
        20.0,
        node_layout_get_height(root_child0_child0_child2_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(120.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_fit_content_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 60.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 50.0);
    node_style_set_flex_shrink(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0, 0.0);
    node_style_set_flex_grow(root_child2_child0, 1.0);
    node_style_set_min_width(root_child2_child0, 0.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0_child0, 60.0);
    node_style_set_height(root_child2_child0_child0, 10.0);
    node_insert_child(root_child2_child0, root_child2_child0_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child1, 0.0);
    node_style_set_flex_grow(root_child2_child1, 1.0);
    node_style_set_min_width(root_child2_child1, 0.0);
    node_insert_child(root_child2, root_child2_child1, 1);

    let root_child2_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child1_child0, 20.0);
    node_style_set_height(root_child2_child1_child0, 10.0);
    node_insert_child(root_child2_child1, root_child2_child1_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_flex_direction(root_child3, FlexDirection::Row);
    node_style_set_max_width(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 80.0);
    node_style_set_flex_shrink(root_child3_child0, 1.0);
    node_style_set_min_width(root_child3_child0, 0.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child3_child0_child0, 30.0);
    node_style_set_height(root_child3_child0_child0, 10.0);
    node_insert_child(root_child3_child0, root_child3_child0_child0, 0);

    let root_child3_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child1, 0.0);
    node_style_set_flex_grow(root_child3_child1, 1.0);
    node_style_set_min_width(root_child3_child1, 0.0);
    node_insert_child(root_child3, root_child3_child1, 1);

    let root_child3_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child3_child1_child0, 90.0);
    node_style_set_height(root_child3_child1_child0, 10.0);
    node_insert_child(root_child3_child1, root_child3_child1_child0, 0);

    let root_child4 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4, FlexDirection::Row);
    node_style_set_gap(root_child4, Gutter::All, 5.0);
    node_style_set_padding(root_child4, Edge::Vertical, 0.0);
    node_style_set_padding(root_child4, Edge::Horizontal, 10.0);
    node_insert_child(root, root_child4, 4);

    let root_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child0, 30.0);
    node_insert_child(root_child4, root_child4_child0, 0);

    let root_child4_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child1, 0.0);
    node_style_set_flex_grow(root_child4_child1, 1.0);
    node_style_set_margin(root_child4_child1, Edge::Left, 5.0);
    node_insert_child(root_child4, root_child4_child1, 1);

    let root_child4_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child1_child0, 40.0);
    node_style_set_height(root_child4_child1_child0, 10.0);
    node_insert_child(root_child4_child1, root_child4_child1_child0, 0);

    let root_child4_child2 = node_new_with_config(config);
    node_style_set_width(root_child4_child2, 20.0);
    node_insert_child(root_child4, root_child4_child2, 2);

    let root_child5 = node_new_with_config(config);
    node_style_set_flex_direction(root_child5, FlexDirection::Row);
    node_insert_child(root, root_child5, 5);

    let root_child5_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child5_child0, 0.0);
    node_style_set_flex_grow(root_child5_child0, 1.0);
    node_style_set_width(root_child5_child0, 30.0);
    node_insert_child(root_child5, root_child5_child0, 0);

    let root_child5_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child5_child0_child0, 10.0);
    node_style_set_height(root_child5_child0_child0, 10.0);
    node_insert_child(root_child5_child0, root_child5_child0_child0, 0);

    let root_child6 = node_new_with_config(config);
    node_style_set_flex_direction(root_child6, FlexDirection::Row);
    node_style_set_min_width(root_child6, 70.0);
    node_insert_child(root, root_child6, 6);

    let root_child6_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child6_child0, 0.0);
    node_style_set_flex_grow(root_child6_child0, 1.0);
    node_style_set_min_width(root_child6_child0, 0.0);
    node_style_set_width_percent(root_child6_child0, 50.0);
    node_insert_child(root_child6, root_child6_child0, 0);

    let root_child6_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child6_child0_child0, 20.0);
    node_style_set_height(root_child6_child0_child0, 10.0);
    node_insert_child(root_child6_child0, root_child6_child0_child0, 0);

    let root_child6_child1 = node_new_with_config(config);
    node_style_set_width(root_child6_child1, 20.0);
    node_style_set_height(root_child6_child1, 10.0);
    node_insert_child(root_child6, root_child6_child1, 1);

    let root_child7 = node_new_with_config(config);
    node_style_set_width(root_child7, 100.0);
    node_style_set_align_items(root_child7, Align::FlexStart);
    node_insert_child(root, root_child7, 7);

    let root_child7_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child7_child0, FlexDirection::Row);
    node_insert_child(root_child7, root_child7_child0, 0);

    let root_child7_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child7_child0_child0, 40.0);
    node_style_set_flex_grow(root_child7_child0_child0, 1.0);
    node_style_set_width(root_child7_child0_child0, 60.0);
    node_style_set_min_width(root_child7_child0_child0, 50.0);
    node_style_set_max_width(root_child7_child0_child0, 20.0);
    node_insert_child(root_child7_child0, root_child7_child0_child0, 0);

    let root_child7_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child7_child0_child0_child0, 60.0);
    node_style_set_height(root_child7_child0_child0_child0, 10.0);
    node_insert_child(
        root_child7_child0_child0,
        root_child7_child0_child0_child0,
        0,
    );

    let root_child7_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child7_child0_child1, 40.0);
    node_style_set_flex_grow(root_child7_child0_child1, 1.0);
    node_style_set_min_width(root_child7_child0_child1, 0.0);
    node_style_set_max_width(root_child7_child0_child1, 30.0);
    node_insert_child(root_child7_child0, root_child7_child0_child1, 1);

    let root_child7_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child7_child0_child1_child0, 60.0);
    node_style_set_height(root_child7_child0_child1_child0, 10.0);
    node_insert_child(
        root_child7_child0_child1,
        root_child7_child0_child1_child0,
        0,
    );

    let root_child8 = node_new_with_config(config);
    node_style_set_width(root_child8, 60.0);
    node_style_set_align_items(root_child8, Align::FlexStart);
    node_insert_child(root, root_child8, 8);

    let root_child8_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child8_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child8_child0, Wrap::Wrap);
    node_insert_child(root_child8, root_child8_child0, 0);

    let root_child8_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child8_child0_child0, 10.0);
    node_style_set_flex_grow(root_child8_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child8_child0_child0, 1.0);
    node_style_set_min_width(root_child8_child0_child0, 0.0);
    node_insert_child(root_child8_child0, root_child8_child0_child0, 0);

    let root_child8_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child8_child0_child0_child0, 40.0);
    node_style_set_height(root_child8_child0_child0_child0, 10.0);
    node_insert_child(
        root_child8_child0_child0,
        root_child8_child0_child0_child0,
        0,
    );

    let root_child8_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child8_child0_child1, 20.0);
    node_style_set_flex_grow(root_child8_child0_child1, 1.0);
    node_style_set_min_width(root_child8_child0_child1, 50.0);
    node_style_set_max_width(root_child8_child0_child1, 20.0);
    node_insert_child(root_child8_child0, root_child8_child0_child1, 1);

    let root_child8_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child8_child0_child1_child0, 90.0);
    node_style_set_height(root_child8_child0_child1_child0, 10.0);
    node_insert_child(
        root_child8_child0_child1,
        root_child8_child0_child1_child0,
        0,
    );

    let root_child9 = node_new_with_config(config);
    node_style_set_width(root_child9, 60.0);
    node_style_set_align_items(root_child9, Align::FlexStart);
    node_insert_child(root, root_child9, 9);

    let root_child9_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child9_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child9_child0, Wrap::Wrap);
    node_style_set_overflow(root_child9_child0, Overflow::Scroll);
    node_insert_child(root_child9, root_child9_child0, 0);

    let root_child9_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child9_child0_child0, 10.0);
    node_style_set_flex_grow(root_child9_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child9_child0_child0, 1.0);
    node_style_set_min_width(root_child9_child0_child0, 0.0);
    node_insert_child(root_child9_child0, root_child9_child0_child0, 0);

    let root_child9_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child9_child0_child0_child0, 40.0);
    node_style_set_height(root_child9_child0_child0_child0, 10.0);
    node_insert_child(
        root_child9_child0_child0,
        root_child9_child0_child0_child0,
        0,
    );

    let root_child9_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child9_child0_child1, 20.0);
    node_style_set_flex_grow(root_child9_child0_child1, 1.0);
    node_style_set_min_width(root_child9_child0_child1, 50.0);
    node_style_set_max_width(root_child9_child0_child1, 20.0);
    node_insert_child(root_child9_child0, root_child9_child0_child1, 1);

    let root_child9_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child9_child0_child1_child0, 90.0);
    node_style_set_height(root_child9_child0_child1_child0, 10.0);
    node_insert_child(
        root_child9_child0_child1,
        root_child9_child0_child1_child0,
        0,
    );

    let root_child10 = node_new_with_config(config);
    node_style_set_flex_direction(root_child10, FlexDirection::Row);
    node_insert_child(root, root_child10, 10);

    let root_child10_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child10_child0, 40.0);
    node_style_set_flex_shrink(root_child10_child0, 1.0);
    node_style_set_width(root_child10_child0, 20.0);
    node_style_set_min_width(root_child10_child0, 50.0);
    node_style_set_max_width(root_child10_child0, 20.0);
    node_insert_child(root_child10, root_child10_child0, 0);

    let root_child10_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child10_child0_child0, 30.0);
    node_style_set_height(root_child10_child0_child0, 10.0);
    node_insert_child(root_child10_child0, root_child10_child0_child0, 0);

    let root_child10_child1 = node_new_with_config(config);
    node_style_set_width(root_child10_child1, 10.0);
    node_style_set_height(root_child10_child1, 10.0);
    node_insert_child(root_child10, root_child10_child1, 1);

    let root_child11 = node_new_with_config(config);
    node_style_set_width(root_child11, 100.0);
    node_style_set_align_items(root_child11, Align::FlexStart);
    node_insert_child(root, root_child11, 11);

    let root_child11_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child11_child0, FlexDirection::Row);
    node_insert_child(root_child11, root_child11_child0, 0);

    let root_child11_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child11_child0_child0, 80.0);
    node_style_set_width(root_child11_child0_child0, 60.0);
    node_style_set_max_width(root_child11_child0_child0, 40.0);
    node_style_set_min_width(root_child11_child0_child0, 0.0);
    node_style_set_flex_grow(root_child11_child0_child0, 0.5);
    node_style_set_flex_shrink(root_child11_child0_child0, 1.0);
    node_style_set_height(root_child11_child0_child0, 10.0);
    node_insert_child(root_child11_child0, root_child11_child0_child0, 0);

    let root_child11_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child11_child0_child1, 30.0);
    node_style_set_height(root_child11_child0_child1, 10.0);
    node_insert_child(root_child11_child0, root_child11_child0_child1, 1);

    let root_child11_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child11_child1, FlexDirection::Row);
    node_style_set_padding(root_child11_child1, Edge::Left, 10.0);
    node_insert_child(root_child11, root_child11_child1, 1);

    let root_child11_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child11_child1_child0, 0.0);
    node_style_set_flex_grow(root_child11_child1_child0, 1.0);
    node_style_set_min_width(root_child11_child1_child0, 0.0);
    node_style_set_width(root_child11_child1_child0, 50.0);
    node_style_set_max_width_percent(root_child11_child1_child0, 50.0);
    node_style_set_height(root_child11_child1_child0, 10.0);
    node_insert_child(root_child11_child1, root_child11_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child3_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(125.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(10.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(95.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(50.0, node_layout_get_top(root_child5));
    assert_float_eq(30.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child6));
    assert_float_eq(60.0, node_layout_get_top(root_child6));
    assert_float_eq(70.0, node_layout_get_width(root_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child6));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child6_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child7));
    assert_float_eq(70.0, node_layout_get_top(root_child7));
    assert_float_eq(100.0, node_layout_get_width(root_child7));
    assert_float_eq(10.0, node_layout_get_height(root_child7));

    assert_float_eq(0.0, node_layout_get_left(root_child7_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child7_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child7_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child7_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child7_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child0_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child7_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child7_child0_child0_child0),
    );

    assert_float_eq(50.0, node_layout_get_left(root_child7_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child7_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child7_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child1_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child7_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child7_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child8));
    assert_float_eq(80.0, node_layout_get_top(root_child8));
    assert_float_eq(60.0, node_layout_get_width(root_child8));
    assert_float_eq(10.0, node_layout_get_height(root_child8));

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child8_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child8_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child0_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child8_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child8_child0_child0_child0),
    );

    assert_float_eq(10.0, node_layout_get_left(root_child8_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child8_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child8_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child8_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child9));
    assert_float_eq(90.0, node_layout_get_top(root_child9));
    assert_float_eq(60.0, node_layout_get_width(root_child9));
    assert_float_eq(10.0, node_layout_get_height(root_child9));

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child9_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child9_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child0_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child9_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child9_child0_child0_child0),
    );

    assert_float_eq(10.0, node_layout_get_left(root_child9_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child9_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child9_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child9_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child10));
    assert_float_eq(100.0, node_layout_get_top(root_child10));
    assert_float_eq(60.0, node_layout_get_width(root_child10));
    assert_float_eq(10.0, node_layout_get_height(root_child10));

    assert_float_eq(0.0, node_layout_get_left(root_child10_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child10_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child10_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child10_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child10_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child10_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child11));
    assert_float_eq(110.0, node_layout_get_top(root_child11));
    assert_float_eq(100.0, node_layout_get_width(root_child11));
    assert_float_eq(20.0, node_layout_get_height(root_child11));

    assert_float_eq(0.0, node_layout_get_left(root_child11_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child11_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child11_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child11_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child11_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child11_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child11_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child11_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child11_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child11_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child11_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(140.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(190.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(20.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(-70.0, node_layout_get_left(root_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child3_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(125.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(85.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(170.0, node_layout_get_left(root_child5));
    assert_float_eq(50.0, node_layout_get_top(root_child5));
    assert_float_eq(30.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(130.0, node_layout_get_left(root_child6));
    assert_float_eq(60.0, node_layout_get_top(root_child6));
    assert_float_eq(70.0, node_layout_get_width(root_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child6));

    assert_float_eq(20.0, node_layout_get_left(root_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child6_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child7));
    assert_float_eq(70.0, node_layout_get_top(root_child7));
    assert_float_eq(100.0, node_layout_get_width(root_child7));
    assert_float_eq(10.0, node_layout_get_height(root_child7));

    assert_float_eq(20.0, node_layout_get_left(root_child7_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child7_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child7_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child7_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0_child0));

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child7_child0_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child0_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child7_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child7_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child7_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child7_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child7_child0_child1));

    assert_float_eq(
        -30.0,
        node_layout_get_left(root_child7_child0_child1_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child7_child0_child1_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child7_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child7_child0_child1_child0),
    );

    assert_float_eq(140.0, node_layout_get_left(root_child8));
    assert_float_eq(80.0, node_layout_get_top(root_child8));
    assert_float_eq(60.0, node_layout_get_width(root_child8));
    assert_float_eq(10.0, node_layout_get_height(root_child8));

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child8_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child8_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child8_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0_child0));

    assert_float_eq(
        -30.0,
        node_layout_get_left(root_child8_child0_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child0_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child8_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child8_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child8_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child8_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child8_child0_child1));

    assert_float_eq(
        -40.0,
        node_layout_get_left(root_child8_child0_child1_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child8_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child8_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child8_child0_child1_child0),
    );

    assert_float_eq(140.0, node_layout_get_left(root_child9));
    assert_float_eq(90.0, node_layout_get_top(root_child9));
    assert_float_eq(60.0, node_layout_get_width(root_child9));
    assert_float_eq(10.0, node_layout_get_height(root_child9));

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child9_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child9_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child9_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0_child0));

    assert_float_eq(
        -30.0,
        node_layout_get_left(root_child9_child0_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child0_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child9_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child9_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child9_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child9_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child9_child0_child1));

    assert_float_eq(
        -40.0,
        node_layout_get_left(root_child9_child0_child1_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child9_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child9_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child9_child0_child1_child0),
    );

    assert_float_eq(140.0, node_layout_get_left(root_child10));
    assert_float_eq(100.0, node_layout_get_top(root_child10));
    assert_float_eq(60.0, node_layout_get_width(root_child10));
    assert_float_eq(10.0, node_layout_get_height(root_child10));

    assert_float_eq(10.0, node_layout_get_left(root_child10_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child10_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child10_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child10_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child10_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child10_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child10_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child10_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child11));
    assert_float_eq(110.0, node_layout_get_top(root_child11));
    assert_float_eq(100.0, node_layout_get_width(root_child11));
    assert_float_eq(20.0, node_layout_get_height(root_child11));

    assert_float_eq(30.0, node_layout_get_left(root_child11_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child11_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child11_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child11_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child11_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child11_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child0_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child11_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child11_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child11_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child1));

    assert_float_eq(35.0, node_layout_get_left(root_child11_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child11_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child11_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child11_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_content_sized_row_item() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 60.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 80.0);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1_child0, FlexDirection::Row);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0_child0, 50.0);
    node_style_set_flex_shrink(root_child1_child0_child0, 1.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0_child0, 10.0);
    node_insert_child(
        root_child1_child0_child0,
        root_child1_child0_child0_child0,
        0,
    );

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0, 0.0);
    node_style_set_flex_grow(root_child2_child0, 1.0);
    node_style_set_flex_direction(root_child2_child0, FlexDirection::Row);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2_child0_child0, FlexDirection::Row);
    node_insert_child(root_child2_child0, root_child2_child0_child0, 0);

    let root_child2_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0_child0_child0, 40.0);
    node_style_set_flex_shrink(root_child2_child0_child0_child0, 1.0);
    node_insert_child(
        root_child2_child0_child0,
        root_child2_child0_child0_child0,
        0,
    );

    let root_child2_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0_child0_child0_child0, 15.0);
    node_style_set_height(root_child2_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child2_child0_child0_child0,
        root_child2_child0_child0_child0_child0,
        0,
    );

    let root_child3 = node_new_with_config(config);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 50.0);
    node_style_set_flex_shrink(root_child3_child0, 1.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child3_child0_child0, 10.0);
    node_style_set_height(root_child3_child0_child0, 16.0);
    node_insert_child(root_child3_child0, root_child3_child0_child0, 0);

    let root_child4 = node_new_with_config(config);
    node_insert_child(root, root_child4, 4);

    let root_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child0, 0.0);
    node_style_set_flex_grow(root_child4_child0, 1.0);
    node_style_set_min_height(root_child4_child0, 0.0);
    node_insert_child(root_child4, root_child4_child0, 0);

    let root_child4_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child0_child0, 10.0);
    node_style_set_height(root_child4_child0_child0, 16.0);
    node_insert_child(root_child4_child0, root_child4_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(140.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(15.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0_child0));
    assert_float_eq(
        15.0,
        node_layout_get_width(root_child2_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        15.0,
        node_layout_get_width(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0_child0),
    );

    assert_float_eq(155.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(10.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(165.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(10.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child4_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(340.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(260.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(245.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(15.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0_child0));
    assert_float_eq(
        15.0,
        node_layout_get_width(root_child2_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        15.0,
        node_layout_get_width(root_child2_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child2_child0_child0_child0_child0),
    );

    assert_float_eq(235.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(10.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(225.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(10.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child4_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_row_wider_than_its_space() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child0, 80.0);
    node_style_set_flex_shrink(root_child0_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0_child0, 0.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child1, 80.0);
    node_style_set_flex_shrink(root_child0_child0_child1, 1.0);
    node_style_set_min_width(root_child0_child0_child1, 0.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1_child0, 90.0);
    node_style_set_height(root_child0_child0_child1_child0, 10.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_align_self(root_child1, Align::FlexStart);
    node_style_set_overflow(root_child1, Overflow::Scroll);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 80.0);
    node_style_set_flex_shrink(root_child1_child0, 1.0);
    node_style_set_min_width(root_child1_child0, 0.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0, 30.0);
    node_style_set_height(root_child1_child0_child0, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child1, 80.0);
    node_style_set_flex_shrink(root_child1_child1, 1.0);
    node_style_set_min_width(root_child1_child1, 0.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child1_child0, 90.0);
    node_style_set_height(root_child1_child1_child0, 10.0);
    node_insert_child(root_child1_child1, root_child1_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(110.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(55.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(55.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child1_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(110.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(55.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        -35.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(-10.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(55.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(-35.0, node_layout_get_left(root_child1_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child1_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_max_content_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_min_width(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 60.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_min_width(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 20.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_max_content_row_with_stretch_flex_basis() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);
    config_set_errata(config, Errata::STRETCH_FLEX_BASIS);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_min_width(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 60.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_min_width(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 20.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_row_in_wrapping_column() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 60.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 0.0);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 20.0);
    node_style_set_height(root_child0_child1_child0, 10.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(120.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_row_shrunk_to_its_space() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child0_child0, Wrap::Wrap);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child1, 30.0);
    node_style_set_height(root_child0_child0_child0_child1, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child1,
        1,
    );

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 80.0);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child1_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child1_child0, Wrap::Wrap);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child0, 30.0);
    node_style_set_height(root_child0_child1_child0_child0, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child1_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child1, 30.0);
    node_style_set_height(root_child0_child1_child0_child1, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child1,
        1,
    );

    let root_child0_child1_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child2, 30.0);
    node_style_set_height(root_child0_child1_child0_child2, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child2,
        2,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(30.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child0_child0_child0_child1),
    );
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_row_no_narrower_than_inflexible_item() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 40.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 150.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 20.0);
    node_style_set_height(root_child0_child1_child0, 10.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_align_items(root_child1, Align::FlexStart);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1_child0, FlexDirection::Row);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0_child0, 10.0);
    node_style_set_flex_shrink(root_child1_child0_child0, 1.0);
    node_style_set_min_width(root_child1_child0_child0, 20.0);
    node_style_set_width(root_child1_child0_child0, 60.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0_child0, 20.0);
    node_style_set_height(root_child1_child0_child0_child0, 10.0);
    node_insert_child(
        root_child1_child0_child0,
        root_child1_child0_child0_child0,
        0,
    );

    let root_child1_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child1, 100.0);
    node_style_set_height(root_child1_child0_child1, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0, 150.0);
    node_style_set_height(root_child2_child0, 10.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child1, 40.0);
    node_style_set_flex_shrink(root_child2_child1, 1.0);
    node_style_set_min_width(root_child2_child1, 20.0);
    node_insert_child(root_child2, root_child2_child1, 1);

    let root_child2_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child1_child0, 10.0);
    node_style_set_height(root_child2_child1_child0, 10.0);
    node_insert_child(root_child2_child1, root_child2_child1_child0, 0);

    let root_child3 = node_new_with_config(config);
    node_style_set_flex_direction(root_child3, FlexDirection::Row);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 150.0);
    node_style_set_height(root_child3_child0, 10.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child1, 40.0);
    node_style_set_flex_shrink(root_child3_child1, 1.0);
    node_style_set_min_width(root_child3_child1, 0.0);
    node_insert_child(root_child3, root_child3_child1, 1);

    let root_child3_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child3_child1_child0, 25.0);
    node_style_set_height(root_child3_child1_child0, 10.0);
    node_insert_child(root_child3_child1, root_child3_child1_child0, 0);

    let root_child4 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4, FlexDirection::Row);
    node_style_set_gap(root_child4, Gutter::All, 5.0);
    node_insert_child(root, root_child4, 4);

    let root_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child0, 150.0);
    node_style_set_height(root_child4_child0, 10.0);
    node_insert_child(root_child4, root_child4_child0, 0);

    let root_child4_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child1, 10.0);
    node_style_set_flex_shrink(root_child4_child1, 1.0);
    node_style_set_min_width(root_child4_child1, 20.0);
    node_style_set_margin(root_child4_child1, Edge::Left, 5.0);
    node_insert_child(root_child4, root_child4_child1, 1);

    let root_child4_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child1_child0, 30.0);
    node_style_set_height(root_child4_child1_child0, 10.0);
    node_insert_child(root_child4_child1, root_child4_child1_child0, 0);

    let root_child4_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child2, 0.0);
    node_style_set_flex_grow(root_child4_child2, 1.0);
    node_style_set_min_width(root_child4_child2, 0.0);
    node_insert_child(root_child4, root_child4_child2, 2);

    let root_child4_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child2_child0, 5.0);
    node_style_set_height(root_child4_child2_child0, 10.0);
    node_insert_child(root_child4_child2, root_child4_child2_child0, 0);

    let root_child5 = node_new_with_config(config);
    node_style_set_flex_direction(root_child5, FlexDirection::Row);
    node_style_set_overflow(root_child5, Overflow::Scroll);
    node_insert_child(root, root_child5, 5);

    let root_child5_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child5_child0, 80.0);
    node_style_set_flex_shrink(root_child5_child0, 1.0);
    node_style_set_min_width(root_child5_child0, 0.0);
    node_insert_child(root_child5, root_child5_child0, 0);

    let root_child5_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child5_child0_child0, 30.0);
    node_style_set_height(root_child5_child0_child0, 10.0);
    node_insert_child(root_child5_child0, root_child5_child0_child0, 0);

    let root_child5_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child5_child1, 80.0);
    node_style_set_flex_shrink(root_child5_child1, 1.0);
    node_style_set_min_width(root_child5_child1, 0.0);
    node_insert_child(root_child5, root_child5_child1, 1);

    let root_child5_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child5_child1_child0, 90.0);
    node_style_set_height(root_child5_child1_child0, 10.0);
    node_insert_child(root_child5_child1, root_child5_child1_child0, 0);

    let root_child6 = node_new_with_config(config);
    node_style_set_width(root_child6, 200.0);
    node_style_set_align_items(root_child6, Align::FlexStart);
    node_insert_child(root, root_child6, 6);

    let root_child6_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child6_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child6_child0, Wrap::Wrap);
    node_style_set_max_width(root_child6_child0, 100.0);
    node_insert_child(root_child6, root_child6_child0, 0);

    let root_child6_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child6_child0_child0, 55.0);
    node_style_set_min_width_percent(root_child6_child0_child0, 50.0);
    node_style_set_height(root_child6_child0_child0, 10.0);
    node_insert_child(root_child6_child0, root_child6_child0_child0, 0);

    let root_child6_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child6_child0_child1, 10.0);
    node_style_set_flex_grow(root_child6_child0_child1, 1.0);
    node_style_set_min_width(root_child6_child0_child1, 0.0);
    node_insert_child(root_child6_child0, root_child6_child0_child1, 1);

    let root_child6_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child6_child0_child1_child0, 20.0);
    node_style_set_height(root_child6_child0_child1_child0, 10.0);
    node_insert_child(
        root_child6_child0_child1,
        root_child6_child0_child1_child0,
        0,
    );

    let root_child6_child0_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child6_child0_child2, 20.0);
    node_style_set_flex_shrink(root_child6_child0_child2, 1.0);
    node_style_set_min_width(root_child6_child0_child2, 0.0);
    node_insert_child(root_child6_child0, root_child6_child0_child2, 2);

    let root_child6_child0_child2_child0 = node_new_with_config(config);
    node_style_set_width(root_child6_child0_child2_child0, 10.0);
    node_style_set_height(root_child6_child0_child2_child0, 10.0);
    node_insert_child(
        root_child6_child0_child2,
        root_child6_child0_child2_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(190.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        20.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(170.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(175.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child3_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(190.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(160.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(185.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(5.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0));
    assert_float_eq(5.0, node_layout_get_width(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(50.0, node_layout_get_top(root_child5));
    assert_float_eq(110.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(55.0, node_layout_get_left(root_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child5_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child6));
    assert_float_eq(60.0, node_layout_get_top(root_child6));
    assert_float_eq(200.0, node_layout_get_width(root_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child6));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child6_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child0));

    assert_float_eq(55.0, node_layout_get_left(root_child6_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child6_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child1_child0));
    assert_float_eq(
        20.0,
        node_layout_get_width(root_child6_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child6_child0_child1_child0),
    );

    assert_float_eq(65.0, node_layout_get_left(root_child6_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child2_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child6_child0_child2_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child6_child0_child2_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(70.0, node_layout_get_height(root));

    assert_float_eq(-90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(190.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(130.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(-70.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        20.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child1));

    assert_float_eq(-70.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(170.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(20.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1_child0));

    assert_float_eq(-75.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(175.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(25.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child3_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1_child0));

    assert_float_eq(-90.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(190.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(-10.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(5.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0));
    assert_float_eq(5.0, node_layout_get_width(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child5));
    assert_float_eq(50.0, node_layout_get_top(root_child5));
    assert_float_eq(110.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(55.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1));

    assert_float_eq(-35.0, node_layout_get_left(root_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child5_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1_child0));

    assert_float_eq(-100.0, node_layout_get_left(root_child6));
    assert_float_eq(60.0, node_layout_get_top(root_child6));
    assert_float_eq(200.0, node_layout_get_width(root_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child6));

    assert_float_eq(115.0, node_layout_get_left(root_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child6_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child6_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child6_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child6_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child1));

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child6_child0_child1_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child1_child0));
    assert_float_eq(
        20.0,
        node_layout_get_width(root_child6_child0_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child6_child0_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child6_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child6_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child6_child0_child2));

    assert_float_eq(10.0, node_layout_get_left(root_child6_child0_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child6_child0_child2_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child6_child0_child2_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child6_child0_child2_child0),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_growing_scroll_row() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_overflow(root_child0, Overflow::Scroll);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child0_child0, Wrap::Wrap);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child1, 30.0);
    node_style_set_height(root_child0_child0_child0_child1, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child1,
        1,
    );

    let root_child0_child0_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child2, 30.0);
    node_style_set_height(root_child0_child0_child0_child2, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child2,
        2,
    );

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 0.0);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child1_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child1_child0, Wrap::Wrap);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child0, 30.0);
    node_style_set_height(root_child0_child1_child0_child0, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child1_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child1, 30.0);
    node_style_set_height(root_child0_child1_child0_child1, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child1,
        1,
    );

    let root_child0_child1_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child2, 30.0);
    node_style_set_height(root_child0_child1_child0_child2, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child2,
        2,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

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
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child2),
    );

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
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
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child0_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child2),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_wrapping_row_within_max_width() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 70.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_style_set_max_width(root_child0_child0, 30.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 60.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 20.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 40.0);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_style_set_min_width(root_child1_child0, 0.0);
    node_style_set_width(root_child1_child0, 120.0);
    node_style_set_max_width(root_child1_child0, 40.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0, 10.0);
    node_style_set_height(root_child1_child0_child0, 10.0);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 10.0);
    node_style_set_height(root_child1_child1, 10.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0, 0.0);
    node_style_set_flex_grow(root_child2_child0, 1.0);
    node_style_set_min_width(root_child2_child0, 0.0);
    node_style_set_max_width(root_child2_child0, 20.0);
    node_style_set_padding(root_child2_child0, Edge::Left, 50.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child2_child0_child0, 30.0);
    node_style_set_height(root_child2_child0_child0, 10.0);
    node_insert_child(root_child2_child0, root_child2_child0_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_width(root_child2_child1, 10.0);
    node_style_set_height(root_child2_child1, 10.0);
    node_insert_child(root_child2, root_child2_child1, 1);

    let root_child3 = node_new_with_config(config);
    node_style_set_flex_direction(root_child3, FlexDirection::Row);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 20.0);
    node_style_set_flex_grow(root_child3_child0, 1.0);
    node_style_set_width(root_child3_child0, 20.0);
    node_style_set_min_width(root_child3_child0, 50.0);
    node_style_set_max_width(root_child3_child0, 20.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child3_child0_child0, 30.0);
    node_style_set_height(root_child3_child0_child0, 10.0);
    node_insert_child(root_child3_child0, root_child3_child0_child0, 0);

    let root_child3_child1 = node_new_with_config(config);
    node_style_set_width(root_child3_child1, 10.0);
    node_style_set_height(root_child3_child1, 10.0);
    node_insert_child(root_child3, root_child3_child1, 1);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_align_items(root_child4, Align::FlexStart);
    node_insert_child(root, root_child4, 4);

    let root_child4_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child0, Wrap::Wrap);
    node_style_set_gap(root_child4_child0, Gutter::All, 20.0);
    node_style_set_min_width(root_child4_child0, 90.0);
    node_insert_child(root_child4, root_child4_child0, 0);

    let root_child4_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child0_child0, 70.0);
    node_style_set_flex_grow(root_child4_child0_child0, 1.0);
    node_style_set_min_width(root_child4_child0_child0, 0.0);
    node_insert_child(root_child4_child0, root_child4_child0_child0, 0);

    let root_child4_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child0_child0_child0, 90.0);
    node_style_set_height(root_child4_child0_child0_child0, 10.0);
    node_insert_child(
        root_child4_child0_child0,
        root_child4_child0_child0_child0,
        0,
    );

    let root_child4_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child1, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child1, Wrap::Wrap);
    node_style_set_gap(root_child4_child1, Gutter::All, 20.0);
    node_style_set_min_width(root_child4_child1, 90.0);
    node_insert_child(root_child4, root_child4_child1, 1);

    let root_child4_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child1_child0, 70.0);
    node_style_set_flex_grow(root_child4_child1_child0, 1.0);
    node_style_set_min_width(root_child4_child1_child0, 0.0);
    node_insert_child(root_child4_child1, root_child4_child1_child0, 0);

    let root_child4_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child1_child0_child0, 90.0);
    node_style_set_height(root_child4_child1_child0_child0, 10.0);
    node_insert_child(
        root_child4_child1_child0,
        root_child4_child1_child0_child0,
        0,
    );

    let root_child4_child1_child1 = node_new_with_config(config);
    node_style_set_position_type(root_child4_child1_child1, PositionType::Absolute);
    node_insert_child(root_child4_child1, root_child4_child1_child1, 1);

    let root_child4_child2 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child2, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child2, Wrap::Wrap);
    node_insert_child(root_child4, root_child4_child2, 2);

    let root_child4_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child2_child0, 10.0);
    node_style_set_flex_shrink(root_child4_child2_child0, 1.0);
    node_style_set_min_width(root_child4_child2_child0, 0.0);
    node_insert_child(root_child4_child2, root_child4_child2_child0, 0);

    let root_child4_child2_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child2_child0_child0, 50.0);
    node_style_set_height(root_child4_child2_child0_child0, 10.0);
    node_insert_child(
        root_child4_child2_child0,
        root_child4_child2_child0_child0,
        0,
    );

    let root_child4_child2_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child2_child1, 40.0);
    node_style_set_flex_grow(root_child4_child2_child1, 1.0);
    node_style_set_flex_shrink(root_child4_child2_child1, 1.0);
    node_style_set_min_width(root_child4_child2_child1, 0.0);
    node_insert_child(root_child4_child2, root_child4_child2_child1, 1);

    let root_child4_child2_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child2_child1_child0, 10.0);
    node_style_set_height(root_child4_child2_child1_child0, 10.0);
    node_insert_child(
        root_child4_child2_child1,
        root_child4_child2_child1_child0,
        0,
    );

    let root_child4_child3 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child3, FlexDirection::Row);
    node_insert_child(root_child4, root_child4_child3, 3);

    let root_child4_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child3_child0, 10.0);
    node_style_set_flex_shrink(root_child4_child3_child0, 1.0);
    node_style_set_min_width(root_child4_child3_child0, 0.0);
    node_insert_child(root_child4_child3, root_child4_child3_child0, 0);

    let root_child4_child3_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child3_child0_child0, 50.0);
    node_style_set_height(root_child4_child3_child0_child0, 10.0);
    node_insert_child(
        root_child4_child3_child0,
        root_child4_child3_child0_child0,
        0,
    );

    let root_child4_child3_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child3_child1, 40.0);
    node_style_set_flex_grow(root_child4_child3_child1, 1.0);
    node_style_set_flex_shrink(root_child4_child3_child1, 1.0);
    node_style_set_min_width(root_child4_child3_child1, 0.0);
    node_insert_child(root_child4_child3, root_child4_child3_child1, 1);

    let root_child4_child3_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child3_child1_child0, 10.0);
    node_style_set_height(root_child4_child3_child1_child0, 10.0);
    node_insert_child(
        root_child4_child3_child1,
        root_child4_child3_child1_child0,
        0,
    );

    let root_child4_child4 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child4, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child4, Wrap::Wrap);
    node_insert_child(root_child4, root_child4_child4, 4);

    let root_child4_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child4_child0, 20.0);
    node_style_set_min_width(root_child4_child4_child0, 80.0);
    node_insert_child(root_child4_child4, root_child4_child4_child0, 0);

    let root_child4_child4_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child4_child0_child0, 30.0);
    node_style_set_height(root_child4_child4_child0_child0, 10.0);
    node_insert_child(
        root_child4_child4_child0,
        root_child4_child4_child0_child0,
        0,
    );

    let root_child4_child4_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child4_child1, 85.0);
    node_style_set_flex_shrink(root_child4_child4_child1, 1.0);
    node_style_set_min_width(root_child4_child4_child1, 0.0);
    node_insert_child(root_child4_child4, root_child4_child4_child1, 1);

    let root_child4_child4_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child4_child1_child0, 40.0);
    node_style_set_height(root_child4_child4_child1_child0, 10.0);
    node_insert_child(
        root_child4_child4_child1,
        root_child4_child4_child1_child0,
        0,
    );

    let root_child4_child5 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child5, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child5, Wrap::Wrap);
    node_style_set_gap(root_child4_child5, Gutter::All, 10.0);
    node_insert_child(root_child4, root_child4_child5, 5);

    let root_child4_child5_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child5_child0, 120.0);
    node_style_set_min_width(root_child4_child5_child0, 0.0);
    node_style_set_max_width(root_child4_child5_child0, 25.0);
    node_insert_child(root_child4_child5, root_child4_child5_child0, 0);

    let root_child4_child5_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child5_child0_child0, 50.0);
    node_style_set_height(root_child4_child5_child0_child0, 10.0);
    node_insert_child(
        root_child4_child5_child0,
        root_child4_child5_child0_child0,
        0,
    );

    let root_child4_child5_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child5_child1, 10.0);
    node_style_set_flex_grow(root_child4_child5_child1, 1.0);
    node_style_set_min_width(root_child4_child5_child1, 0.0);
    node_insert_child(root_child4_child5, root_child4_child5_child1, 1);

    let root_child4_child5_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child5_child1_child0, 40.0);
    node_style_set_height(root_child4_child5_child1_child0, 10.0);
    node_insert_child(
        root_child4_child5_child1,
        root_child4_child5_child1_child0,
        0,
    );

    let root_child4_child6 = node_new_with_config(config);
    node_style_set_flex_direction(root_child4_child6, FlexDirection::Row);
    node_style_set_flex_wrap(root_child4_child6, Wrap::Wrap);
    node_insert_child(root_child4, root_child4_child6, 6);

    let root_child4_child6_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child6_child0, 60.0);
    node_style_set_height(root_child4_child6_child0, 10.0);
    node_insert_child(root_child4_child6, root_child4_child6_child0, 0);

    let root_child4_child6_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child6_child1, 20.0);
    node_style_set_flex_grow(root_child4_child6_child1, 1.0);
    node_style_set_min_width(root_child4_child6_child1, 0.0);
    node_insert_child(root_child4_child6, root_child4_child6_child1, 1);

    let root_child4_child6_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child4_child6_child1_child0, 60.0);
    node_style_set_height(root_child4_child6_child1_child0, 10.0);
    node_insert_child(
        root_child4_child6_child1,
        root_child4_child6_child1_child0,
        0,
    );

    let root_child4_child6_child2 = node_new_with_config(config);
    node_style_set_width(root_child4_child6_child2, 20.0);
    node_style_set_height(root_child4_child6_child2, 10.0);
    node_style_set_margin(root_child4_child6_child2, Edge::Left, -50.0);
    node_insert_child(root_child4_child6, root_child4_child6_child2, 2);

    let root_child5 = node_new_with_config(config);
    node_style_set_flex_direction(root_child5, FlexDirection::Row);
    node_style_set_max_width(root_child5, 50.0);
    node_style_set_gap(root_child5, Gutter::All, 10.0);
    node_insert_child(root, root_child5, 5);

    let root_child5_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child5_child0, 120.0);
    node_style_set_flex_shrink(root_child5_child0, 1.0);
    node_style_set_min_width(root_child5_child0, 50.0);
    node_style_set_max_width(root_child5_child0, 10.0);
    node_insert_child(root_child5, root_child5_child0, 0);

    let root_child5_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child5_child0_child0, 30.0);
    node_style_set_height(root_child5_child0_child0, 10.0);
    node_insert_child(root_child5_child0, root_child5_child0_child0, 0);

    let root_child5_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child5_child1, 20.0);
    node_style_set_flex_grow(root_child5_child1, 0.5);
    node_style_set_min_width(root_child5_child1, 0.0);
    node_style_set_max_width(root_child5_child1, 30.0);
    node_insert_child(root_child5, root_child5_child1, 1);

    let root_child5_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child5_child1_child0, 60.0);
    node_style_set_height(root_child5_child1_child0, 10.0);
    node_insert_child(root_child5_child1, root_child5_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(70.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(60.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(60.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(80.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child4_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child4_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child1_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child4_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child2_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child2_child0_child0),
    );

    assert_float_eq(10.0, node_layout_get_left(root_child4_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child1_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child4_child2_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child2_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child4_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child0));
    assert_float_eq(4.0, node_layout_get_width(root_child4_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child3_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child3_child0_child0),
    );

    assert_float_eq(4.0, node_layout_get_left(root_child4_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child1));
    assert_float_eq(16.0, node_layout_get_width(root_child4_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child1_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child4_child3_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child3_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child4_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child4_child4_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child4_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child4_child4_child1));
    assert_float_eq(85.0, node_layout_get_width(root_child4_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child1_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child4_child4_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child4_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child4_child5));
    assert_float_eq(75.0, node_layout_get_width(root_child4_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child4_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child5_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child5_child0_child0),
    );

    assert_float_eq(35.0, node_layout_get_left(root_child4_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child1_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child4_child5_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child5_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child6));
    assert_float_eq(70.0, node_layout_get_top(root_child4_child6));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child4_child6_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child6_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child6_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child1_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child4_child6_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child6_child1_child0),
    );

    assert_float_eq(70.0, node_layout_get_left(root_child4_child6_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child6_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(120.0, node_layout_get_top(root_child5));
    assert_float_eq(50.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child5_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(70.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(60.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(10.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child2_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child2_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(60.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(10.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child3_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child3_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(-30.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(80.0, node_layout_get_height(root_child4));

    assert_float_eq(10.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0_child0_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child4_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child0_child0_child0),
    );

    assert_float_eq(10.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child0_child0));
    assert_float_eq(
        90.0,
        node_layout_get_width(root_child4_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child1_child0_child0),
    );

    assert_float_eq(90.0, node_layout_get_left(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child4_child1_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child4_child1_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child4_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child4_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child4_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child4_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child4_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child0));

    assert_float_eq(
        -40.0,
        node_layout_get_left(root_child4_child2_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child2_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child2_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child2_child1));

    assert_float_eq(30.0, node_layout_get_left(root_child4_child2_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child2_child1_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child4_child2_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child2_child1_child0),
    );

    assert_float_eq(80.0, node_layout_get_left(root_child4_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child4_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3));

    assert_float_eq(16.0, node_layout_get_left(root_child4_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child0));
    assert_float_eq(4.0, node_layout_get_width(root_child4_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3_child0));

    assert_float_eq(
        -46.0,
        node_layout_get_left(root_child4_child3_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child3_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child3_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child1));
    assert_float_eq(16.0, node_layout_get_width(root_child4_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child3_child1));

    assert_float_eq(6.0, node_layout_get_left(root_child4_child3_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child3_child1_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child4_child3_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child3_child1_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child4_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child4_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child4_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child4_child4_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child4_child4_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child4_child0_child0),
    );

    assert_float_eq(15.0, node_layout_get_left(root_child4_child4_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child4_child4_child1));
    assert_float_eq(85.0, node_layout_get_width(root_child4_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child4_child1));

    assert_float_eq(45.0, node_layout_get_left(root_child4_child4_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child4_child1_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child4_child4_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child4_child1_child0),
    );

    assert_float_eq(25.0, node_layout_get_left(root_child4_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child4_child5));
    assert_float_eq(75.0, node_layout_get_width(root_child4_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5));

    assert_float_eq(50.0, node_layout_get_left(root_child4_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child4_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5_child0));

    assert_float_eq(
        -25.0,
        node_layout_get_left(root_child4_child5_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child0_child0));
    assert_float_eq(
        50.0,
        node_layout_get_width(root_child4_child5_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child5_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child4_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child5_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child5_child1_child0));
    assert_float_eq(
        40.0,
        node_layout_get_width(root_child4_child5_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child5_child1_child0),
    );

    assert_float_eq(10.0, node_layout_get_left(root_child4_child6));
    assert_float_eq(70.0, node_layout_get_top(root_child4_child6));
    assert_float_eq(90.0, node_layout_get_width(root_child4_child6));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6));

    assert_float_eq(30.0, node_layout_get_left(root_child4_child6_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child6_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child4_child6_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child6_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child6_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child1_child0));
    assert_float_eq(
        60.0,
        node_layout_get_width(root_child4_child6_child1_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child4_child6_child1_child0),
    );

    assert_float_eq(-50.0, node_layout_get_left(root_child4_child6_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child6_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child4_child6_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child6_child2));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(120.0, node_layout_get_top(root_child5));
    assert_float_eq(50.0, node_layout_get_width(root_child5));
    assert_float_eq(10.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child5_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child5_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child5_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child5_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child5_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child5_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1));

    assert_float_eq(-40.0, node_layout_get_left(root_child5_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child5_child1_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child5_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child5_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_absolute_row_shrunk_to_its_space() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_style_set_position(root_child0, Edge::Left, 0.0);
    node_style_set_position(root_child0, Edge::Top, 0.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 0.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child0_child0, Wrap::Wrap);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child1, 30.0);
    node_style_set_height(root_child0_child0_child0_child1, 10.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child1,
        1,
    );

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 80.0);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child1_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0_child1_child0, Wrap::Wrap);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child0, 30.0);
    node_style_set_height(root_child0_child1_child0_child0, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child0,
        0,
    );

    let root_child0_child1_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child1, 30.0);
    node_style_set_height(root_child0_child1_child0_child1, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child1,
        1,
    );

    let root_child0_child1_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0_child2, 30.0);
    node_style_set_height(root_child0_child1_child0_child2, 10.0);
    node_insert_child(
        root_child0_child1_child0,
        root_child0_child1_child0_child2,
        2,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(30.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child0_child0_child0_child0),
    );
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        -10.0,
        node_layout_get_left(root_child0_child0_child0_child1),
    );
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child0),
    );

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0_child1));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child1),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child1),
    );

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1_child0_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1_child0_child2));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child0_child1_child0_child2),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child1_child0_child2),
    );

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_basis_length_flexes_in_row_of_flex_basis_item_in_max_content_column() {
    let config = config_new();
    config_set_experimental_feature_enabled(config, ExperimentalFeature::WebFlexBasis, true);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 80.0);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0_child0_child0, 50.0);
    node_style_set_flex_shrink(root_child0_child0_child0_child0, 1.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0,
        0,
    );

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 80.0);
    node_style_set_flex_direction(root_child1_child0, FlexDirection::Row);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1_child0_child0, FlexDirection::Row);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);

    let root_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0_child0_child0, 0.0);
    node_style_set_flex_grow(root_child1_child0_child0_child0, 1.0);
    node_insert_child(
        root_child1_child0_child0,
        root_child1_child0_child0_child0,
        0,
    );

    let root_child1_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0_child0_child0_child0, 30.0);
    node_style_set_height(root_child1_child0_child0_child0_child0, 10.0);
    node_insert_child(
        root_child1_child0_child0_child0,
        root_child1_child0_child0_child0_child0,
        0,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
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
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0_child0),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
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
        10.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0_child0));
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child1_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        30.0,
        node_layout_get_width(root_child1_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child1_child0_child0_child0_child0),
    );

    node_free_recursive(root);

    config_free(config);
}
