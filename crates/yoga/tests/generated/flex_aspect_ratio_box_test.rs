use astral_yoga::*;

use crate::support::*;

#[test]
fn content_box_ratio_transfers_flexed_height_to_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding_percent(root_child0, Edge::Top, 50.0);
    node_style_set_padding_percent(root_child0, Edge::Left, 10.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_ratio_transfers_flexed_height_in_content_sized_root() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0, Edge::Top, 10.0);
    node_style_set_padding(root_child0, Edge::Left, 10.0);
    node_style_set_position_percent(root_child0, Edge::Left, 0.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_ratio_transfers_definite_height_to_row_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 30.0);
    node_style_set_padding(root_child0, Edge::Vertical, 5.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 10.0);
    node_style_set_border(root_child0, Edge::All, 1.0);
    node_style_set_margin(root_child0, Edge::Vertical, 2.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 4.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(46.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(82.0, node_layout_get_width(root_child0));
    assert_float_eq(42.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(46.0, node_layout_get_height(root));

    assert_float_eq(114.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(82.0, node_layout_get_width(root_child0));
    assert_float_eq(42.0, node_layout_get_height(root_child0));

    assert_float_eq(90.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_ratio_transfers_flexed_width_to_height_in_nested_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 160.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 60.0);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_padding(root_child0_child0, Edge::Vertical, 5.0);
    node_style_set_padding(root_child0_child0, Edge::Horizontal, 10.0);
    node_style_set_border(root_child0_child0, Edge::All, 1.0);
    node_style_set_margin(root_child0_child0, Edge::Vertical, 2.0);
    node_style_set_margin(root_child0_child0, Edge::Horizontal, 4.0);
    node_style_set_aspect_ratio(root_child0_child0, 2.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(160.0, node_layout_get_width(root));
    assert_float_eq(56.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(56.0, node_layout_get_height(root_child0));

    assert_float_eq(4.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(110.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(160.0, node_layout_get_width(root));
    assert_float_eq(56.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(56.0, node_layout_get_height(root_child0));

    assert_float_eq(54.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(102.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(52.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_ratio_transfers_stretched_height_to_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 60.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_padding(root_child0, Edge::Vertical, 5.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 10.0);
    node_style_set_margin(root_child0, Edge::Vertical, 2.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 4.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(4.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(112.0, node_layout_get_width(root_child0));
    assert_float_eq(56.0, node_layout_get_height(root_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(60.0, node_layout_get_height(root));

    assert_float_eq(84.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(112.0, node_layout_get_width(root_child0));
    assert_float_eq(56.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_ratio_transfers_bounded_height_to_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_height(root_child0, 40.0);
    node_style_set_max_height(root_child0, 20.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_style_set_padding(root_child0, Edge::Vertical, 1.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 100.0);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_align_items(root_child1, Align::FlexStart);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child1_child0, 100.0);
    node_style_set_flex_shrink(root_child1_child0, 1.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child1_child0_child0, 100.0);
    node_style_set_max_height_percent(root_child1_child0_child0, 50.0);
    node_style_set_aspect_ratio(root_child1_child0_child0, 1.0);
    node_style_set_box_sizing(root_child1_child0_child0, BoxSizing::ContentBox);
    node_insert_child(root_child1_child0, root_child1_child0_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(22.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(-60.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child1_child0_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child1_child0_child0));

    node_free_recursive(root);

    config_free(config);
}
