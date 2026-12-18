use astral_yoga::*;

use crate::support::*;

#[test]
fn fit_content_row_shrinks_wrapping_text() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 40.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_row_shrinks_without_automatic_minimum_sizes() {
    let config = config_new();
    config_set_errata(config, Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 40.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_row_shrinks_inside_padding_and_gap() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_style_set_gap(root_child0, Gutter::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 30.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(65.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(45.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(30.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_row_stops_at_min_content_width() {
    let config = config_new();
    config_set_errata(config, Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_padding(root_child0, Edge::All, 5.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);
    node_set_context(root_child0_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child1, 70.0);
    node_style_set_height(root_child0_child0_child1, 10.0);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 40.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(75.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(-20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(120.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(45.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(30.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(70.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(5.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_row_keeps_stated_widths() {
    let config = config_new();
    config_set_errata(config, Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_width(root_child0_child0, 80.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_width(root_child0_child1, 80.0);
    node_style_set_min_width(root_child0_child1, 0.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(10.0, node_layout_get_height(root));

    assert_float_eq(-60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(160.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(80.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_scroll_row_shrinks_wrapping_text() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_style_set_overflow(root_child0, Overflow::Scroll);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 40.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(30.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_column_keeps_content_height() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 20.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_set_context(root_child0_child1, text_context("bbbb"));
    node_set_measure_func(root_child0_child1, Some(intrinsic_size_measure));

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child2, 1.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_set_context(root_child0_child2, text_context("cccc"));
    node_set_measure_func(root_child0_child2, Some(intrinsic_size_measure));
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn fit_content_row_in_row_has_max_content_flex_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_insert_child(root_child0, root_child0_child0, 0);
    node_set_context(root_child0_child0, text_context("aaaa bbbb cccc"));
    node_set_measure_func(root_child0_child0, Some(intrinsic_size_measure));

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 40.0);
    node_style_set_height(root_child0_child1, 10.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(140.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(140.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(-80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(180.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(140.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(40.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}
