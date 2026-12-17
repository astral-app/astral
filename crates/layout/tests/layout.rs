use astral_layout::{Request, layout};
use serde_json::json;

fn frames(request: serde_json::Value) -> std::collections::BTreeMap<String, [f32; 4]> {
    layout(&serde_json::from_value::<Request>(request).expect("request"))
}

#[test]
fn a_row_shares_space_by_flex() {
    let laid = frames(json!({
        "width": 300.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": { "direction": "row", "padding": 10, "gap": 10 }, "children": [
            { "kind": "view", "props": { "width": 50, "height": 20 } },
            { "kind": "view", "props": { "flex": 1, "height": "fill" } },
        ] },
    }));

    assert_eq!(laid[""], [0.0, 0.0, 300.0, 100.0]);
    assert_eq!(laid["0"], [10.0, 10.0, 50.0, 20.0]);
    assert_eq!(laid["1"], [70.0, 10.0, 220.0, 80.0]);
}

#[test]
fn text_wraps_to_the_available_width() {
    let laid = frames(json!({
        "width": 100.0,
        "tree": { "kind": "view", "children": [{ "kind": "text", "props": { "maxLines": 2 } }] },
        "texts": { "0": { "line": 20.0, "pieces": [["word", 60.0, 0.0], ["space", 5.0, 0.0], ["word", 60.0, 0.0], ["break", 0.0, 0.0], ["word", 40.0, 0.0]] } },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 100.0, 40.0]);
}

#[test]
fn stack_children_overlay_with_gravity() {
    let laid = frames(json!({
        "width": 200.0,
        "tree": { "kind": "stack", "children": [
            { "kind": "view", "props": { "width": "fill", "height": 100 } },
            { "kind": "view", "props": { "width": 20, "height": 20, "gravity": "center" } },
            { "kind": "view", "props": { "width": 10, "height": 10, "gravity": "bottom|end" } },
        ] },
    }));

    assert_eq!(laid[""], [0.0, 0.0, 200.0, 100.0]);
    assert_eq!(laid["0"], [0.0, 0.0, 200.0, 100.0]);
    assert_eq!(laid["1"], [90.0, 40.0, 20.0, 20.0]);
    assert_eq!(laid["2"], [190.0, 90.0, 10.0, 10.0]);
}

#[test]
fn absolute_children_sit_on_their_gravity_edges() {
    let laid = frames(json!({
        "width": 200.0,
        "height": 100.0,
        "tree": { "kind": "view", "children": [
            { "kind": "view", "props": { "absolute": true, "width": 30, "height": 10, "gravity": "bottom|end", "margin": [0, 0, 5, 5] } },
            { "kind": "view", "props": { "absolute": true, "width": "fill", "height": 10, "margin": [4, 2, 6, 0] } },
            { "kind": "view", "props": { "absolute": true, "width": 40, "height": 10, "gravity": "center" } },
            { "kind": "view", "props": { "hidden": true, "height": 500 } },
        ] },
    }));

    assert_eq!(laid["0"], [165.0, 85.0, 30.0, 10.0]);
    assert_eq!(laid["1"], [4.0, 2.0, 190.0, 10.0]);
    assert_eq!(laid["2"][0], 80.0);
    assert_eq!(laid["3"][3], 0.0);
}

#[test]
fn a_navigator_lays_out_only_its_current_screen() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 50.0,
        "tree": { "kind": "navigator", "props": { "index": 0 }, "children": [
            { "kind": "view", "props": { "height": "fill" } },
            { "kind": "view" },
        ] },
    }));

    assert_eq!(laid.len(), 2);
    assert_eq!(laid["0"], [0.0, 0.0, 100.0, 50.0]);
}

