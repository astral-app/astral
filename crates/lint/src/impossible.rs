use crate::syntax::concrete::{Node, parse};

const NOTHING: [&str; 2] = ["nil", "false"];

pub struct Finding {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub message: String,
}

fn unwrapped(mut node: Node) -> Node {
    while node.kind() == "parenthesized_expression" {
        let Some(inside) = node.children().find(|child| child.is_named()) else {
            return node;
        };

        node = inside;
    }

    node
}

fn sides<'t>(node: Node<'t>, operator: &str) -> Option<(Node<'t>, Node<'t>)> {
    let joined = node.children().any(|child| child.kind() == operator);

    (node.kind() == "binary_expression" && joined).then_some(())?;

    Some((
        node.child_by_field_name("left")?,
        node.child_by_field_name("right")?,
    ))
}

fn collect(source: &str, node: Node, found: &mut Vec<Finding>) {
    if let Some((choice, _)) = sides(node, "or")
        && let Some((_, value)) = sides(unwrapped(choice), "and")
    {
        let value = &source[value.start_byte()..value.end_byte()];

        if NOTHING.contains(&value) {
            found.push(Finding {
                start: node.start_byte(),
                end: node.end_byte(),
                line: source[..node.start_byte()].matches('\n').count() + 1,
                message: format!(
                    "`and {value} or` never gives {value}: it always goes on to what follows `or`. Turn the condition around and put {value} last"
                ),
            });
        }
    }

    for child in node.children() {
        collect(source, child, found);
    }
}

/// Every `a and nil or b`, which is `b` whatever `a` is.
pub fn findings(source: &str) -> Vec<Finding> {
    if !source.contains("and nil") && !source.contains("and false") {
        return Vec::new();
    }

    let mut found = Vec::new();
    collect(source, parse(source).root_node(), &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::findings;

    fn lines(source: &str) -> Vec<usize> {
        findings(source)
            .iter()
            .map(|finding| finding.line)
            .collect()
    }

    #[test]
    fn a_first_value_that_never_comes_out_is_found() {
        assert_eq!(
            lines(
                "local a = x and nil or y\nlocal b = f((x and false) or y)\nlocal c = x != \"\" and nil or t(\"A\")\n"
            ),
            [1, 2, 3]
        );
    }

    #[test]
    fn values_that_do_come_out_are_left_alone() {
        assert_eq!(
            lines(
                "local a = x and y or nil\nlocal b = x and nil\nlocal c = x and nil == y or z\nlocal d = \"x and nil or y\"\n"
            ),
            [0usize; 0]
        );
    }
}
