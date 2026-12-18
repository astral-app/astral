use astral_yoga::*;

use crate::support::*;

#[test]
fn rounding_flex_basis_flex_grow_row_width_of_100() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(33.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(33.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(34.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(67.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(33.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(67.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(33.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(33.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(34.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(33.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_flex_basis_flex_grow_row_prime_number_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 113.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_flex_grow(root_child3, 1.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_flex_grow(root_child4, 1.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(113.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(23.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(23.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(22.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(45.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(23.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(68.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(22.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(23.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(113.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(23.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(68.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(22.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(45.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(23.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(23.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(22.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(23.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_flex_basis_flex_shrink_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 101.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2, 25.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(101.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(51.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(51.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(76.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(101.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(51.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_flex_basis_overrides_main_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 113.0);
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
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_total_fractional() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 113.4);
    node_style_set_width(root, 87.4);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.3);
    node_style_set_flex_grow(root_child0, 0.7);
    node_style_set_flex_basis(root_child0, 50.3);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_style_set_flex_grow(root_child1, 1.6);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.7);
    node_style_set_flex_grow(root_child2, 1.1);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(87.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0));
    assert_float_eq(59.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(59.0, node_layout_get_top(root_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(87.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(87.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0));
    assert_float_eq(59.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(59.0, node_layout_get_top(root_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(87.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_total_fractional_nested() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 113.4);
    node_style_set_width(root, 87.4);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 20.3);
    node_style_set_flex_grow(root_child0, 0.7);
    node_style_set_flex_basis(root_child0, 50.3);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_position(root_child0_child0, Edge::Bottom, 13.3);
    node_style_set_height(root_child0_child0, 9.9);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_basis(root_child0_child0, 0.3);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_position(root_child0_child1, Edge::Top, 13.3);
    node_style_set_height(root_child0_child1, 1.1);
    node_style_set_flex_grow(root_child0_child1, 4.0);
    node_style_set_flex_basis(root_child0_child1, 0.3);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_style_set_flex_grow(root_child1, 1.6);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.7);
    node_style_set_flex_grow(root_child2, 1.1);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(87.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0));
    assert_float_eq(59.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-13.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(12.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(47.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(59.0, node_layout_get_top(root_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(87.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(87.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0));
    assert_float_eq(59.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-13.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(87.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(12.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(47.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(59.0, node_layout_get_top(root_child1));
    assert_float_eq(87.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(87.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_fractional_input_1() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 113.4);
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
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_fractional_input_2() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 113.6);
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
    assert_float_eq(114.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(24.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(114.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(24.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_fractional_input_3() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_position(root, Edge::Top, 0.3);
    node_style_set_height(root, 113.4);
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
    assert_float_eq(114.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(24.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(114.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(24.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_fractional_input_4() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_position(root, Edge::Top, 0.7);
    node_style_set_height(root, 113.4);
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
    assert_float_eq(1.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(1.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(113.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(64.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(64.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(89.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(24.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_inner_node_controversy_horizontal() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 10.0);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 10.0);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(107.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(107.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(106.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(106.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(213.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(107.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(213.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(107.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(107.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(106.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(106.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(107.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_inner_node_controversy_vertical() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 320.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 10.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 10.0);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 10.0);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(10.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(107.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(107.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(106.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(107.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(10.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(107.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(107.0, node_layout_get_top(root_child1));
    assert_float_eq(10.0, node_layout_get_width(root_child1));
    assert_float_eq(106.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(10.0, node_layout_get_width(root_child2));
    assert_float_eq(107.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn rounding_inner_node_controversy_combined() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 640.0);
    node_style_set_height(root, 320.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0, 100.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height_percent(root_child1, 100.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child1_child0, 100.0);
    node_style_set_flex_grow(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child1_child1, 100.0);
    node_style_set_flex_grow(root_child1_child1, 1.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child1_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1_child1_child0, 1.0);
    node_style_set_width_percent(root_child1_child1_child0, 100.0);
    node_insert_child(root_child1_child1, root_child1_child1_child0, 0);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child1_child2, 100.0);
    node_style_set_flex_grow(root_child1_child2, 1.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child2 = node_new_with_config(config);
    node_style_set_height_percent(root_child2, 100.0);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(640.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(213.0, node_layout_get_width(root_child0));
    assert_float_eq(320.0, node_layout_get_height(root_child0));

    assert_float_eq(213.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(214.0, node_layout_get_width(root_child1));
    assert_float_eq(320.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(107.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(107.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1_child0));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child1_child0));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(107.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(427.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(213.0, node_layout_get_width(root_child2));
    assert_float_eq(320.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(640.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(427.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(213.0, node_layout_get_width(root_child0));
    assert_float_eq(320.0, node_layout_get_height(root_child0));

    assert_float_eq(213.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(214.0, node_layout_get_width(root_child1));
    assert_float_eq(320.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(107.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(107.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1_child0));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child1_child0));
    assert_float_eq(106.0, node_layout_get_height(root_child1_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(214.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(107.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(213.0, node_layout_get_width(root_child2));
    assert_float_eq(320.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}
