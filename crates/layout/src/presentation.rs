use serde_json::Value;

use crate::yoga::{self, Node};
use crate::{Frame, Tree, number};

const SHEET_TOP: f32 = 116.0;
const SAFE_TOP: f32 = 59.0;
const PAGE_SHEET_TOP: f32 = 62.0;
const PAGE_SHEET_CORNER: f32 = 38.0;
pub const COVERING_SHEET_DROP: f32 = 10.0;
pub const COVERED_SHEET_INSET: f32 = 16.0;
const DETENT_PERCENT: f32 = 60.0;

pub const PAGE_SHEET_RADII: [f32; 4] = [PAGE_SHEET_CORNER, PAGE_SHEET_CORNER, 0.0, 0.0];
pub const PAGE_SHEET_SCRIM: [f32; 4] = [0.0, 0.0, 0.0, 0.5];
pub const HANDLE: [f32; 2] = [36.0, 4.0];
pub const HANDLE_TOP: f32 = 8.0;
const FIT_SHEET_HEAD: f32 = 30.0;
const SHEET_HEAD: f32 = 28.0;
const POPOVER_ROOM: f32 = 360.0;
const POPOVER_OFFSET: f32 = 8.0;
const POPOVER_INSET: f32 = 12.0;
pub const SCRIM_OPACITY: f32 = 0.8;
pub const DEFAULT_SCRIM: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

fn is_set(tree: &Tree, name: &str) -> bool {
    tree.props.get(name) == Some(&Value::Bool(true))
}

pub fn is_page_sheet(tree: &Tree) -> bool {
    tree.props.get("presentation").and_then(Value::as_str) == Some("pageSheet")
        || is_set(tree, "pageSheet")
}

pub fn is_transparent(tree: &Tree) -> bool {
    tree.props.get("presentation").and_then(Value::as_str) == Some("transparentModal")
}

pub fn sheet_top(tree: &Tree) -> Option<f32> {
    if tree.kind == "sheet" {
        return Some(if is_set(tree, "panel") {
            0.0
        } else if is_page_sheet(tree) {
            SAFE_TOP
        } else {
            SHEET_TOP
        });
    }

    is_page_sheet(tree).then_some(PAGE_SHEET_TOP)
}

pub fn is_banner(tree: &Tree) -> bool {
    tree.kind == "banner"
}

pub fn is_popover(tree: &Tree) -> bool {
    tree.kind == "popover"
}

pub fn pop_in(wrapper: Node, node: Node) {
    unsafe {
        yoga::YGNodeStyleSetPosition(wrapper, yoga::EDGE_ALL, f32::NAN);
        yoga::YGNodeStyleSetWidth(wrapper, POPOVER_ROOM);
        yoga::YGNodeStyleSetAlignSelf(node, yoga::ALIGN_START);
    }
}

pub fn beside(tree: &Tree, anchor: Frame, size: [f32; 2], screen: Frame) -> [f32; 2] {
    let asked = |name: &str, usual: f32| number(&tree.props, name).unwrap_or(usual);
    let offset = asked("offset", POPOVER_OFFSET);
    let inset = asked("edgeInset", POPOVER_INSET);
    let [width, height] = size;
    let leads = anchor[0] + anchor[2] / 2.0 < screen[2] / 2.0;
    let left = if leads {
        anchor[0]
    } else {
        anchor[0] + anchor[2] - width
    };
    let above = anchor[1] - offset - height;
    let below = anchor[1] + anchor[3] + offset;
    let wants_above = tree.props.get("placement").and_then(Value::as_str) == Some("top");
    let fits_below = below + height + inset <= screen[3];
    let fits_above = above >= inset;
    let top = if wants_above && fits_above || !fits_below && fits_above {
        above
    } else {
        below
    };
    let held = |place: f32, room: f32| place.min(room - inset).max(inset);

    [held(left, screen[2] - width), held(top, screen[3] - height)]
}

