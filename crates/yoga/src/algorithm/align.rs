use crate::algorithm::flex_direction::is_column;
use crate::enums::{Align, Display, Justify};
use crate::node::Node;

pub fn resolve_child_alignment(node: &Node, child: &Node) -> Align {
    let align = if child.style.align_self == Align::Auto {
        node.style.align_items
    } else {
        child.style.align_self
    };
    if node.style.display == Display::Flex
        && align == Align::Baseline
        && is_column(node.style.flex_direction)
    {
        return Align::FlexStart;
    }
    align
}

pub fn fallback_align(align: Align) -> Align {
    match align {
        Align::SpaceBetween | Align::Stretch | Align::SpaceAround | Align::SpaceEvenly => {
            Align::FlexStart
        }
        other => other,
    }
}

pub fn fallback_justify(justify: Justify) -> Justify {
    match justify {
        Justify::SpaceBetween | Justify::SpaceAround | Justify::SpaceEvenly => Justify::FlexStart,
        other => other,
    }
}
