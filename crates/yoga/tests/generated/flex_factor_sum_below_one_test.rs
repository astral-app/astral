use astral_yoga::*;

use crate::support::*;

#[test]
fn two_fractional_flex_shrink_items_take_sum_of_deficit() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 60.0);
    node_style_set_flex_shrink(root_child0, 0.25);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 60.0);
    node_style_set_flex_shrink(root_child1, 0.25);
    node_style_set_min_width(root_child1, 0.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(-20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn two_fractional_flex_grow_items_take_sum_of_free_space() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_flex_grow(root_child0, 0.25);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 20.0);
    node_style_set_flex_grow(root_child1, 0.25);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn mixed_fractional_flex_shrink_items_take_sum_of_deficit() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 0.2);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 50.0);
    node_style_set_flex_shrink(root_child1, 0.4);
    node_style_set_min_width(root_child1, 0.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(85.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(35.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(15.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(35.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_grow_items_beside_an_item_that_starts_frozen() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_max_width(root_child0, 30.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_flex_grow(root_child1, 0.25);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2, 0.0);
    node_style_set_flex_grow(root_child2, 0.25);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_grow_sum_drops_after_an_item_freezes_at_its_maximum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_max_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_flex_grow(root_child1, 0.25);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(65.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_grow_takes_only_remaining_space_after_an_item_freezes_at_its_minimum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 0.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_min_width(root_child0, 80.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 0.0);
    node_style_set_flex_grow(root_child1, 0.25);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_shrink_keeps_an_item_frozen_at_its_minimum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_flex_shrink(root_child0, 0.4);
    node_style_set_min_width(root_child0, 38.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 100.0);
    node_style_set_flex_shrink(root_child1, 0.4);
    node_style_set_min_width(root_child1, 0.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(38.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-18.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_shrink_keeps_an_item_frozen_at_its_maximum() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 100.0);
    node_style_set_flex_shrink(root_child0, 0.5);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_max_width(root_child0, 60.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 10.0);
    node_style_set_flex_shrink(root_child1, 0.25);
    node_style_set_min_width(root_child1, 0.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fractional_flex_shrink_with_running_totals() {
    let config = config_new();
    config_set_errata(config, Errata::FLEX_FIRST_PASS_USES_RUNNING_TOTALS);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 100.0);
    node_style_set_flex_shrink(root_child0_child0, 0.25);
    node_style_set_min_width(root_child0_child0, 90.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 100.0);
    node_style_set_flex_shrink(root_child0_child1, 0.25);
    node_style_set_min_width(root_child0_child1, 60.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 100.0);
    node_style_set_flex_shrink(root_child1_child0, 0.25);
    node_style_set_min_width(root_child1_child0, 60.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child1, 100.0);
    node_style_set_flex_shrink(root_child1_child1, 0.25);
    node_style_set_min_width(root_child1_child1, 90.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 220.0);
    node_style_set_flex_direction(root_child2, FlexDirection::Row);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child2_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child0, 100.0);
    node_style_set_flex_shrink(root_child2_child0, 0.5);
    node_style_set_min_width(root_child2_child0, 90.0);
    node_insert_child(root_child2, root_child2_child0, 0);

    let root_child2_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child1, 100.0);
    node_style_set_flex_shrink(root_child2_child1, 0.25);
    node_style_set_min_width(root_child2_child1, 70.0);
    node_insert_child(root_child2, root_child2_child1, 1);

    let root_child2_child2 = node_new_with_config(config);
    node_style_set_flex_basis(root_child2_child2, 100.0);
    node_style_set_flex_shrink(root_child2_child2, 0.25);
    node_style_set_min_width(root_child2_child2, 0.0);
    node_insert_child(root_child2, root_child2_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 300.0);
    node_style_set_flex_direction(root_child3, FlexDirection::Row);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child3_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child0, 100.0);
    node_style_set_flex_shrink(root_child3_child0, 0.75);
    node_style_set_min_width(root_child3_child0, 60.0);
    node_insert_child(root_child3, root_child3_child0, 0);

    let root_child3_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child3_child1, 300.0);
    node_style_set_flex_shrink(root_child3_child1, 0.25);
    node_style_set_min_width(root_child3_child1, 0.0);
    node_insert_child(root_child3, root_child3_child1, 1);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 300.0);
    node_style_set_flex_direction(root_child4, FlexDirection::Row);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);

    let root_child4_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child0, 300.0);
    node_style_set_flex_shrink(root_child4_child0, 0.25);
    node_style_set_min_width(root_child4_child0, 0.0);
    node_insert_child(root_child4, root_child4_child0, 0);

    let root_child4_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child4_child1, 100.0);
    node_style_set_flex_shrink(root_child4_child1, 0.75);
    node_style_set_min_width(root_child4_child1, 60.0);
    node_insert_child(root_child4, root_child4_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(75.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(75.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(220.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(170.0, node_layout_get_left(root_child2_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(300.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(275.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(300.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(275.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(275.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-65.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(75.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(25.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(75.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(-65.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(-120.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(220.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(130.0, node_layout_get_left(root_child2_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child2_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child2_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child2_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child1));

    assert_float_eq(-30.0, node_layout_get_left(root_child2_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2_child2));

    assert_float_eq(-200.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(300.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(240.0, node_layout_get_left(root_child3_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child3_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child0));

    assert_float_eq(-35.0, node_layout_get_left(root_child3_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child3_child1));
    assert_float_eq(275.0, node_layout_get_width(root_child3_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child3_child1));

    assert_float_eq(-200.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(300.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    assert_float_eq(25.0, node_layout_get_left(root_child4_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child0));
    assert_float_eq(275.0, node_layout_get_width(root_child4_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child0));

    assert_float_eq(-35.0, node_layout_get_left(root_child4_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child4_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child4_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child4_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_factors_summing_to_one_or_more_take_whole_free_space() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 60.0);
    node_style_set_flex_shrink(root_child0_child0, 0.5);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 60.0);
    node_style_set_flex_shrink(root_child0_child1, 0.5);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 20.0);
    node_style_set_flex_grow(root_child1_child0, 0.75);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child1, 20.0);
    node_style_set_flex_grow(root_child1_child1, 0.5);
    node_insert_child(root_child1, root_child1_child1, 1);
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
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(56.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(44.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(44.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(56.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(44.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_takes_fraction_of_positive_free_space() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_takes_fraction_of_deficit() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 0.5);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_padding(root_child0, Edge::Left, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(85.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_clamps_fractional_shrink_to_padding() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_flex_shrink(root_child0, 0.25);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_padding(root_child0, Edge::Left, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_resolves_fractional_growth_in_nested_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 180.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 180.0);
    node_style_set_height(root_child0, 200.0);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0_child0, 45.0);
    node_style_set_flex_grow(root_child0_child0, 0.5);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_min_height(root_child0_child0, 0.0);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_padding_percent(root_child0_child0, Edge::Top, 50.0);
    node_style_set_width(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 20.0);
    node_style_set_width(root_child0_child1, 180.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(180.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(160.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(180.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_wraps_from_real_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 60.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_accounts_for_gaps_margins_and_auto_margin() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_margin(root_child0, Edge::Vertical, 0.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin_auto(root_child1, Edge::Start);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(110.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_resolves_fractional_growth_in_content_sized_root() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0, 45.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_min_height(root_child0, 0.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding_percent(root_child0, Edge::Top, 50.0);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 180.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(180.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(160.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(180.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_takes_deficit_after_a_sibling_starts_frozen() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_flex_shrink(root_child0, 0.5);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_padding(root_child0, Edge::Left, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 80.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_min_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(85.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_accounts_for_a_sibling_that_only_grows() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 0.5);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_padding(root_child0, Edge::Left, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 100.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(25.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(85.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn sole_flexible_item_shrinks_from_real_basis_when_only_grow_is_fractional() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
