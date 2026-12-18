use astral_yoga::*;

use crate::support::*;

#[test]
fn auto_min_size_overflow_hidden_item_shrinks_past_content() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_overflow(root_child0, Overflow::Hidden);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 120.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 10.0);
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

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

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

    assert_float_eq(-60.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_overflow_clip_item_keeps_content_size() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_overflow(root_child0, Overflow::Clip);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 120.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(-20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_min_height_zero_item_shrinks_past_content() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_min_height(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 120.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_item_keeps_padding_and_border() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis(root_child0, 80.0);
    node_style_set_height(root_child0, 10.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 20.0);
    node_style_set_border(root_child0, Edge::Vertical, 0.0);
    node_style_set_border(root_child0, Edge::Horizontal, 5.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 90.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_child_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 60.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_style_set_margin(root_child0_child0, Edge::Vertical, 0.0);
    node_style_set_margin(root_child0_child0, Edge::Horizontal, 5.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child1, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 30.0);
    node_style_set_height(root_child0_child1_child0, 10.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(35.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(-80.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_child_height() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 60.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 40.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 180.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(100.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_widest_child_of_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 60.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(140.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(10.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(-40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_item_width_larger_than_content() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_width(root_child0, 80.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 30.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 90.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(90.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_width_larger_than_content() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_width(root_child0_child0, 100.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(100.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-80.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_width_smaller_than_content() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_width(root_child0_child0, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 50.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 190.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(190.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(180.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(190.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_min_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_min_width(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_max_width(root_child0_child0, 40.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 80.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(160.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-40.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_percent_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_width_percent(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 30.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(170.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(15.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(15.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-15.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_content_box_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_box_sizing(root_child0_child0, BoxSizing::ContentBox);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_style_set_padding(root_child0_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0_child0, Edge::Horizontal, 8.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(66.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(66.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(66.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(134.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(66.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(66.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-46.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_padding_exceeds_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 10.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_style_set_padding(root_child0_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0_child0, Edge::Horizontal, 20.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(160.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_aspect_ratio() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_aspect_ratio(root_child0_child0, 2.0);
    node_style_set_height(root_child0_child0, 30.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 16.0);
    node_style_set_height(root_child0_child0_child0, 16.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(140.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(44.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_child_aspect_ratio_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_align_items(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_aspect_ratio(root_child0_child0, 2.0);
    node_style_set_width(root_child0_child0, 120.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 16.0);
    node_style_set_height(root_child0_child0_child0, 16.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 180.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0));

    assert_float_eq(-20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(104.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(16.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(60.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_content_of_overflow_hidden_child() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 5.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_overflow(root_child0_child0, Overflow::Hidden);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 120.0);
    node_style_set_height(root_child0_child0_child0, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 40.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(130.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(-30.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_column_gaps() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_gap(root_child0, Gutter::All, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 30.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 30.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 30.0);
    node_style_set_height(root_child0_child2, 10.0);
    node_insert_child(root_child0, root_child0_child2, 2);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(130.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(100.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    assert_float_eq(-110.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_counts_row_gaps() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_gap(root_child0, Gutter::Row, 20.0);
    node_style_set_gap(root_child0, Gutter::Column, 5.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 30.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_height(root_child0_child1, 30.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 180.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(80.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(80.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_gaps_skip_cross_axis_and_absolute_children() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_gap(root_child0, Gutter::All, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 50.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_direction(root_child1, FlexDirection::Row);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_gap(root_child1, Gutter::All, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child1_child0, 30.0);
    node_style_set_height(root_child1_child0, 10.0);
    node_insert_child(root_child1, root_child1_child0, 0);

    let root_child1_child1 = node_new_with_config(config);
    node_style_set_position_type(root_child1_child1, PositionType::Absolute);
    node_style_set_position(root_child1_child1, Edge::Left, 0.0);
    node_style_set_position(root_child1_child1, Edge::Top, 0.0);
    node_style_set_width(root_child1_child1, 30.0);
    node_style_set_height(root_child1_child1, 10.0);
    node_insert_child(root_child1, root_child1_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 180.0);
    node_style_set_height(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(180.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(120.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child1_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1_child1));

    assert_float_eq(-60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(180.0, node_layout_get_width(root_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_percent_gap_counts_as_zero() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_gap_percent(root_child0, Gutter::Column, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 30.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 30.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(36.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(140.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-6.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(-40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_wrapping_row_counts_widest_child() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_gap(root_child0, Gutter::All, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 50.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 60.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_style_set_margin(root_child0_child1, Edge::Vertical, 0.0);
    node_style_set_margin(root_child0_child1, Edge::Horizontal, 5.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 180.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(130.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(-50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(180.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_wrapping_column_counts_all_children() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_style_set_align_content(root_child0, Align::FlexStart);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 20.0);
    node_style_set_height(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 20.0);
    node_style_set_height(root_child0_child1, 60.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 180.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(110.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(110.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(110.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(110.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(180.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_keeps_wrapped_lines() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_nested_text_keeps_wrapped_lines() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_margin(root_child0_child0, Edge::Bottom, 5.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(35.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(35.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_wraps_inside_margin_and_padding() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_margin(root_child0, Edge::Vertical, 0.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 10.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 20.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_wraps_at_stated_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 5.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(55.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(55.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_wraps_at_stated_content_box_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_width(root_child0, 90.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 20.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 15.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(15.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(130.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(15.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_wraps_inside_padded_parent() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 110.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_padding(root_child0, Edge::Vertical, 0.0);
    node_style_set_padding(root_child0, Edge::Horizontal, 30.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(110.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(110.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(110.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(110.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_percent_margin_resolves_against_parent_content_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_padding(root_child0, Edge::Left, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_height(root_child0_child0, 10.0);
    node_style_set_margin_percent(root_child0_child0, Edge::Top, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(15.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(25.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_fits_wider_parent() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 15.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0, 200.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_set_context(root_child0_child0_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0_child0_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(-150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_fits_min_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 15.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_min_width(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(-150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_wraps_at_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_max_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);
    node_set_context(root_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(150.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_below_row_wraps_at_max_width() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_max_width(root_child0_child0, 50.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_below_row_is_not_wrapped() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 15.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0, FlexDirection::Row);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );
    node_set_context(
        root_child0_child0_child0_child0,
        text_context("aaaa aaaa aaaa"),
    );
    node_set_measure_func(
        root_child0_child0_child0_child0,
        Some(intrinsic_size_measure),
    );

    let root_child0_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0_child1, 200.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child1,
        1,
    );

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        200.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        200.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-150.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        200.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        10.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child0_child0_child1));
    assert_float_eq(
        200.0,
        node_layout_get_width(root_child0_child0_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_min_size_text_in_wrapping_column_keeps_wrapped_lines() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 15.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_wrap(root_child0, Wrap::Wrap);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa aaaa aaaa"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 200.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(15.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(-150.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-150.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
