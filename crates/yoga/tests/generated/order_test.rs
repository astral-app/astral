use astral_yoga::*;

use crate::support::*;

#[test]
fn order_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_order(root_child0, 1);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 30.0);
    node_style_set_order(root_child2, -1);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 40.0);
    node_style_set_order(root_child3, 1);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(70.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_column_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::ColumnReverse);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_style_set_order(root_child1, -1);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_wrap_align_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_items(root, Align::Center);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 60.0);
    node_style_set_height(root_child0, 10.0);
    node_style_set_order(root_child0, 2);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 30.0);
    node_style_set_height(root_child2, 40.0);
    node_style_set_order(root_child2, 1);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 30.0);
    node_style_set_height(root_child3, 30.0);
    node_style_set_order(root_child3, 2);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(50.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    assert_float_eq(10.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_absolute_and_hidden_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_gap(root, Gutter::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_order(root_child1, -2);
    node_style_set_position_type(root_child1, PositionType::Absolute);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_order(root_child2, -2);
    node_style_set_display(root_child2, Display::None);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 30.0);
    node_style_set_order(root_child3, -1);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_display_contents() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_display(root_child1, Display::Contents);
    node_style_set_order(root_child1, -3);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 20.0);
    node_style_set_order(root_child1_child0, -1);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_width(root_child1_child1, 30.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 40.0);
    node_style_set_order(root_child2, -2);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_wrap_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::WrapReverse);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 60.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 20.0);
    node_style_set_order(root_child1, -1);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 30.0);
    node_style_set_height(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(70.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_baseline_of_container() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 60.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_style_set_order(root_child0_child0, 1);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 60.0);
    node_style_set_height(root_child0_child1, 40.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 10.0);
    node_style_set_height(root_child0_child2, 10.0);
    node_style_set_order(root_child0_child2, -1);
    node_style_set_display(root_child0_child2, Display::None);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child0_child3 = node_new_with_config(config);
    node_style_set_width(root_child0_child3, 10.0);
    node_style_set_height(root_child0_child3, 10.0);
    node_style_set_order(root_child0_child3, -1);
    node_style_set_position_type(root_child0_child3, PositionType::Absolute);
    node_insert_child(root_child0, root_child0_child3, 3);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 0.0);
    node_style_set_height(root_child1, 30.0);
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
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_already_sorted() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_order(root_child0, -2);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 30.0);
    node_style_set_order(root_child2, 1);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 40.0);
    node_style_set_order(root_child3, 1);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(30.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(40.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_empty_display_contents() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_order(root_child0, 1);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_display(root_child1, Display::Contents);
    node_style_set_order(root_child1, -5);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_order(root_child2, -1);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn order_baseline_of_column_container() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::Baseline);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 20.0);
    node_style_set_order(root_child0_child0, 1);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 40.0);
    node_style_set_order(root_child0_child1, -1);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
