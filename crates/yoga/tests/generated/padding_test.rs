use astral_yoga::*;

use crate::support::*;

#[test]
fn padding_no_size() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_padding(root, Edge::All, 10.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(20.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn padding_container_match_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_padding(root, Edge::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(30.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(30.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn padding_flex_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn padding_stretch_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn padding_center_child() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::Start, 10.0);
    node_style_set_padding(root, Edge::End, 20.0);
    node_style_set_padding(root, Edge::Bottom, 20.0);
    node_style_set_align_items(root, Align::Center);
    node_style_set_justify_content(root, Justify::Center);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(35.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(35.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn child_with_padding_align_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_justify_content(root, Justify::FlexEnd);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_padding(root_child0, Edge::All, 20.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn physical_and_relative_edge_defined() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 200.0);
    node_style_set_padding(root, Edge::Left, 20.0);
    node_style_set_padding(root, Edge::End, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 100.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}
