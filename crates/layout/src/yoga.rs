use std::ffi::c_void;

pub type Node = *mut c_void;
pub type Config = *mut c_void;

pub const ALIGN_START: i32 = 1;
pub const ALIGN_CENTER: i32 = 2;
pub const ALIGN_END: i32 = 3;
pub const ALIGN_STRETCH: i32 = 4;
pub const ALIGN_BASELINE: i32 = 5;
pub const DIRECTION_LTR: i32 = 1;
pub const DIRECTION_RTL: i32 = 2;
pub const DISPLAY_NONE: i32 = 1;
pub const EDGE_LEFT: i32 = 0;
pub const EDGE_TOP: i32 = 1;
pub const EDGE_RIGHT: i32 = 2;
pub const EDGE_BOTTOM: i32 = 3;
pub const EDGE_ALL: i32 = 8;
pub const FLEX_COLUMN: i32 = 0;
pub const FLEX_ROW: i32 = 2;
pub const GUTTER_COLUMN: i32 = 0;
pub const GUTTER_ROW: i32 = 1;
pub const GUTTER_ALL: i32 = 2;
pub const JUSTIFY_START: i32 = 1;
pub const JUSTIFY_CENTER: i32 = 2;
pub const JUSTIFY_END: i32 = 3;
pub const JUSTIFY_BETWEEN: i32 = 4;
pub const JUSTIFY_AROUND: i32 = 5;
pub const JUSTIFY_EVENLY: i32 = 6;
pub const MEASURE_UNDEFINED: i32 = 0;
pub const MEASURE_EXACTLY: i32 = 1;
pub const OVERFLOW_HIDDEN: i32 = 1;
pub const OVERFLOW_SCROLL: i32 = 2;
pub const POSITION_ABSOLUTE: i32 = 2;
pub const WRAP: i32 = 1;

#[repr(C)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

pub type Measure = extern "C" fn(*const c_void, f32, i32, f32, i32) -> Size;

