use astral_yoga::*;

use crate::support::*;

#[test]
fn box_sizing_content_box_simple() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_border(root, Edge::All, 10.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(130.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(130.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_simple() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_border(root, Edge::All, 10.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height_percent(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 4.0);
    node_style_set_border(root_child0, Edge::All, 16.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_height_percent(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 4.0);
    node_style_set_border(root_child0, Edge::All, 16.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_absolute() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 12.0);
    node_style_set_border(root_child0, Edge::All, 8.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_absolute() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height_percent(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 12.0);
    node_style_set_border(root_child0, Edge::All, 8.0);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_containing_block() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 12.0);
    node_style_set_border(root, Edge::All, 8.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Static);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height_percent(root_child0_child0, 25.0);
    node_style_set_position_type(root_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(31.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(140.0, node_layout_get_width(root));
    assert_float_eq(140.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(31.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_containing_block() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 12.0);
    node_style_set_border(root, Edge::All, 8.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_position_type(root_child0, PositionType::Static);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height_percent(root_child0_child0, 25.0);
    node_style_set_position_type(root_child0_child0, PositionType::Absolute);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(21.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_padding_only() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(110.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(110.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_padding_only_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 150.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 75.0);
    node_style_set_padding_percent(root_child0, Edge::All, 10.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(95.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(95.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_padding_only() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_padding_only_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 150.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 75.0);
    node_style_set_padding_percent(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(75.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_border_only() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::All, 10.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(120.0, node_layout_get_width(root));
    assert_float_eq(120.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_border_only_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_border_only() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::All, 10.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_border_only_percent() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_no_padding_no_border() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_no_padding_no_border() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_border(root, Edge::All, 10.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 25.0);
    node_style_set_height(root_child2, 25.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 25.0);
    node_style_set_height(root_child3, 25.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(130.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(15.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(15.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(15.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(130.0, node_layout_get_width(root));
    assert_float_eq(130.0, node_layout_get_height(root));

    assert_float_eq(90.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(90.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(90.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_children() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 5.0);
    node_style_set_border(root, Edge::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 25.0);
    node_style_set_height(root_child2, 25.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 25.0);
    node_style_set_height(root_child3, 25.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(15.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(15.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(15.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_siblings() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_style_set_box_sizing(root_child1, BoxSizing::ContentBox);
    node_style_set_padding(root_child1, Edge::All, 10.0);
    node_style_set_border(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 25.0);
    node_style_set_height(root_child2, 25.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 25.0);
    node_style_set_height(root_child3, 25.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(65.0, node_layout_get_width(root_child1));
    assert_float_eq(65.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(90.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(115.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(75.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(35.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(65.0, node_layout_get_width(root_child1));
    assert_float_eq(65.0, node_layout_get_height(root_child1));

    assert_float_eq(75.0, node_layout_get_left(root_child2));
    assert_float_eq(90.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(75.0, node_layout_get_left(root_child3));
    assert_float_eq(115.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_siblings() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_style_set_padding(root_child1, Edge::All, 10.0);
    node_style_set_border(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 25.0);
    node_style_set_height(root_child2, 25.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 25.0);
    node_style_set_height(root_child3, 25.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(75.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(75.0, node_layout_get_left(root_child2));
    assert_float_eq(65.0, node_layout_get_top(root_child2));
    assert_float_eq(25.0, node_layout_get_width(root_child2));
    assert_float_eq(25.0, node_layout_get_height(root_child2));

    assert_float_eq(75.0, node_layout_get_left(root_child3));
    assert_float_eq(90.0, node_layout_get_top(root_child3));
    assert_float_eq(25.0, node_layout_get_width(root_child3));
    assert_float_eq(25.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_max_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_max_width(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_max_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_max_width(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_max_height(root_child0, 50.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_max_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_max_height(root_child0, 50.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_min_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_min_width(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(65.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(65.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_min_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_min_width(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_min_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_min_height(root_child0, 50.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(90.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_min_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_min_height(root_child0, 50.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 15.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 25.0);
    node_style_set_height(root_child1, 25.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(75.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(25.0, node_layout_get_width(root_child1));
    assert_float_eq(25.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_no_height_no_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 2.0);
    node_style_set_border(root_child0, Edge::All, 7.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(18.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(18.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_no_height_no_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_padding(root_child0, Edge::All, 2.0);
    node_style_set_border(root_child0, Edge::All, 7.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(18.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(18.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_nested() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_style_set_padding(root, Edge::All, 15.0);
    node_style_set_border(root, Edge::All, 3.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 2.0);
    node_style_set_border(root_child0, Edge::All, 7.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_height(root_child0_child0, 5.0);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0_child0, Edge::All, 1.0);
    node_style_set_border(root_child0_child0, Edge::All, 2.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(136.0, node_layout_get_width(root));
    assert_float_eq(136.0, node_layout_get_height(root));

    assert_float_eq(18.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0));
    assert_float_eq(38.0, node_layout_get_height(root_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(11.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(136.0, node_layout_get_width(root));
    assert_float_eq(136.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0));
    assert_float_eq(38.0, node_layout_get_height(root_child0));

    assert_float_eq(13.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(11.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_nested() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 15.0);
    node_style_set_border(root, Edge::All, 3.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_padding(root_child0, Edge::All, 2.0);
    node_style_set_border(root_child0, Edge::All, 7.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_height(root_child0_child0, 5.0);
    node_style_set_padding(root_child0_child0, Edge::All, 1.0);
    node_style_set_border(root_child0_child0, Edge::All, 2.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(18.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(6.0, node_layout_get_height(root_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(62.0, node_layout_get_left(root_child0));
    assert_float_eq(18.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(1.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(6.0, node_layout_get_height(root_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_nested_alternating() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_style_set_padding(root, Edge::All, 3.0);
    node_style_set_border(root, Edge::All, 2.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_style_set_height(root_child0, 40.0);
    node_style_set_padding(root_child0, Edge::All, 8.0);
    node_style_set_border(root_child0, Edge::All, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 25.0);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0_child0, Edge::All, 3.0);
    node_style_set_border(root_child0_child0, Edge::All, 6.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 5.0);
    node_style_set_padding(root_child0_child0_child0, Edge::All, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::All, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(110.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(43.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(5.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(110.0, node_layout_get_height(root));

    assert_float_eq(65.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(-8.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(38.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(43.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(19.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(5.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_nested_alternating() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::All, 3.0);
    node_style_set_border(root, Edge::All, 2.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 40.0);
    node_style_set_height(root_child0, 40.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::All, 8.0);
    node_style_set_border(root_child0, Edge::All, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 25.0);
    node_style_set_padding(root_child0_child0, Edge::All, 3.0);
    node_style_set_border(root_child0_child0, Edge::All, 6.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 5.0);
    node_style_set_box_sizing(root_child0_child0_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0_child0_child0, Edge::All, 1.0);
    node_style_set_border(root_child0_child0_child0, Edge::All, 1.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(9.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(14.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_height(root_child0_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(35.0, node_layout_get_left(root_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-3.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(14.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(9.0, node_layout_get_height(root_child0_child0_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_flex_basis_row() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_flex_basis_column() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 50.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_border(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_padding_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::Start, 5.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_padding_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::Start, 5.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_padding_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::End, 5.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_padding_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_padding(root, Edge::End, 5.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_border_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::Start, 5.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_border_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::Start, 5.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_content_box_border_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::End, 5.0);
    node_style_set_box_sizing(root, BoxSizing::ContentBox);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(105.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn box_sizing_border_box_border_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_border(root, Edge::End, 5.0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    node_free_recursive(root);

    config_free(config);
}