pub fn float_in(wrapper: Node, node: Node, tree: &Tree) {
    let bottom = tree.props.get("edge").and_then(Value::as_str) == Some("bottom");

    unsafe {
        yoga::YGNodeStyleSetAlignSelf(node, yoga::ALIGN_STRETCH);

        if bottom {
            yoga::YGNodeStyleSetJustifyContent(wrapper, yoga::JUSTIFY_END);
        } else {
            yoga::YGNodeStyleSetPadding(wrapper, yoga::EDGE_TOP, SAFE_TOP);
        }
    }
}

pub fn scrolls_its_margin(tree: &Tree) -> bool {
    is_set(tree, "sheetMarginInScroll")
}

fn fits(tree: &Tree) -> bool {
    tree.kind == "sheet"
        && (is_set(tree, "fit") || scrolls_its_margin(tree) && !is_set(tree, "scrollable"))
}

pub fn opens_halfway(tree: &Tree) -> bool {
    tree.kind == "sheet"
        && is_set(tree, "scrollable")
        && !["fit", "expanded", "pageSheet", "panel"]
            .iter()
            .any(|name| is_set(tree, name))
}

fn opens_full_under_handle(tree: &Tree) -> bool {
    tree.kind == "sheet"
        && is_set(tree, "scrollable")
        && is_set(tree, "expanded")
        && tree.props.contains_key("handleColor")
        && !is_page_sheet(tree)
        && !is_set(tree, "panel")
}

pub fn present_in(wrapper: Node, node: Node, tree: &Tree, top: f32) {
    unsafe {
        yoga::YGNodeStyleSetPadding(wrapper, yoga::EDGE_TOP, top);
        yoga::YGNodeStyleSetAlignSelf(node, yoga::ALIGN_STRETCH);

        if fits(tree) {
            yoga::YGNodeStyleSetJustifyContent(wrapper, yoga::JUSTIFY_END);
            yoga::YGNodeStyleSetFlexGrow(node, 0.0);
            yoga::YGNodeStyleSetHeightAuto(node);
            yoga::YGNodeStyleSetMaxHeightPercent(node, 100.0);
        } else if opens_halfway(tree) {
            yoga::YGNodeStyleSetPadding(wrapper, yoga::EDGE_TOP, 0.0);
            yoga::YGNodeStyleSetJustifyContent(wrapper, yoga::JUSTIFY_END);
            yoga::YGNodeStyleSetFlexGrow(node, 0.0);
            yoga::YGNodeStyleSetHeightPercent(node, DETENT_PERCENT);

            if tree.props.contains_key("handleColor") {
                yoga::YGNodeStyleSetPadding(node, yoga::EDGE_TOP, SHEET_HEAD);
            }
        } else {
            yoga::YGNodeStyleSetFlexGrow(node, 1.0);
            yoga::YGNodeStyleSetFlexShrink(node, 1.0);
            yoga::YGNodeStyleSetHeightAuto(node);

            if opens_full_under_handle(tree) {
                yoga::YGNodeStyleSetPadding(node, yoga::EDGE_TOP, SHEET_HEAD);
            }
        }
    }
}

pub fn rest_at_detent(wrapper: Node, node: Node, tree: &Tree, content: &[Node]) {
    if !fits(tree) {
        return;
    }

    if !is_set(tree, "expanded") {
        unsafe {
            yoga::YGNodeStyleSetPadding(wrapper, yoga::EDGE_TOP, 0.0);
            yoga::YGNodeStyleSetMaxHeightPercent(node, DETENT_PERCENT);
        }
    }

    for held in content {
        unsafe { yoga::YGNodeStyleSetFlexShrink(*held, 1.0) };

        if scrolls_its_margin(tree) && tree.props.contains_key("handleColor") {
            let head = if is_set(tree, "fit") {
                FIT_SHEET_HEAD
            } else {
                SHEET_HEAD
            };
            unsafe { yoga::YGNodeStyleSetPadding(*held, yoga::EDGE_TOP, head) };
        }
    }
}

pub fn is_paging(tree: &Tree) -> bool {
    is_set(tree, "paging")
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