#[test]
fn filling_children_of_a_stack_fill_it() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 300.0,
        "tree": { "kind": "view", "children": [
            { "kind": "stack", "props": { "height": "fill", "width": "fill" }, "children": [
                { "kind": "stack", "props": { "height": "fill", "width": "fill" }, "children": [
                    { "kind": "view", "props": { "height": "fill", "width": "fill" } },
                ] },
                { "kind": "view", "props": { "height": "fill", "width": "fill" } },
            ] },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 100.0, 300.0]);
    assert_eq!(laid["0.0"], [0.0, 0.0, 100.0, 300.0]);
    assert_eq!(laid["0.0.0"], [0.0, 0.0, 100.0, 300.0]);
    assert_eq!(laid["0.1"], [0.0, 0.0, 100.0, 300.0]);
}

#[test]
fn unsized_stack_children_wrap_what_they_hold() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 300.0,
        "tree": { "kind": "stack", "children": [
            { "kind": "stack", "children": [{ "kind": "view", "props": { "width": 30, "height": 40 } }] },
            { "kind": "view", "props": { "padding": 5 } },
            { "kind": "view", "props": { "height": 20, "gravity": "bottom" } },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 30.0, 40.0]);
    assert_eq!(laid["0.0"], [0.0, 0.0, 30.0, 40.0]);
    assert_eq!(laid["1"], [0.0, 0.0, 10.0, 10.0]);
    assert_eq!(laid["2"], [0.0, 280.0, 0.0, 20.0]);
}

#[test]
fn an_absolute_first_child_does_not_size_a_stack() {
    let laid = frames(json!({
        "width": 300.0,
        "tree": { "kind": "stack", "props": { "width": "fill", "padding": [0, 59, 0, 0] }, "children": [
            { "kind": "stack", "props": { "width": "fill" }, "children": [
                { "kind": "stack", "props": { "absolute": true, "gravity": "bottom", "width": "fill", "height": 1 } },
                { "kind": "view", "props": { "direction": "row", "width": "fill", "minHeight": 56 } },
            ] },
        ] },
    }));

    assert_eq!(laid[""], [0.0, 0.0, 300.0, 115.0]);
    assert_eq!(laid["0"], [0.0, 59.0, 300.0, 56.0]);
    assert_eq!(laid["0.0"], [0.0, 55.0, 300.0, 1.0]);
    assert_eq!(laid["0.1"], [0.0, 0.0, 300.0, 56.0]);
}

#[test]
fn fill_inside_an_auto_sized_parent_takes_its_content_size() {
    let laid = frames(json!({
        "width": 300.0,
        "height": 800.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "view", "props": { "direction": "row", "width": "fill" }, "children": [
                { "kind": "stack", "props": { "flex": 1 }, "children": [
                    { "kind": "view", "props": { "width": "fill", "height": "fill" }, "children": [
                        { "kind": "view", "props": { "height": 34 } },
                    ] },
                ] },
                { "kind": "view", "props": { "width": 40, "height": 20 } },
            ] },
        ] },
    }));

    assert_eq!(laid[""], [0.0, 0.0, 300.0, 800.0]);
    assert_eq!(laid["0"], [0.0, 0.0, 300.0, 34.0]);
    assert_eq!(laid["0.0"], [0.0, 0.0, 260.0, 34.0]);
    assert_eq!(laid["0.0.0"], [0.0, 0.0, 260.0, 34.0]);
}

#[test]
fn a_filling_list_keeps_its_parent_size_and_scrolls() {
    let laid = frames(json!({
        "width": 300.0,
        "height": 500.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "view", "props": { "height": 100 } },
            { "kind": "stack", "props": { "width": "fill", "flex": 1 }, "children": [
                { "kind": "list", "props": { "width": "fill", "height": "fill" }, "children": [
                    { "kind": "view", "props": { "height": 900 } },
                ] },
            ] },
        ] },
    }));

    assert_eq!(laid["1"], [0.0, 100.0, 300.0, 400.0]);
    assert_eq!(laid["1.0"], [0.0, 0.0, 300.0, 400.0]);
    assert_eq!(laid["1.0.0"], [0.0, 0.0, 300.0, 900.0]);
}

