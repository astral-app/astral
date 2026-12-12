use serde_json::Value;

use crate::Tree;
use crate::yoga::{self, Node};

const SHEET_TOP: f32 = 116.0;
const PAGE_SHEET_TOP: f32 = 62.0;

pub fn sheet_top(tree: &Tree) -> Option<f32> {
    if tree.kind == "sheet" {
        return Some(SHEET_TOP);
    }

    (tree.props.get("presentation").and_then(Value::as_str) == Some("pageSheet"))
        .then_some(PAGE_SHEET_TOP)
}

fn fits(tree: &Tree) -> bool {
    tree.kind == "sheet" && tree.props.get("fit") == Some(&Value::Bool(true))
}

pub fn present_in(wrapper: Node, node: Node, tree: &Tree, top: f32) {
    unsafe {
        yoga::YGNodeStyleSetPadding(wrapper, yoga::EDGE_TOP, top);

        if fits(tree) {
            yoga::YGNodeStyleSetJustifyContent(wrapper, yoga::JUSTIFY_END);
            yoga::YGNodeStyleSetAlignSelf(node, yoga::ALIGN_STRETCH);
            yoga::YGNodeStyleSetFlexGrow(node, 0.0);
            yoga::YGNodeStyleSetHeightAuto(node);
            yoga::YGNodeStyleSetMaxHeightPercent(node, 100.0);
        } else {
            yoga::YGNodeStyleSetFlexGrow(node, 1.0);
            yoga::YGNodeStyleSetFlexShrink(node, 1.0);
            yoga::YGNodeStyleSetHeightAuto(node);
        }
    }
}

pub fn present_in_flow(node: Node, top: f32) {
    unsafe {
        yoga::YGNodeStyleSetMargin(node, yoga::EDGE_TOP, top);
        yoga::YGNodeStyleSetFlexGrow(node, 1.0);
        yoga::YGNodeStyleSetFlexShrink(node, 1.0);
        yoga::YGNodeStyleSetHeightAuto(node);
    }
}

pub fn is_paging(tree: &Tree) -> bool {
    tree.props.get("paging") == Some(&Value::Bool(true))
}

pub fn size_pages(paging: Node, pages: &[Node]) {
    let width = unsafe { yoga::YGNodeLayoutGetWidth(paging) };

    for page in pages {
        unsafe {
            yoga::YGNodeStyleSetWidth(*page, width);
            yoga::YGNodeStyleSetFlexShrink(*page, 0.0);
            yoga::YGNodeStyleSetFlexGrow(*page, 0.0);
        }
    }
}
