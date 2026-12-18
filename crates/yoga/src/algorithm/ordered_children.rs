use crate::node::Node;

pub fn ordered_children(node: &Node) -> Vec<*mut Node> {
    let mut children = node.layout_children();
    let order = |child: &*mut Node| unsafe { (**child).style.order };
    if !children.is_sorted_by_key(order) {
        children.sort_by_key(order);
    }
    children
}