#[test]
fn sheets_sit_below_their_presentation_offset() {
    let laid = frames(json!({
        "width": 393.0,
        "height": 852.0,
        "tree": { "kind": "stack", "props": { "width": "fill", "height": "fill" }, "children": [
            { "kind": "view", "props": { "width": "fill", "height": "fill" } },
            { "kind": "view", "props": { "presentation": "pageSheet", "width": "fill", "height": "fill" } },
            { "kind": "sheet", "props": { "fit": true }, "children": [{ "kind": "view", "props": { "height": 200 } }] },
            { "kind": "sheet", "children": [{ "kind": "view", "props": { "height": 20 } }] },
        ] },
    }));

    assert_eq!(laid["1"], [0.0, 62.0, 393.0, 790.0]);
    assert_eq!(laid["2"], [0.0, 652.0, 393.0, 200.0]);
    assert_eq!(laid["3"], [0.0, 116.0, 393.0, 736.0]);
}

#[test]
fn paging_pages_take_the_pager_width() {
    let laid = frames(json!({
        "width": 300.0,
        "tree": { "kind": "hscroll", "props": { "paging": true, "width": "fill" }, "children": [
            { "kind": "view", "props": { "direction": "row" }, "children": [
                { "kind": "view", "props": { "height": 10 } },
                { "kind": "view", "props": { "height": 10 } },
            ] },
        ] },
    }));

    assert_eq!(laid["0.0"], [0.0, 0.0, 300.0, 10.0]);
    assert_eq!(laid["0.1"], [300.0, 0.0, 300.0, 10.0]);
}

#[test]
fn a_filling_root_keeps_its_margins() {
    let laid = frames(json!({
        "width": 393.0,
        "tree": { "kind": "view", "props": { "width": "fill", "margin": [12, 8, 12, 0], "padding": 10 }, "children": [
            { "kind": "view", "props": { "height": 20 } },
        ] },
    }));

    assert_eq!(laid[""], [12.0, 8.0, 369.0, 40.0]);
}

#[test]
fn a_sheet_that_scrolls_its_margin_starts_below_the_handle() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 200.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "sheet", "props": { "fit": true, "handleColor": "#ffffffff", "sheetMarginInScroll": true }, "children": [
                { "kind": "scroll", "children": [{ "kind": "view", "props": { "height": 500 } }] },
            ] },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 80.0, 100.0, 120.0]);
    assert_eq!(laid["0.0.0"], [0.0, 30.0, 100.0, 500.0]);
}

#[test]
fn a_panel_covers_the_screen() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 200.0,
        "tree": { "kind": "stack", "props": { "width": "fill", "height": "fill" }, "children": [
            { "kind": "sheet", "props": { "panel": true } },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 100.0, 200.0]);
}

