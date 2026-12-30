use crate::syntax::concrete::{Node, parse};

const NOTHING: [&str; 2] = ["nil", "false"];
const NULL: &str = "astral.json.null";

const ALWAYS_TRUE: &str = "`astral.json.null` counts as true in a condition. Compare with it instead: `value == astral.json.null`";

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

fn text<'s>(source: &'s str, node: Node) -> &'s str {
    &source[node.start_byte()..node.end_byte()]
}

fn line_of(source: &str, node: Node) -> usize {
    source[..node.start_byte()].matches('\n').count() + 1
}

fn null_names<'s>(source: &'s str, node: Node, names: &mut Vec<&'s str>) {
    if node.kind() == "variable_declaration"
        && let Some((name, NULL)) = text(source, node)
            .strip_prefix("local ")
            .and_then(|declared| declared.split_once(" = "))
    {
        names.push(name.trim_end_matches(" <const>"));
    }

    for child in node.children() {
        null_names(source, child, names);
    }
}

/// What is only looked at for being true or false.
fn tested(node: Node) -> Option<Node> {
    match node.kind() {
        "unary_expression" if node.children().any(|child| child.kind() == "not") => {
            node.child_by_field_name("operand")
        }
        "binary_expression" => sides(node, "and")
            .or_else(|| sides(node, "or"))
            .map(|(left, _)| left),
        _ => node.child_by_field_name("condition"),
    }
}

fn collect_null_conditions(source: &str, node: Node, names: &[&str], found: &mut Vec<Finding>) {
    if let Some(condition) = tested(node).map(unwrapped)
        && names.contains(&text(source, condition))
    {
        found.push(Finding {
            start: condition.start_byte(),
            end: condition.end_byte(),
            line: line_of(source, condition),
            message: ALWAYS_TRUE.to_owned(),
        });
    }

    for child in node.children() {
        collect_null_conditions(source, child, names, found);
    }
}

fn null_conditions(source: &str, found: &mut Vec<Finding>) {
    if !source.contains(NULL) {
        return;
    }

    let tree = parse(source);
    let mut names = vec![NULL];
    null_names(source, tree.root_node(), &mut names);
    collect_null_conditions(source, tree.root_node(), &names, found);
}

fn collect(source: &str, node: Node, found: &mut Vec<Finding>) {
    if let Some((choice, _)) = sides(node, "or")
        && let Some((_, value)) = sides(unwrapped(choice), "and")
    {
        let value = text(source, value);

        if NOTHING.contains(&value) {
            found.push(Finding {
                start: node.start_byte(),
                end: node.end_byte(),
                line: line_of(source, node),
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

/// Every `a and nil or b`, which is `b` whatever `a` is, and every condition that asks whether JSON's null is true.
pub fn findings(source: &str) -> Vec<Finding> {
    let mut found = Vec::new();

    if source.contains("and nil") || source.contains("and false") {
        collect(source, parse(source).root_node(), &mut found);
    }

    null_conditions(source, &mut found);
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

    #[test]
    fn null_as_a_condition_is_found() {
        assert_eq!(
            lines(
                "local NULL = astral.json.null\nif NULL then f() end\nlocal a = not astral.json.null\nlocal b = (NULL) or 1\nwhile astral.json.null do f() end\nlocal c = NULL ? 1 : 2\n"
            ),
            [2, 3, 4, 5, 6]
        );
    }

    #[test]
    fn null_as_a_value_is_left_alone() {
        assert_eq!(
            lines(
                "local NULL = astral.json.null\nif value == NULL then f(NULL) end\nvalue.name = astral.json.null\nlocal a = x and NULL or y\n"
            ),
            [0usize; 0]
        );
    }
}
