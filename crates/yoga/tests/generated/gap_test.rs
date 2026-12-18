use astral_yoga::*;

use crate::support::*;

#[test]
fn column_gap_flexible() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 80.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis_percent(root_child2, 0.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_inflexible() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 80.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_mixed_flexible() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 80.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_child_margins() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 80.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_style_set_margin(root_child0, Edge::Horizontal, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_style_set_margin(root_child1, Edge::Horizontal, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis_percent(root_child2, 0.0);
    node_style_set_margin(root_child2, Edge::Horizontal, 15.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(2.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(2.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(26.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(2.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(63.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(2.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(76.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(2.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(52.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(2.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(15.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(2.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_row_gap_wrapping() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 80.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);

    let root_child6 = node_new_with_config(config);
    node_style_set_width(root_child6, 20.0);
    node_style_set_height(root_child6, 20.0);
    node_insert_child(root, root_child6, 6);

    let root_child7 = node_new_with_config(config);
    node_style_set_width(root_child7, 20.0);
    node_style_set_height(root_child7, 20.0);
    node_insert_child(root, root_child7, 7);

    let root_child8 = node_new_with_config(config);
    node_style_set_width(root_child8, 20.0);
    node_style_set_height(root_child8, 20.0);
    node_insert_child(root, root_child8, 8);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(40.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    assert_float_eq(0.0, node_layout_get_left(root_child6));
    assert_float_eq(80.0, node_layout_get_top(root_child6));
    assert_float_eq(20.0, node_layout_get_width(root_child6));
    assert_float_eq(20.0, node_layout_get_height(root_child6));

    assert_float_eq(30.0, node_layout_get_left(root_child7));
    assert_float_eq(80.0, node_layout_get_top(root_child7));
    assert_float_eq(20.0, node_layout_get_width(root_child7));
    assert_float_eq(20.0, node_layout_get_height(root_child7));

    assert_float_eq(60.0, node_layout_get_left(root_child8));
    assert_float_eq(80.0, node_layout_get_top(root_child8));
    assert_float_eq(20.0, node_layout_get_width(root_child8));
    assert_float_eq(20.0, node_layout_get_height(root_child8));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(0.0, node_layout_get_left(root_child5));
    assert_float_eq(40.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    assert_float_eq(60.0, node_layout_get_left(root_child6));
    assert_float_eq(80.0, node_layout_get_top(root_child6));
    assert_float_eq(20.0, node_layout_get_width(root_child6));
    assert_float_eq(20.0, node_layout_get_height(root_child6));

    assert_float_eq(30.0, node_layout_get_left(root_child7));
    assert_float_eq(80.0, node_layout_get_top(root_child7));
    assert_float_eq(20.0, node_layout_get_width(root_child7));
    assert_float_eq(20.0, node_layout_get_height(root_child7));

    assert_float_eq(0.0, node_layout_get_left(root_child8));
    assert_float_eq(80.0, node_layout_get_top(root_child8));
    assert_float_eq(20.0, node_layout_get_width(root_child8));
    assert_float_eq(20.0, node_layout_get_height(root_child8));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_start_index() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 80.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_style_set_position_type(root_child0, PositionType::Absolute);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(30.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(60.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(20.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(30.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexStart);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::Center);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(70.0, node_layout_get_left(root_child2));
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
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::FlexEnd);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(20.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(60.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_space_between() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceBetween);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(80.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceAround);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(3.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(77.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(77.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(3.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_justify_space_evenly() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_justify_content(root, Justify::SpaceEvenly);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(5.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(75.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(75.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(5.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_flex_start() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::FlexStart);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(40.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(40.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(40.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(40.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_center() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::Center);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(60.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(20.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(20.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(60.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(60.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(60.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_flex_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::FlexEnd);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(80.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(40.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(40.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(40.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(80.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_space_between() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceBetween);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(80.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(80.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(80.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(80.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_space_around() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_align_content(root, Align::SpaceAround);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_style_set_height(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_style_set_height(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_style_set_height(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_style_set_height(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_style_set_height(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(70.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(70.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(70.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(20.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(10.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(20.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(70.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(20.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(70.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(20.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(70.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(20.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_wrap_align_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_gap(root, Gutter::Column, 5.0);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_min_width(root_child0, 60.0);
    node_style_set_flex_grow(root_child0, 1.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_min_width(root_child1, 60.0);
    node_style_set_flex_grow(root_child1, 1.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_min_width(root_child2, 60.0);
    node_style_set_flex_grow(root_child2, 1.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_min_width(root_child3, 60.0);
    node_style_set_flex_grow(root_child3, 1.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_min_width(root_child4, 60.0);
    node_style_set_flex_grow(root_child4, 1.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(71.0, node_layout_get_width(root_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0));

    assert_float_eq(76.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(72.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    assert_float_eq(153.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(71.0, node_layout_get_width(root_child2));
    assert_float_eq(150.0, node_layout_get_height(root_child2));

    assert_float_eq(229.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(71.0, node_layout_get_width(root_child3));
    assert_float_eq(150.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(150.0, node_layout_get_top(root_child4));
    assert_float_eq(300.0, node_layout_get_width(root_child4));
    assert_float_eq(150.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(229.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(71.0, node_layout_get_width(root_child0));
    assert_float_eq(150.0, node_layout_get_height(root_child0));

    assert_float_eq(153.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(71.0, node_layout_get_width(root_child1));
    assert_float_eq(150.0, node_layout_get_height(root_child1));

    assert_float_eq(76.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(72.0, node_layout_get_width(root_child2));
    assert_float_eq(150.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(0.0, node_layout_get_top(root_child3));
    assert_float_eq(71.0, node_layout_get_width(root_child3));
    assert_float_eq(150.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(150.0, node_layout_get_top(root_child4));
    assert_float_eq(300.0, node_layout_get_width(root_child4));
    assert_float_eq(150.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn column_gap_determines_parent_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_height(root, 100.0);
    node_style_set_gap(root, Gutter::Column, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(20.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(50.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(80.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(70.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_align_items_stretch() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);
    node_style_set_align_content(root, Align::Stretch);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(90.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(90.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(110.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(90.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(90.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(110.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(90.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(90.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(90.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(90.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(110.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(90.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(110.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(90.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(110.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(90.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_align_items_end() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);
    node_style_set_gap(root, Gutter::Column, 10.0);
    node_style_set_gap(root, Gutter::Row, 20.0);
    node_style_set_align_items(root, Align::FlexEnd);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 20.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 20.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 20.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 20.0);
    node_insert_child(root, root_child4, 4);

    let root_child5 = node_new_with_config(config);
    node_style_set_width(root_child5, 20.0);
    node_insert_child(root, root_child5, 5);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(30.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(60.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(0.0, node_layout_get_left(root_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(0.0, node_layout_get_height(root_child3));

    assert_float_eq(30.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    assert_float_eq(60.0, node_layout_get_left(root_child5));
    assert_float_eq(20.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(0.0, node_layout_get_height(root_child5));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(80.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(20.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(20.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(20.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(20.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    assert_float_eq(80.0, node_layout_get_left(root_child3));
    assert_float_eq(20.0, node_layout_get_top(root_child3));
    assert_float_eq(20.0, node_layout_get_width(root_child3));
    assert_float_eq(0.0, node_layout_get_height(root_child3));

    assert_float_eq(50.0, node_layout_get_left(root_child4));
    assert_float_eq(20.0, node_layout_get_top(root_child4));
    assert_float_eq(20.0, node_layout_get_width(root_child4));
    assert_float_eq(0.0, node_layout_get_height(root_child4));

    assert_float_eq(20.0, node_layout_get_left(root_child5));
    assert_float_eq(20.0, node_layout_get_top(root_child5));
    assert_float_eq(20.0, node_layout_get_width(root_child5));
    assert_float_eq(0.0, node_layout_get_height(root_child5));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_column_child_margins() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);
    node_style_set_gap(root, Gutter::Row, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_style_set_margin(root_child0, Edge::Vertical, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_style_set_margin(root_child1, Edge::Vertical, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis_percent(root_child2, 0.0);
    node_style_set_margin(root_child2, Edge::Vertical, 15.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(42.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(66.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(42.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(143.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(42.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(42.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(66.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(42.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(143.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(42.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_row_wrap_child_margins() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_flex_wrap(root, Wrap::Wrap);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 200.0);
    node_style_set_gap(root, Gutter::Row, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 60.0);
    node_style_set_margin(root_child0, Edge::Vertical, 2.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 60.0);
    node_style_set_margin(root_child1, Edge::Vertical, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 60.0);
    node_style_set_margin(root_child2, Edge::Vertical, 15.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(24.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(59.0, node_layout_get_top(root_child2));
    assert_float_eq(60.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(200.0, node_layout_get_height(root));

    assert_float_eq(40.0, node_layout_get_left(root_child0));
    assert_float_eq(2.0, node_layout_get_top(root_child0));
    assert_float_eq(60.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(24.0, node_layout_get_top(root_child1));
    assert_float_eq(60.0, node_layout_get_width(root_child1));
    assert_float_eq(0.0, node_layout_get_height(root_child1));

    assert_float_eq(40.0, node_layout_get_left(root_child2));
    assert_float_eq(59.0, node_layout_get_top(root_child2));
    assert_float_eq(60.0, node_layout_get_width(root_child2));
    assert_float_eq(0.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_determines_parent_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_gap(root, Gutter::Row, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_height(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_height(root_child1, 20.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_height(root_child2, 30.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(80.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(20.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(50.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(30.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 700.0);
    node_style_set_padding(root, Edge::All, 10.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(138.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(138.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(10.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(62.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(190.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(62.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(190.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_determines_parent_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(130.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(130.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(200.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(200.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(100.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(200.0, node_layout_get_left(root_child4));
    assert_float_eq(200.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_both_content_padding_and_item_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 700.0);
    node_style_set_padding(root, Edge::All, 10.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_style_set_padding(root_child0, Edge::All, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_style_set_padding(root_child1, Edge::All, 10.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_style_set_padding(root_child2, Edge::All, 10.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_style_set_padding(root_child3, Edge::All, 10.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_style_set_padding(root_child4, Edge::All, 10.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(138.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(138.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(10.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(62.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(190.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(62.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(190.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_both_content_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 700.0);
    node_style_set_padding(root, Edge::All, 10.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(138.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(138.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(10.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(62.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(190.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(62.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(190.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_content_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 700.0);
    node_style_set_margin(root, Edge::All, 10.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(10.0, node_layout_get_left(root));
    assert_float_eq(10.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(130.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(170.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(130.0, node_layout_get_left(root_child3));
    assert_float_eq(170.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(0.0, node_layout_get_left(root_child4));
    assert_float_eq(340.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(10.0, node_layout_get_left(root));
    assert_float_eq(10.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(200.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(70.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(200.0, node_layout_get_left(root_child2));
    assert_float_eq(170.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(70.0, node_layout_get_left(root_child3));
    assert_float_eq(170.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(200.0, node_layout_get_left(root_child4));
    assert_float_eq(340.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_content_margin_and_padding() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 700.0);
    node_style_set_margin(root, Edge::All, 10.0);
    node_style_set_padding(root, Edge::All, 10.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);
    node_style_set_flex_wrap(root, Wrap::Wrap);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 100.0);
    node_style_set_height(root_child0, 100.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 100.0);
    node_style_set_height(root_child1, 100.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 100.0);
    node_style_set_height(root_child2, 100.0);
    node_insert_child(root, root_child2, 2);

    let root_child3 = node_new_with_config(config);
    node_style_set_width(root_child3, 100.0);
    node_style_set_height(root_child3, 100.0);
    node_insert_child(root, root_child3, 3);

    let root_child4 = node_new_with_config(config);
    node_style_set_width(root_child4, 100.0);
    node_style_set_height(root_child4, 100.0);
    node_insert_child(root, root_child4, 4);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(10.0, node_layout_get_left(root));
    assert_float_eq(10.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(10.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(138.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(10.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(138.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(10.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(10.0, node_layout_get_left(root));
    assert_float_eq(10.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(700.0, node_layout_get_height(root));

    assert_float_eq(190.0, node_layout_get_left(root_child0));
    assert_float_eq(10.0, node_layout_get_top(root_child0));
    assert_float_eq(100.0, node_layout_get_width(root_child0));
    assert_float_eq(100.0, node_layout_get_height(root_child0));

    assert_float_eq(62.0, node_layout_get_left(root_child1));
    assert_float_eq(10.0, node_layout_get_top(root_child1));
    assert_float_eq(100.0, node_layout_get_width(root_child1));
    assert_float_eq(100.0, node_layout_get_height(root_child1));

    assert_float_eq(190.0, node_layout_get_left(root_child2));
    assert_float_eq(178.0, node_layout_get_top(root_child2));
    assert_float_eq(100.0, node_layout_get_width(root_child2));
    assert_float_eq(100.0, node_layout_get_height(root_child2));

    assert_float_eq(62.0, node_layout_get_left(root_child3));
    assert_float_eq(178.0, node_layout_get_top(root_child3));
    assert_float_eq(100.0, node_layout_get_width(root_child3));
    assert_float_eq(100.0, node_layout_get_height(root_child3));

    assert_float_eq(190.0, node_layout_get_left(root_child4));
    assert_float_eq(346.0, node_layout_get_top(root_child4));
    assert_float_eq(100.0, node_layout_get_width(root_child4));
    assert_float_eq(100.0, node_layout_get_height(root_child4));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_flexible_content() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0, 1.0);
    node_style_set_flex_shrink(root_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0, 0.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_flex_grow(root_child2, 1.0);
    node_style_set_flex_shrink(root_child2, 1.0);
    node_style_set_flex_basis_percent(root_child2, 0.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(110.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(300.0, node_layout_get_height(root_child1));

    assert_float_eq(220.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2));
    assert_float_eq(300.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(220.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(80.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(110.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(80.0, node_layout_get_width(root_child1));
    assert_float_eq(300.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(80.0, node_layout_get_width(root_child2));
    assert_float_eq(300.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn row_gap_percent_wrapping_with_mixed_flexible_content() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);
    node_style_set_gap_percent(root, Gutter::All, 10.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 10.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child1, 1.0);
    node_style_set_flex_shrink(root_child1, 1.0);
    node_style_set_flex_basis_percent(root_child1, 0.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width_percent(root_child2, 10.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(40.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(300.0, node_layout_get_height(root_child1));

    assert_float_eq(270.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(300.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(290.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(10.0, node_layout_get_width(root_child0));
    assert_float_eq(300.0, node_layout_get_height(root_child0));

    assert_float_eq(60.0, node_layout_get_left(root_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child1));
    assert_float_eq(200.0, node_layout_get_width(root_child1));
    assert_float_eq(300.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(0.0, node_layout_get_top(root_child2));
    assert_float_eq(30.0, node_layout_get_width(root_child2));
    assert_float_eq(300.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}
