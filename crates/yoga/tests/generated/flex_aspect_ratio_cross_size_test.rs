use astral_yoga::*;

use crate::support::*;

#[test]
fn aspect_ratio_respects_explicit_height_with_percent_flex_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 180.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0, 25.0);
    node_style_set_min_width(root_child0, 0.0);
    node_style_set_height(root_child0, 40.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(45.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(45.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(180.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(135.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(45.0, node_layout_get_width(root_child0));
    assert_float_eq(40.0, node_layout_get_height(root_child0));

    assert_float_eq(35.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_explicit_width_in_content_sized_root() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 35.0);
    node_style_set_position_percent(root_child0, Edge::Left, 0.0);
    node_style_set_width(root_child0, 40.0);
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
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(35.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(35.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(35.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_stretch_in_nested_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 200.0);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child0, 70.0);
    node_style_set_aspect_ratio(root_child0_child0, 2.0);
    node_style_set_margin(root_child0_child0, Edge::Vertical, 0.0);
    node_style_set_margin(root_child0_child0, Edge::Horizontal, 5.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0_child1, 60.0);
    node_style_set_width_max_content(root_child0_child1);
    node_style_set_aspect_ratio(root_child0_child1, 1.0);
    node_insert_child(root_child0, root_child0_child1, 1);

    let root_child0_child1_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child1_child0, 20.0);
    node_style_set_height(root_child0_child1_child0, 10.0);
    node_insert_child(root_child0_child1, root_child0_child1_child0, 0);

    let root_child0_child2 = node_new_with_config(config);
    node_style_set_width(root_child0_child2, 100.0);
    node_style_set_height(root_child0_child2, 20.0);
    node_insert_child(root_child0, root_child0_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(130.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(200.0, node_layout_get_height(root_child0));

    assert_float_eq(5.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(90.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(60.0, node_layout_get_height(root_child0_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child0_child1_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0_child1_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child1_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child2));
    assert_float_eq(130.0, node_layout_get_top(root_child0_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child0_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_stretch_in_content_sized_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_style_set_margin(root_child0, Edge::Vertical, 2.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 40.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(36.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(40.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(36.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(40.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_stretch_with_wrapping() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(30.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_stretch_when_width_shrinks_to_zero() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 350.0);
    node_style_set_height(root, 350.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0, FlexDirection::Row);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_aspect_ratio(root_child0_child0, 22.0);
    node_style_set_min_width(root_child0_child0, 0.0);
    node_style_set_flex_shrink(root_child0_child0, 3.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_width(root_child0_child0_child0, 10.0);
    node_style_set_height_percent(root_child0_child0_child0, 100.0);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_width(root_child0_child1, 600.0);
    node_style_set_height(root_child0_child1, 23.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(350.0, node_layout_get_width(root));
    assert_float_eq(350.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(350.0, node_layout_get_width(root_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(600.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(350.0, node_layout_get_width(root));
    assert_float_eq(350.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(350.0, node_layout_get_width(root_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0));

    assert_float_eq(350.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(-10.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(-250.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(600.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(23.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_auto_margin_in_wrapping_row() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceBetween);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis(root_child0, 40.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_style_set_margin_auto(root_child0, Edge::Top);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_height(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(40.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(80.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_auto_margin_when_computing_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_style_set_margin_auto(root_child0, Edge::Top);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(100.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(180.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_wrap_when_computing_basis() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 200.0);
    node_style_set_height(root, 100.0);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 30.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(200.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(180.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(30.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn content_box_max_height_with_percent_padding_in_content_sized_column() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_height(root, 200.0);
    node_style_set_max_width(root, 150.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_basis_percent(root_child0, 25.0);
    node_style_set_flex_grow(root_child0, 0.5);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_min_height(root_child0, 0.0);
    node_style_set_max_height(root_child0, 55.0);
    node_style_set_box_sizing(root_child0, BoxSizing::ContentBox);
    node_style_set_padding_percent(root_child0, Edge::Top, 10.0);
    node_style_set_aspect_ratio(root_child0, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 150.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(150.0, node_layout_get_width(root_child0));
    assert_float_eq(70.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(70.0, node_layout_get_top(root_child1));
    assert_float_eq(150.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn aspect_ratio_respects_percent_width_at_measured_cross_size() {
    let config = config_new();
    config_set_errata(config, Errata::NONE);

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_max_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_align_items(root, Align::FlexStart);

    let root_child0 = node_new_with_config(config);
    node_style_set_width_percent(root_child0, 50.0);
    node_style_set_flex_basis(root_child0, 20.0);
    node_style_set_min_height(root_child0, 0.0);
    node_style_set_aspect_ratio(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 10.0);
    node_insert_child(root, root_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(50.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(10.0, node_layout_get_height(root_child1));

    node_free_recursive(root);

    config_free(config);
}
