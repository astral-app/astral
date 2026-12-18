use crate::algorithm::align::resolve_child_alignment;
use crate::algorithm::flex_direction::is_column;
use crate::algorithm::ordered_children::ordered_children;
use crate::enums::{Align, Dimension, Display, PhysicalEdge, PositionType};
use crate::node::Node;

pub fn calculate_baseline(node: &Node) -> f32 {
    if node.has_baseline_func() {
        let baseline = node.baseline(
            node.layout.measured_dimension(Dimension::Width),
            node.layout.measured_dimension(Dimension::Height),
        );
        assert!(
            !baseline.is_nan(),
            "Expect custom baseline function to not return NaN"
        );
        return baseline;
    }

    let mut baseline_child: Option<&Node> = None;
    for child in ordered_children(node) {
        let child = unsafe { &*child };
        if child.style.position_type == PositionType::Absolute
            || child.style.display == Display::None
        {
            continue;
        }
        if child.line_index > 0 {
            break;
        }
        if resolve_child_alignment(node, child) == Align::Baseline || child.is_reference_baseline {
            baseline_child = Some(child);
            break;
        }
        if baseline_child.is_none() {
            baseline_child = Some(child);
        }
    }

    let Some(child) = baseline_child else {
        return node.layout.measured_dimension(Dimension::Height);
    };
    calculate_baseline(child) + child.layout.position(PhysicalEdge::Top)
}

pub fn is_baseline_layout(node: &Node) -> bool {
    if is_column(node.style.flex_direction) {
        return false;
    }
    if node.style.align_items == Align::Baseline {
        return true;
    }
    node.layout_children().into_iter().any(|child| {
        let child = unsafe { &*child };
        child.style.position_type != PositionType::Absolute
            && child.style.display != Display::None
            && child.style.align_self == Align::Baseline
    })
}
