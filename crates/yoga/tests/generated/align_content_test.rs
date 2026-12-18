use astral_yoga::*;

use crate::support::*;

#[test]
fn align_content_flex_start_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::FlexStart);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::FlexStart);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_without_height_on_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(10.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_with_flex() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_flex_grow(root_child3, 1.0);
    node_style_set_flex_shrink(root_child3, 1.0);
    node_style_set_flex_basis_percent(root_child3, 0.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(120.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(40.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(120.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_end_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_end_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(90.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(90.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_end_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(110.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(110.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(110.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(110.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_end_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::FlexEnd);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(-10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-50.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(-10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_end_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::FlexEnd);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-70.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-40.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(-10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-70.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-40.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(-10.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_center_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_center_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(45.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(45.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(65.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(45.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(45.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(65.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_center_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_center_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::Center);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-25.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(15.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-25.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(15.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_center_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::Center);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-35.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(-35.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(-5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(25.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceBetween);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_wrapped_negative_space_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::RowReverse);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceBetween);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_between_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceBetween);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(15.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(95.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(15.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(95.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceAround);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceAround);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_wrapped_negative_space_row_reverse() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::RowReverse);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceAround);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceAround);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_nowrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_height(root_child3, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_style_set_height(root_child4, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(23.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(23.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(88.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(23.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(23.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(55.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(55.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(90.0, node_layout_get_left(root_child4));
    assert_float_eq(88.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_wrap_singleline() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 140.0);
    node_style_set_height(root, 120.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::SpaceEvenly);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(55.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(55.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_wrapped_negative_space() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceEvenly);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_wrapped_negative_space_gap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 320.0);
    node_style_set_height(root, 320.0);
    node_style_set_border(root, Edge::All, 60.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::SpaceEvenly);
    node_style_set_justify_content(root_child0, Justify::Center);
    node_style_set_height(root_child0, 10.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child0, 80.0);
    node_style_set_height(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child1, 80.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child0_child2, 80.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(320.0, node_layout_get_width(root));
    assert_float_eq(320.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(60.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(160.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(0.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(0.0, node_layout_get_height(root_child3));

    assert_float_eq(100.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_flex() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_flex_grow(root_child3, 1.0);
    node_style_set_flex_shrink(root_child3, 1.0);
    node_style_set_flex_basis_percent(root_child3, 0.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(0.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(100.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(0.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_flex_no_shrink() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_flex_grow(root_child3, 1.0);
    node_style_set_flex_basis_percent(root_child3, 0.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(0.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(100.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(0.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(0.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_margin(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_margin(root_child3, Edge::All, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(40.0, node_layout_get_height(root_child2));

    assert_float_eq(40.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(100.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_padding(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_style_set_padding(root_child3, Edge::All, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_single_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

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
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_fixed_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 60.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(80.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(80.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_max_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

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
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_row_with_min_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 150.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_min_height(root_child1, 80.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(90.0, node_layout_get_height(root_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(90.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(90.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(90.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(90.0, node_layout_get_height(root_child2));

    assert_float_eq(100.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(10.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(90.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(10.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 150.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0_child0, 0.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 50.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_height(root_child3, 50.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_height(root_child4, 50.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    assert_float_eq(50.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(50.0, node_layout_get_width(root_child3));
    assert_float_eq(50.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(0.0, node_layout_get_top(root_child4));
    assert_float_eq(50.0, node_layout_get_width(root_child4));
    assert_float_eq(50.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_is_not_overriding_align_items() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_align_items(root_child0, Align::Center);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_content(root_child0, Align::Stretch);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 10.0);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_align_content(root_child0_child0, Align::Stretch);
    node_insert_child(root_child0, root_child0_child0, 0);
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
    assert_float_eq(45.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(45.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_with_min_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_min_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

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
    assert_float_eq(250.0, node_layout_get_top(root_child1));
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
    assert_float_eq(250.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_with_max_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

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
fn align_content_stretch_with_max_cross_axis_and_border_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);
    node_style_set_border(root, Edge::All, 5.0);
    node_style_set_padding(root, Edge::All, 2.0);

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
    assert_float_eq(414.0, node_layout_get_height(root));

    assert_float_eq(7.0, node_layout_get_left(root_child0));
    assert_float_eq(7.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(7.0, node_layout_get_left(root_child1));
    assert_float_eq(207.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(414.0, node_layout_get_height(root));

    assert_float_eq(93.0, node_layout_get_left(root_child0));
    assert_float_eq(7.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(93.0, node_layout_get_left(root_child1));
    assert_float_eq(207.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_with_min_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_min_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceEvenly);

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
    assert_float_eq(33.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(267.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(500.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(33.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(267.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_with_max_cross_axis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 500.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceEvenly);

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
fn align_content_space_evenly_with_max_cross_axis_violated() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceEvenly);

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
    assert_float_eq(300.0, node_layout_get_height(root));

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
    assert_float_eq(300.0, node_layout_get_height(root));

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
fn align_content_space_evenly_with_max_cross_axis_violated_padding_and_border() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 500.0);
    node_style_set_max_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceEvenly);
    node_style_set_border(root, Edge::All, 5.0);
    node_style_set_padding(root, Edge::All, 2.0);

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
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(7.0, node_layout_get_left(root_child0));
    assert_float_eq(7.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(7.0, node_layout_get_left(root_child1));
    assert_float_eq(207.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(500.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(93.0, node_layout_get_left(root_child0));
    assert_float_eq(7.0, node_layout_get_top(root_child0));
    assert_float_eq(400.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(93.0, node_layout_get_left(root_child1));
    assert_float_eq(207.0, node_layout_get_top(root_child1));
    assert_float_eq(400.0, node_layout_get_width(root_child1));
    assert_float_eq(200.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_and_align_items_flex_end_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceAround);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(88.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(88.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_and_align_items_center_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceAround);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(63.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(63.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_around_and_align_items_flex_start_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceAround);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(38.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(38.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_flex_start_stretch_doesnt_influence_line_box_dim() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_padding(root, Edge::Top, 20.0);
    node_style_set_padding(root, Edge::Bottom, 20.0);
    node_style_set_padding(root, Edge::Left, 20.0);
    node_style_set_padding(root, Edge::Right, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 100.0);
    node_style_set_width(root_child0, 100.0);
    node_style_set_margin(root_child0, Edge::Right, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_align_content(root_child1, Align::FlexStart);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 30.0);
    node_style_set_width(root_child1_child0, 30.0);
    node_style_set_margin(root_child1_child0, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_height(root_child1_child1, 30.0);
    node_style_set_width(root_child1_child1, 30.0);
    node_style_set_margin(root_child1_child1, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_height(root_child1_child2, 30.0);
    node_style_set_width(root_child1_child2, 30.0);
    node_style_set_margin(root_child1_child2, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_height(root_child1_child3, 30.0);
    node_style_set_width(root_child1_child3, 30.0);
    node_style_set_margin(root_child1_child3, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child3, 3);

    let root_child1_child4 = node_new_with_config(config);
    node_style_set_height(root_child1_child4, 30.0);
    node_style_set_width(root_child1_child4, 30.0);
    node_style_set_margin(root_child1_child4, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child4, 4);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 50.0);
    node_style_set_margin(root_child2, Edge::Left, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(140.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(330.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(260.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_stretch_does_influence_line_box_dim() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_padding(root, Edge::Top, 20.0);
    node_style_set_padding(root, Edge::Bottom, 20.0);
    node_style_set_padding(root, Edge::Left, 20.0);
    node_style_set_padding(root, Edge::Right, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 100.0);
    node_style_set_width(root_child0, 100.0);
    node_style_set_margin(root_child0, Edge::Right, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_align_content(root_child1, Align::Stretch);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 30.0);
    node_style_set_width(root_child1_child0, 30.0);
    node_style_set_margin(root_child1_child0, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_height(root_child1_child1, 30.0);
    node_style_set_width(root_child1_child1, 30.0);
    node_style_set_margin(root_child1_child1, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_height(root_child1_child2, 30.0);
    node_style_set_width(root_child1_child2, 30.0);
    node_style_set_margin(root_child1_child2, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_height(root_child1_child3, 30.0);
    node_style_set_width(root_child1_child3, 30.0);
    node_style_set_margin(root_child1_child3, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child3, 3);

    let root_child1_child4 = node_new_with_config(config);
    node_style_set_height(root_child1_child4, 30.0);
    node_style_set_width(root_child1_child4, 30.0);
    node_style_set_margin(root_child1_child4, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child4, 4);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 50.0);
    node_style_set_margin(root_child2, Edge::Left, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(140.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(330.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(260.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_space_evenly_stretch_does_influence_line_box_dim() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 400.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_padding(root, Edge::Top, 20.0);
    node_style_set_padding(root, Edge::Bottom, 20.0);
    node_style_set_padding(root, Edge::Left, 20.0);
    node_style_set_padding(root, Edge::Right, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 100.0);
    node_style_set_width(root_child0, 100.0);
    node_style_set_margin(root_child0, Edge::Right, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_flex_wrap(root_child1, Wrap::Wrap);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_align_content(root_child1, Align::Stretch);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0, 30.0);
    node_style_set_width(root_child1_child0, 30.0);
    node_style_set_margin(root_child1_child0, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_height(root_child1_child1, 30.0);
    node_style_set_width(root_child1_child1, 30.0);
    node_style_set_margin(root_child1_child1, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child1_child2 = node_new_with_config(config);
    node_style_set_height(root_child1_child2, 30.0);
    node_style_set_width(root_child1_child2, 30.0);
    node_style_set_margin(root_child1_child2, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child2, 2);

    let root_child1_child3 = node_new_with_config(config);
    node_style_set_height(root_child1_child3, 30.0);
    node_style_set_width(root_child1_child3, 30.0);
    node_style_set_margin(root_child1_child3, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child3, 3);

    let root_child1_child4 = node_new_with_config(config);
    node_style_set_height(root_child1_child4, 30.0);
    node_style_set_width(root_child1_child4, 30.0);
    node_style_set_margin(root_child1_child4, Edge::Right, 20.0);
    node_insert_child(root_child1, root_child1_child4, 4);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 50.0);
    node_style_set_margin(root_child2, Edge::Left, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(140.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(330.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(400.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(260.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(170.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child1_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child2));

    assert_float_eq(120.0, node_layout_get_left(root_child1_child3));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child3));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child3));

    assert_float_eq(70.0, node_layout_get_left(root_child1_child4));
    assert_float_eq(50.0, node_layout_get_top(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child4));
    assert_float_eq(30.0, node_layout_get_height(root_child1_child4));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_and_align_items_flex_end_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_style_set_align_self(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(75.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(250.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(75.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(250.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_and_align_items_flex_start_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_style_set_align_self(root_child0, Align::FlexEnd);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(175.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(175.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_and_align_items_center_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);
    node_style_set_align_items(root, Align::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_style_set_align_self(root_child0, Align::FlexEnd);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(38.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(213.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_stretch_and_align_items_stretch_with_flex_wrap() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 50.0);
    node_style_set_width(root_child0, 150.0);
    node_style_set_align_self(root_child0, Align::FlexEnd);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 100.0);
    node_style_set_width(root_child1, 120.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 50.0);
    node_style_set_width(root_child2, 120.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(175.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(125.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(120.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(180.0, node_layout_get_left(root_child2));
    assert_float_eq(175.0, node_layout_get_top(root_child2));
    assert_float_eq(120.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn align_content_normal_stretches_flex_lines() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 60.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
