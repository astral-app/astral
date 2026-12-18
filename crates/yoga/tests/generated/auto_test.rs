use astral_yoga::*;

use crate::support::*;

#[test]
fn auto_width() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width_auto(root);
    node_style_set_height(root, 50.0);
    node_style_set_flex_direction(root, FlexDirection::Row);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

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

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(150.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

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

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_height() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height_auto(root);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_flex_basis() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_flex_basis_auto(root);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 50.0);
    node_style_set_height(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);

    let root_child1 = node_new_with_config(config);
    node_style_set_width(root_child1, 50.0);
    node_style_set_height(root_child1, 50.0);
    node_insert_child(root, root_child1, 1);

    let root_child2 = node_new_with_config(config);
    node_style_set_width(root_child2, 50.0);
    node_style_set_height(root_child2, 50.0);
    node_insert_child(root, root_child2, 2);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(150.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(50.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child1));
    assert_float_eq(50.0, node_layout_get_top(root_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child1));
    assert_float_eq(50.0, node_layout_get_height(root_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child2));
    assert_float_eq(100.0, node_layout_get_top(root_child2));
    assert_float_eq(50.0, node_layout_get_width(root_child2));
    assert_float_eq(50.0, node_layout_get_height(root_child2));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_position() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_position_auto(root_child0, Edge::Right);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(25.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}

#[test]
fn auto_margin() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 50.0);
    node_style_set_height(root, 50.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_width(root_child0, 25.0);
    node_style_set_height(root_child0, 25.0);
    node_style_set_margin_auto(root_child0, Edge::Left);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(25.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(50.0, node_layout_get_width(root));
    assert_float_eq(50.0, node_layout_get_height(root));

    assert_float_eq(25.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(25.0, node_layout_get_width(root_child0));
    assert_float_eq(25.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}
