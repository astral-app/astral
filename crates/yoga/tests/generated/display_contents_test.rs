use astral_yoga::*;

use crate::support::*;

#[test]
fn test1() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_flex_direction(root, FlexDirection::Row);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 100.0);
    node_style_set_height(root, 100.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_display(root_child0, Display::Contents);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child0, 1.0);
    node_style_set_flex_shrink(root_child0_child0, 1.0);
    node_style_set_flex_basis_percent(root_child0_child0, 0.0);
    node_style_set_height(root_child0_child0, 10.0);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child1 = node_new_with_config(config);
    node_style_set_flex_grow(root_child0_child1, 1.0);
    node_style_set_flex_shrink(root_child0_child1, 1.0);
    node_style_set_flex_basis_percent(root_child0_child1, 0.0);
    node_style_set_height(root_child0_child1, 20.0);
    node_insert_child(root_child0, root_child0_child1, 1);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(100.0, node_layout_get_width(root));
    assert_float_eq(100.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(0.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    assert_float_eq(50.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(10.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child1));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child1));
    assert_float_eq(50.0, node_layout_get_width(root_child0_child1));
    assert_float_eq(20.0, node_layout_get_height(root_child0_child1));

    node_free_recursive(root);

    config_free(config);
}
