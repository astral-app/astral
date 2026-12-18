use astral_yoga::*;

use crate::support::*;

#[test]
fn zero_aspect_ratio_behaves_like_auto() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_width(root, 300.0);
    node_style_set_height(root, 300.0);

    let root_child0 = node_new_with_config(config);
    node_style_set_aspect_ratio(root_child0, 0.0);
    node_style_set_width(root_child0, 50.0);
    node_insert_child(root, root_child0, 0);
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(300.0, node_layout_get_width(root));
    assert_float_eq(300.0, node_layout_get_height(root));

    assert_float_eq(250.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(50.0, node_layout_get_width(root_child0));
    assert_float_eq(0.0, node_layout_get_height(root_child0));

    node_free_recursive(root);

    config_free(config);
}