unsafe extern "C" {
    pub fn YGConfigNew() -> Config;
    pub fn YGConfigFree(config: Config);
    pub fn YGConfigSetPointScaleFactor(config: Config, factor: f32);
    pub fn YGNodeNewWithConfig(config: Config) -> Node;
    pub fn YGNodeFreeRecursive(node: Node);
    pub fn YGNodeInsertChild(node: Node, child: Node, index: usize);
    pub fn YGNodeGetChildCount(node: Node) -> usize;
    pub fn YGNodeGetChild(node: Node, index: usize) -> Node;
    pub fn YGNodeSetContext(node: Node, context: *mut c_void);
    pub fn YGNodeGetContext(node: *const c_void) -> *mut c_void;
    pub fn YGNodeSetMeasureFunc(node: Node, measure: Measure);
    pub fn YGNodeCalculateLayout(node: Node, width: f32, height: f32, direction: i32);
    pub fn YGNodeLayoutGetLeft(node: Node) -> f32;
    pub fn YGNodeLayoutGetTop(node: Node) -> f32;
    pub fn YGNodeLayoutGetWidth(node: Node) -> f32;
    pub fn YGNodeLayoutGetHeight(node: Node) -> f32;
    pub fn YGNodeStyleSetFlexDirection(node: Node, direction: i32);
    pub fn YGNodeStyleSetJustifyContent(node: Node, justify: i32);
    pub fn YGNodeStyleSetAlignItems(node: Node, align: i32);
    pub fn YGNodeStyleSetAlignSelf(node: Node, align: i32);
    pub fn YGNodeStyleSetPositionType(node: Node, position: i32);
    pub fn YGNodeStyleSetFlexWrap(node: Node, wrap: i32);
    pub fn YGNodeStyleSetOverflow(node: Node, overflow: i32);
    pub fn YGNodeStyleSetDisplay(node: Node, display: i32);
    pub fn YGNodeStyleSetFlexGrow(node: Node, grow: f32);
    pub fn YGNodeStyleSetFlexShrink(node: Node, shrink: f32);
    pub fn YGNodeStyleSetFlexBasis(node: Node, basis: f32);
    pub fn YGNodeStyleSetFlexBasisAuto(node: Node);
    pub fn YGNodeStyleSetPosition(node: Node, edge: i32, position: f32);
    pub fn YGNodeStyleSetMargin(node: Node, edge: i32, margin: f32);
    pub fn YGNodeStyleSetMarginAuto(node: Node, edge: i32);
    pub fn YGNodeStyleSetPadding(node: Node, edge: i32, padding: f32);
    pub fn YGNodeStyleSetBorder(node: Node, edge: i32, border: f32);
    pub fn YGNodeStyleSetGap(node: Node, gutter: i32, gap: f32);
    pub fn YGNodeStyleSetWidth(node: Node, width: f32);
    pub fn YGNodeStyleSetHeight(node: Node, height: f32);
    pub fn YGNodeStyleSetHeightAuto(node: Node);
    pub fn YGNodeStyleSetMaxWidth(node: Node, width: f32);
    pub fn YGNodeStyleSetMaxWidthPercent(node: Node, width: f32);
    pub fn YGNodeStyleSetMaxHeight(node: Node, height: f32);
    pub fn YGNodeStyleSetMinHeightPercent(node: Node, height: f32);
    pub fn YGNodeStyleSetMaxHeightPercent(node: Node, height: f32);
    pub fn YGNodeStyleSetHeightPercent(node: Node, height: f32);
    pub fn YGNodeStyleSetMinWidth(node: Node, width: f32);
    pub fn YGNodeStyleSetMinWidthPercent(node: Node, width: f32);
    pub fn YGNodeStyleSetMinHeight(node: Node, height: f32);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    const HEADER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/yoga/yoga/YGEnums.h"
    ));

    fn header_values() -> HashMap<String, i64> {
        let mut values = HashMap::new();

        for block in HEADER.split("YG_ENUM_DECL(").skip(1) {
            let body = &block[..block.find(')').unwrap_or(block.len())];
            let mut next = 0;

            for entry in body.split(',').skip(1) {
                let (name, explicit) = match entry.split_once('=') {
                    Some((name, value)) => (name.trim(), value.trim().parse().ok()),
                    None => (entry.trim(), None),
                };

                let value = explicit.unwrap_or(next);
                values.insert(name.to_owned(), value);
                next = value + 1;
            }
        }

        values
    }

    #[test]
    fn constants_match_the_vendored_yoga_enums() {
        let values = header_values();

        for (constant, name) in [
            (super::ALIGN_START, "YGAlignFlexStart"),
            (super::ALIGN_CENTER, "YGAlignCenter"),
            (super::ALIGN_END, "YGAlignFlexEnd"),
            (super::ALIGN_STRETCH, "YGAlignStretch"),
            (super::ALIGN_BASELINE, "YGAlignBaseline"),
            (super::DIRECTION_LTR, "YGDirectionLTR"),
            (super::DIRECTION_RTL, "YGDirectionRTL"),
            (super::DISPLAY_NONE, "YGDisplayNone"),
            (super::EDGE_LEFT, "YGEdgeLeft"),
            (super::EDGE_TOP, "YGEdgeTop"),
            (super::EDGE_RIGHT, "YGEdgeRight"),
            (super::EDGE_BOTTOM, "YGEdgeBottom"),
            (super::EDGE_ALL, "YGEdgeAll"),
            (super::FLEX_COLUMN, "YGFlexDirectionColumn"),
            (super::FLEX_ROW, "YGFlexDirectionRow"),
            (super::GUTTER_COLUMN, "YGGutterColumn"),
            (super::GUTTER_ROW, "YGGutterRow"),
            (super::GUTTER_ALL, "YGGutterAll"),
            (super::JUSTIFY_START, "YGJustifyFlexStart"),
            (super::JUSTIFY_CENTER, "YGJustifyCenter"),
            (super::JUSTIFY_END, "YGJustifyFlexEnd"),
            (super::JUSTIFY_BETWEEN, "YGJustifySpaceBetween"),
            (super::JUSTIFY_AROUND, "YGJustifySpaceAround"),
            (super::JUSTIFY_EVENLY, "YGJustifySpaceEvenly"),
            (super::MEASURE_UNDEFINED, "YGMeasureModeUndefined"),
            (super::MEASURE_EXACTLY, "YGMeasureModeExactly"),
            (super::OVERFLOW_HIDDEN, "YGOverflowHidden"),
            (super::OVERFLOW_SCROLL, "YGOverflowScroll"),
            (super::POSITION_ABSOLUTE, "YGPositionTypeAbsolute"),
            (super::WRAP, "YGWrapWrap"),
        ] {
            assert_eq!(Some(&i64::from(constant)), values.get(name), "{name}");
        }
    }
}
