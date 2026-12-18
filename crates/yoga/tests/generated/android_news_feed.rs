use astral_yoga::*;

use crate::support::*;

#[test]
fn android_news_feed() {
    let config = config_new();

    let root = node_new_with_config(config);
    node_style_set_position_type(root, PositionType::Absolute);
    node_style_set_align_content(root, Align::Stretch);
    node_style_set_width(root, 1080.0);

    let root_child0 = node_new_with_config(config);
    node_insert_child(root, root_child0, 0);

    let root_child0_child0 = node_new_with_config(config);
    node_style_set_align_content(root_child0_child0, Align::Stretch);
    node_insert_child(root_child0, root_child0_child0, 0);

    let root_child0_child0_child0 = node_new_with_config(config);
    node_style_set_align_content(root_child0_child0_child0, Align::Stretch);
    node_insert_child(root_child0_child0, root_child0_child0_child0, 0);

    let root_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0_child0_child0_child0, Align::FlexStart);
    node_style_set_align_content(root_child0_child0_child0_child0, Align::Stretch);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Top, 24.0);
    node_style_set_margin(root_child0_child0_child0_child0, Edge::Start, 36.0);
    node_insert_child(
        root_child0_child0_child0,
        root_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child0_child0_child0, FlexDirection::Row);
    node_style_set_align_content(root_child0_child0_child0_child0_child0, Align::Stretch);
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child0_child0 = node_new_with_config(config);
    node_style_set_align_content(
        root_child0_child0_child0_child0_child0_child0,
        Align::Stretch,
    );
    node_style_set_width(root_child0_child0_child0_child0_child0_child0, 120.0);
    node_style_set_height(root_child0_child0_child0_child0_child0_child0, 120.0);
    node_insert_child(
        root_child0_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child0_child0,
        0,
    );

    let root_child0_child0_child0_child0_child1 = node_new_with_config(config);
    node_style_set_align_content(root_child0_child0_child0_child0_child1, Align::Stretch);
    node_style_set_flex_shrink(root_child0_child0_child0_child0_child1, 1.0);
    node_style_set_margin(root_child0_child0_child0_child0_child1, Edge::Right, 36.0);
    node_style_set_padding(root_child0_child0_child0_child0_child1, Edge::Left, 36.0);
    node_style_set_padding(root_child0_child0_child0_child0_child1, Edge::Top, 21.0);
    node_style_set_padding(root_child0_child0_child0_child0_child1, Edge::Right, 36.0);
    node_style_set_padding(root_child0_child0_child0_child0_child1, Edge::Bottom, 18.0);
    node_insert_child(
        root_child0_child0_child0_child0,
        root_child0_child0_child0_child0_child1,
        1,
    );

    let root_child0_child0_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(
        root_child0_child0_child0_child0_child1_child0,
        FlexDirection::Row,
    );
    node_style_set_align_content(
        root_child0_child0_child0_child0_child1_child0,
        Align::Stretch,
    );
    node_style_set_flex_shrink(root_child0_child0_child0_child0_child1_child0, 1.0);
    node_insert_child(
        root_child0_child0_child0_child0_child1,
        root_child0_child0_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child0_child0_child1_child1 = node_new_with_config(config);
    node_style_set_align_content(
        root_child0_child0_child0_child0_child1_child1,
        Align::Stretch,
    );
    node_style_set_flex_shrink(root_child0_child0_child0_child0_child1_child1, 1.0);
    node_insert_child(
        root_child0_child0_child0_child0_child1,
        root_child0_child0_child0_child0_child1_child1,
        1,
    );

    let root_child0_child0_child1 = node_new_with_config(config);
    node_style_set_align_content(root_child0_child0_child1, Align::Stretch);
    node_insert_child(root_child0_child0, root_child0_child0_child1, 1);

    let root_child0_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child1_child0, FlexDirection::Row);
    node_style_set_align_items(root_child0_child0_child1_child0, Align::FlexStart);
    node_style_set_align_content(root_child0_child0_child1_child0, Align::Stretch);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Top, 24.0);
    node_style_set_margin(root_child0_child0_child1_child0, Edge::Start, 174.0);
    node_insert_child(
        root_child0_child0_child1,
        root_child0_child0_child1_child0,
        0,
    );

    let root_child0_child0_child1_child0_child0 = node_new_with_config(config);
    node_style_set_flex_direction(root_child0_child0_child1_child0_child0, FlexDirection::Row);
    node_style_set_align_content(root_child0_child0_child1_child0_child0, Align::Stretch);
    node_insert_child(
        root_child0_child0_child1_child0,
        root_child0_child0_child1_child0_child0,
        0,
    );

    let root_child0_child0_child1_child0_child0_child0 = node_new_with_config(config);
    node_style_set_align_content(
        root_child0_child0_child1_child0_child0_child0,
        Align::Stretch,
    );
    node_style_set_width(root_child0_child0_child1_child0_child0_child0, 72.0);
    node_style_set_height(root_child0_child0_child1_child0_child0_child0, 72.0);
    node_insert_child(
        root_child0_child0_child1_child0_child0,
        root_child0_child0_child1_child0_child0_child0,
        0,
    );

    let root_child0_child0_child1_child0_child1 = node_new_with_config(config);
    node_style_set_align_content(root_child0_child0_child1_child0_child1, Align::Stretch);
    node_style_set_flex_shrink(root_child0_child0_child1_child0_child1, 1.0);
    node_style_set_margin(root_child0_child0_child1_child0_child1, Edge::Right, 36.0);
    node_style_set_padding(root_child0_child0_child1_child0_child1, Edge::Left, 36.0);
    node_style_set_padding(root_child0_child0_child1_child0_child1, Edge::Top, 21.0);
    node_style_set_padding(root_child0_child0_child1_child0_child1, Edge::Right, 36.0);
    node_style_set_padding(root_child0_child0_child1_child0_child1, Edge::Bottom, 18.0);
    node_insert_child(
        root_child0_child0_child1_child0,
        root_child0_child0_child1_child0_child1,
        1,
    );

    let root_child0_child0_child1_child0_child1_child0 = node_new_with_config(config);
    node_style_set_flex_direction(
        root_child0_child0_child1_child0_child1_child0,
        FlexDirection::Row,
    );
    node_style_set_align_content(
        root_child0_child0_child1_child0_child1_child0,
        Align::Stretch,
    );
    node_style_set_flex_shrink(root_child0_child0_child1_child0_child1_child0, 1.0);
    node_insert_child(
        root_child0_child0_child1_child0_child1,
        root_child0_child0_child1_child0_child1_child0,
        0,
    );

    let root_child0_child0_child1_child0_child1_child1 = node_new_with_config(config);
    node_style_set_align_content(
        root_child0_child0_child1_child0_child1_child1,
        Align::Stretch,
    );
    node_style_set_flex_shrink(root_child0_child0_child1_child0_child1_child1, 1.0);
    node_insert_child(
        root_child0_child0_child1_child0_child1,
        root_child0_child0_child1_child0_child1_child1,
        1,
    );
    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Ltr);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1080.0, node_layout_get_width(root));
    assert_float_eq(240.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0));
    assert_float_eq(240.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(240.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(144.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(36.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(24.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        1044.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0_child0),
    );

    assert_float_eq(
        120.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        39.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1_child0),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(144.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(96.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(
        174.0,
        node_layout_get_left(root_child0_child0_child1_child0),
    );
    assert_float_eq(24.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        906.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0_child0_child0),
    );

    assert_float_eq(
        72.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        39.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1_child0),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1_child1),
    );

    node_calculate_layout(root, UNDEFINED, UNDEFINED, Direction::Rtl);

    assert_float_eq(0.0, node_layout_get_left(root));
    assert_float_eq(0.0, node_layout_get_top(root));
    assert_float_eq(1080.0, node_layout_get_width(root));
    assert_float_eq(240.0, node_layout_get_height(root));

    assert_float_eq(0.0, node_layout_get_left(root_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0));
    assert_float_eq(240.0, node_layout_get_height(root_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0));
    assert_float_eq(240.0, node_layout_get_height(root_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0));
    assert_float_eq(0.0, node_layout_get_top(root_child0_child0_child0));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0_child0));
    assert_float_eq(144.0, node_layout_get_height(root_child0_child0_child0));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child0_child0));
    assert_float_eq(24.0, node_layout_get_top(root_child0_child0_child0_child0));
    assert_float_eq(
        1044.0,
        node_layout_get_width(root_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0),
    );

    assert_float_eq(
        924.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_width(root_child0_child0_child0_child0_child0_child0),
    );
    assert_float_eq(
        120.0,
        node_layout_get_height(root_child0_child0_child0_child0_child0_child0),
    );

    assert_float_eq(
        816.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1),
    );
    assert_float_eq(
        39.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1_child0),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child0_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child0_child0_child1_child1),
    );

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1));
    assert_float_eq(144.0, node_layout_get_top(root_child0_child0_child1));
    assert_float_eq(1080.0, node_layout_get_width(root_child0_child0_child1));
    assert_float_eq(96.0, node_layout_get_height(root_child0_child0_child1));

    assert_float_eq(0.0, node_layout_get_left(root_child0_child0_child1_child0));
    assert_float_eq(24.0, node_layout_get_top(root_child0_child0_child1_child0));
    assert_float_eq(
        906.0,
        node_layout_get_width(root_child0_child0_child1_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0),
    );

    assert_float_eq(
        834.0,
        node_layout_get_left(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0_child0),
    );

    assert_float_eq(
        0.0,
        node_layout_get_left(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child0_child0),
    );
    assert_float_eq(
        72.0,
        node_layout_get_height(root_child0_child0_child1_child0_child0_child0),
    );

    assert_float_eq(
        726.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        72.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1),
    );
    assert_float_eq(
        39.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1_child0),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1_child0),
    );

    assert_float_eq(
        36.0,
        node_layout_get_left(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        21.0,
        node_layout_get_top(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_width(root_child0_child0_child1_child0_child1_child1),
    );
    assert_float_eq(
        0.0,
        node_layout_get_height(root_child0_child0_child1_child0_child1_child1),
    );

    node_free_recursive(root);

    config_free(config);
}