#[test]
fn a_line_grows_with_its_picture_and_the_first_one_is_indented() {
    let laid = frames(json!({
        "width": 100.0,
        "tree": { "kind": "view", "children": [{ "kind": "text" }] },
        "texts": { "0": { "line": 20.0, "indent": 50.0, "pieces": [["word", 60.0, 0.0], ["space", 5.0, 0.0], ["word", 48.0, 48.0]] } },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 100.0, 88.0]);
}

#[test]
fn a_strip_shorter_than_its_scroller_still_fills_it() {
    let laid = frames(json!({
        "width": 100.0,
        "height": 40.0,
        "tree": { "kind": "stack", "props": { "width": "fill" }, "children": [
            { "kind": "hscroll", "props": { "width": "fill" }, "children": [
                { "kind": "view", "props": { "direction": "row", "minWidth": "100%" }, "children": [
                    { "kind": "view", "props": { "width": 30, "height": 20 } },
                ] },
            ] },
        ] },
    }));

    assert_eq!(laid["0.0"], [0.0, 0.0, 100.0, 20.0]);
}

#[test]
fn a_quote_beside_an_icon_wraps_inside_its_row() {
    let laid = frames(json!({
        "width": 309.0,
        "tree": { "kind": "view", "props": { "direction": "row", "padding": [0, 0, 16, 0], "align": "stretch" }, "children": [
            { "kind": "view", "props": { "margin": [0, 0, 8, 0], "width": 3, "height": "fill" } },
            { "kind": "view", "props": { "direction": "row", "margin": [0, 0, -11, 0], "maxHeight": 54, "clip": true, "align": "stretch" }, "children": [
                { "kind": "view", "props": { "shrink": true, "align": "stretch" }, "children": [
                    { "kind": "text", "props": { "width": "fill" } },
                ] },
                { "kind": "view", "props": { "margin": [4, 0, 0, 0] }, "children": [
                    { "kind": "image", "props": { "width": 18, "height": 18 } },
                ] },
            ] },
        ] },
        "texts": { "1.0.0": { "line": 18.0, "pieces": [["word", 200.0, 0.0], ["space", 4.0, 0.0], ["word", 98.0, 0.0]] } },
    }));

    assert_eq!(laid["1"], [11.0, 0.0, 293.0, 36.0]);
    assert_eq!(laid["1.1"][0], 275.0);
}

#[test]
fn an_underline_sits_below_the_selected_tab() {
    let tab = |width: u32, selected: bool| json!({ "kind": "view", "props": { "role": "tab", "accessibilitySelected": selected, "width": width, "height": 30 } });
    let laid = frames(json!({
        "width": 200.0,
        "tree": { "kind": "view", "props": { "direction": "row", "gap": 10 }, "children": [
            tab(40, false),
            tab(60, true),
            { "kind": "stack", "props": { "absolute": true, "gravity": "bottom|start", "height": 2 } },
        ] },
    }));

    assert_eq!(laid["2"], [50.0, 28.0, 60.0, 2.0]);
}

#[test]
fn one_line_of_text_keeps_the_spaces_at_its_ends() {
    let laid = frames(json!({
        "width": 200.0,
        "tree": { "kind": "view", "props": { "align": "start" }, "children": [{ "kind": "text" }] },
        "texts": { "0": { "line": 20.0, "pieces": [["space", 4.0, 0.0], ["word", 6.0, 0.0], ["space", 4.0, 0.0]] } },
    }));

    assert_eq!(laid["0"][2], 14.0);
}

#[test]
fn an_absolute_child_is_placed_inside_its_parents_border() {
    let laid = frames(json!({
        "width": 100.0,
        "tree": { "kind": "view", "props": { "height": 40, "padding": [3, 1, 1, 1], "borderWidth": 1 }, "children": [
            { "kind": "view", "props": { "height": 10 } },
            { "kind": "stack", "props": { "absolute": true, "width": "fill", "height": "fill", "margin": [-1, -1, -1, -1] } },
        ] },
    }));

    assert_eq!(laid["0"], [3.0, 1.0, 96.0, 10.0]);
    assert_eq!(laid["1"], [0.0, 0.0, 100.0, 40.0]);
}

#[test]
fn a_banner_floats_without_moving_the_page() {
    let page = |edge: &str| {
        frames(json!({
            "width": 393.0,
            "height": 852.0,
            "tree": { "kind": "view", "children": [
                { "kind": "view", "props": { "width": "fill", "height": "fill" } },
                { "kind": "banner", "props": { "width": "fill", "edge": edge }, "children": [
                    { "kind": "view", "props": { "width": "fill", "height": 60 } },
                ] },
            ] },
        }))
    };

    assert_eq!(page("top")["0"], [0.0, 0.0, 393.0, 852.0]);
    assert_eq!(page("top")["1"], [0.0, 59.0, 393.0, 60.0]);
    assert_eq!(page("bottom")["1"], [0.0, 792.0, 393.0, 60.0]);
}

#[test]
fn a_long_title_stops_before_the_buttons_beside_it() {
    let laid = frames(json!({
        "width": 300.0,
        "tree": { "kind": "view", "props": { "direction": "row" }, "children": [
            { "kind": "view", "props": { "direction": "row", "flex": 1, "align": "center", "padding": [0, 0, 8, 0] }, "children": [
                { "kind": "view", "props": { "direction": "column", "flex": 1, "align": "start", "margin": [0, 4, 0, 0] }, "children": [
                    { "kind": "view", "props": { "direction": "row", "align": "center" }, "children": [
                        { "kind": "image", "props": { "width": 16, "height": 16, "margin": [0, 0, 4, 0] } },
                        { "kind": "text", "props": { "maxLines": 1, "shrink": true } },
                        { "kind": "view", "props": { "margin": [2, 2, 0, 0], "align": "stretch" }, "children": [
                            { "kind": "image", "props": { "width": 16, "height": 16 } },
                        ] },
                    ] },
                ] },
            ] },
            { "kind": "view", "props": { "width": 32, "height": 32 } },
        ] },
        "texts": { "0.0.0.1": { "line": 24.0, "pieces": [["word", 200.0, 0.0], ["space", 5.0, 0.0], ["word", 200.0, 0.0]] } },
    }));

    assert_eq!(laid["0.0.0"][2], 260.0);
    assert_eq!(laid["0.0.0.1"], [20.0, 0.0, 222.0, 24.0]);
    assert_eq!(laid["1"][0], 268.0);
}

#[test]
fn a_composer_grows_with_what_is_typed() {
    let laid = frames(json!({
        "width": 200.0,
        "tree": { "kind": "stack", "children": [
            { "kind": "view", "props": { "direction": "row", "padding": 10, "width": "fill", "gap": 8, "align": "end" }, "children": [
                { "kind": "stack", "props": { "margin": [-6, 0, 0, 0], "flex": 1 }, "children": [
                    { "kind": "view", "props": { "width": "fill", "height": "fill", "direction": "column", "padding": [0, 0, 0, 2], "align": "stretch" }, "children": [
                        { "kind": "input", "props": { "padding": [5, 1, 5, 1], "width": "fill", "minHeight": 32, "maxHeight": 200, "value": "typed" } },
                    ] },
                ] },
            ] },
        ] },
        "texts": { "0.0.0.0": { "line": 20.0, "pieces": [["word", 150.0, 0.0], ["space", 5.0, 0.0], ["word", 150.0, 0.0]] } },
    }));

    assert_eq!(laid["0.0.0.0"][3], 42.0);
    assert_eq!(laid[""][3], 64.0);
}

#[test]
fn a_scrolling_sheet_opens_over_the_lower_part_of_the_screen() {
    let laid = frames(json!({
        "width": 400.0,
        "height": 800.0,
        "tree": { "kind": "stack", "children": [
            { "kind": "view", "props": { "width": "fill", "height": "fill" } },
            { "kind": "sheet", "props": { "scrollable": true, "handleColor": "#ffffffff" }, "children": [
                { "kind": "view", "props": { "width": "fill", "height": "fill" } },
            ] },
        ] },
    }));

    assert_eq!(laid["1"], [0.0, 320.0, 400.0, 480.0]);
    assert_eq!(laid["1.0"], [0.0, 28.0, 400.0, 452.0]);
}

#[test]
fn a_transparent_page_keeps_the_one_below() {
    let laid = frames(json!({
        "width": 393.0,
        "height": 852.0,
        "tree": { "kind": "navigator", "props": { "width": "fill", "height": "fill", "index": 1 }, "children": [
            { "kind": "view", "props": { "width": "fill", "height": "fill" } },
            { "kind": "view", "props": { "presentation": "transparentModal", "width": "fill", "height": "fill" } },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 393.0, 852.0]);
    assert_eq!(laid["1"], [0.0, 0.0, 393.0, 852.0]);
}

#[test]
fn a_page_as_tall_as_its_scroller_centers_its_content() {
    let laid = frames(json!({
        "width": 300.0,
        "height": 500.0,
        "tree": { "kind": "scroll", "props": { "width": "fill", "height": "fill" }, "children": [
            { "kind": "view", "props": { "direction": "column", "minHeight": "100%", "justify": "center" }, "children": [
                { "kind": "view", "props": { "height": 100 } },
            ] },
        ] },
    }));

    assert_eq!(laid["0"], [0.0, 0.0, 300.0, 500.0]);
    assert_eq!(laid["0.0"], [0.0, 200.0, 300.0, 100.0]);
}
