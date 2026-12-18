use astral_yoga::*;

use crate::support::*;

#[test]
fn wrap_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 30.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 30.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 30.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_row_align_items_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 30.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_row_align_items_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 30.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_wrap_children_with_min_main_overriding_flex_basis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_style_set_min_width(root_child0, 55.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_style_set_min_width(root_child1, 55.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(45.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(45.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(55.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_wrap_wrap_to_child_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 100.0);
    node_style_set_width(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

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

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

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

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn flex_wrap_align_stretch_fits_one_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_align_content_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(40.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_align_content_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(40.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_single_line_different_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(90.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(120.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(270.0, node_layout_get_left(root_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(240.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(210.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(180.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(150.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_align_content_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(40.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_align_content_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(40.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_column_fixed_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_width(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 40.0);
    node_style_set_width(root_child3, 30.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_style_set_width(root_child4, 30.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(170.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(170.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(170.0, node_layout_get_left(root_child2));
    assert_float_eq(30.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(170.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(140.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(30.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrapped_row_within_align_items_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 150.0);
    node_style_set_height(root_child0_child0, 80.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 80.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrapped_row_within_align_items_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 150.0);
    node_style_set_height(root_child0_child0, 80.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 80.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrapped_row_within_align_items_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 150.0);
    node_style_set_height(root_child0_child0, 80.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 80.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(160.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrapped_column_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 700.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);
    node_style_set_align_content(root, Align::Center);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_max_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 200.0);
    node_style_set_height(root_child1, 200.0);
    node_style_set_margin(root_child1, Edge::All, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(700.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(30.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(200.0, node_layout_get_left(root_child1));
    assert_float_eq(250.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(420.0, node_layout_get_left(root_child2));
    assert_float_eq(200.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(700.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(350.0, node_layout_get_left(root_child0));
    assert_float_eq(30.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(300.0, node_layout_get_left(root_child1));
    assert_float_eq(250.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(200.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrapped_column_max_height_flex() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 500.0);
    node_style_set_width(root, 700.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);
    node_style_set_align_content(root, Align::Center);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 500.0);
    node_style_set_max_height(root_child0, 200.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 200.0);
    node_style_set_height(root_child1, 200.0);
    node_style_set_margin(root_child1, Edge::All, 20.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(700.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(300.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0));

    assert_float_eq(250.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    assert_float_eq(300.0, node_layout_get_left(root_child2));
    assert_float_eq(400.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(700.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(300.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(180.0, node_layout_get_height(root_child0));

    assert_float_eq(250.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    assert_float_eq(300.0, node_layout_get_left(root_child2));
    assert_float_eq(400.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_nodes_with_content_sizing_overflowing_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 500.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_width(root_child0, 85.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 40.0);
    node_style_set_width(root_child0_child0_child0, 40.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_margin(root_child0_child1, Edge::Right, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 40.0);
    node_style_set_width(root_child0_child1_child0, 40.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(415.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(85.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(45.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(35.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_nodes_with_content_sizing_margin_cross() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_height(root, 500.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_width(root_child0, 70.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0_child0, 40.0);
    node_style_set_width(root_child0_child0_child0, 40.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_margin(root_child0_child1, Edge::Top, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child1_child0, 40.0);
    node_style_set_width(root_child0_child1_child0, 40.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(430.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_with_min_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_min_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 400.0);
    node_style_set_height(root_child1, 200.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_with_max_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 400.0);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 400.0);
    node_style_set_height(root_child1, 200.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(200.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn nowrap_expands_flexline_box_to_min_cross() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_height(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(400.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_does_not_impose_min_cross_onto_single_flexline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_min_height(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexStart);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(0.0, node_layout_get_width(root));
    assert_float_eq(400.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_row_align_self_with_margins_and_offsets() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_style_set_margin(root_child0, Edge::Top, 10.0);
    node_style_set_position_percent(root_child0, Edge::Top, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_align_self(root_child1, Align::Center);
    node_style_set_margin(root_child1, Edge::Top, 10.0);
    node_style_set_margin(root_child1, Edge::Bottom, 4.0);
    node_style_set_position(root_child1, Edge::Bottom, 2.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 60.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_style_set_align_self(root_child3, Align::FlexEnd);
    node_style_set_margin(root_child3, Edge::Bottom, 6.0);
    node_style_set_position(root_child3, Edge::Top, 5.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_margin(root_child4, Edge::Top, 4.0);
    node_style_set_margin(root_child4, Edge::Bottom, 6.0);
    node_style_set_position(root_child4, Edge::Top, 2.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 40.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(14.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(21.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(60.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(79.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(20.0, node_layout_get_left(root_child4));
    assert_float_eq(66.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(40.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(14.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(21.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(60.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(79.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(20.0, node_layout_get_left(root_child4));
    assert_float_eq(66.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(40.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_align_self_with_margins_and_offsets() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_height(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_style_set_margin(root_child0, Edge::Top, 10.0);
    node_style_set_position_percent(root_child0, Edge::Top, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_align_self(root_child1, Align::Center);
    node_style_set_margin(root_child1, Edge::Top, 10.0);
    node_style_set_margin(root_child1, Edge::Bottom, 4.0);
    node_style_set_position(root_child1, Edge::Bottom, 2.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 60.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_style_set_align_self(root_child3, Align::FlexEnd);
    node_style_set_margin(root_child3, Edge::Bottom, 6.0);
    node_style_set_position(root_child3, Edge::Top, 5.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_margin(root_child4, Edge::Top, 4.0);
    node_style_set_margin(root_child4, Edge::Bottom, 6.0);
    node_style_set_position(root_child4, Edge::Top, 2.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 40.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(184.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(161.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(60.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(105.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(20.0, node_layout_get_left(root_child4));
    assert_float_eq(106.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child5));
    assert_float_eq(100.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(40.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(184.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(161.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(140.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(60.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(105.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(20.0, node_layout_get_left(root_child4));
    assert_float_eq(106.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(100.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(40.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_row_align_items_baseline_with_offsets() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_margin(root_child0, Edge::Top, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 30.0);
    node_style_set_position(root_child1, Edge::Bottom, 4.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 40.0);
    node_style_set_position(root_child2, Edge::Top, 3.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(6.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(3.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(6.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(3.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_column_with_margins_and_offsets() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_margin(root_child0, Edge::Left, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_margin(root_child1, Edge::Right, 15.0);
    node_style_set_position(root_child1, Edge::Left, 3.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(68.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(3.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_reverse_row_with_unequal_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::Top, 10.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_margin(root_child0, Edge::Top, 5.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(80.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(80.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn wrap_row_static_item_ignores_offset() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 60.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Static);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_style_set_position(root_child0, Edge::Top, 7.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 60.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(60.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn nowrap_baseline_row_flex_start_item_with_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_style_set_margin(root_child0, Edge::Top, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 30.0);
    node_style_set_position(root_child1, Edge::Top, 3.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(3.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(3.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
