use crate::lint::{Fix, Problem, Severity};
use crate::syntax::concrete::{Node, parse};

fn block_of(call: Node) -> Option<Node> {
    call.child_by_field_name("arguments")?
        .children()
        .last()
        .filter(|last| {
            last.kind() == "function_definition"
                && last.child(0).is_some_and(|first| first.kind() == "do")
        })
}

fn last_call(node: Node) -> Option<Node> {
    if node.kind() == "function_call" {
        return Some(node);
    }

    matches!(
        node.kind(),
        "variable_declaration"
            | "local_declaration"
            | "assignment_statement"
            | "return_statement"
            | "expression_list"
    )
    .then(|| node.children().last())
    .flatten()
    .and_then(last_call)
}

fn mentions(node: Node, source: &str, name: &str) -> bool {
    node.kind() == "identifier" && &source[node.start_byte()..node.end_byte()] == name
        || node.children().any(|child| mentions(child, source, name))
}

fn declared<'s>(statement: Node, source: &'s str) -> Vec<&'s str> {
    let mut found = Vec::new();
    let mut open: Vec<Node> = statement
        .children()
        .filter(|child| child.kind() != "expression_list")
        .collect();

    while let Some(node) = open.pop() {
        if node.kind() == "identifier" {
            found.push(&source[node.start_byte()..node.end_byte()]);
        }

        open.extend(
            node.children()
                .filter(|child| child.kind() != "expression_list"),
        );
    }

    found
}

fn problem(source: &str, statement: Node) -> Option<Problem> {
    let call = last_call(statement)?;
    let block = block_of(call)?;
    let before = source[..block.start_byte()].trim_end().len();
    let rest = &source[statement.end_byte()..];
    let rest = rest.lines().next().unwrap_or_default().trim_start();
    let is_on_one_line = !source[block.start_byte()..block.end_byte()].contains('\n');
    let goes_on = is_on_one_line && !rest.is_empty() && !rest.starts_with("--");
    let starts_next = statement
        .parent()
        .and_then(|parent| {
            parent
                .children()
                .find(|sibling| sibling.start_byte() >= statement.end_byte())
        })
        .is_some_and(|next| next.is_named());
    let is_local = matches!(
        statement.kind(),
        "variable_declaration" | "local_declaration"
    );
    let uses_its_own = is_local
        && declared(statement, source)
            .iter()
            .any(|name| mentions(block, source, name));

    if !(uses_its_own || goes_on && starts_next) {
        return None;
    }

    let callee = call.child_by_field_name("name")?;
    let callee = &source[callee.start_byte()..callee.end_byte()];

    Some(
        Problem::marking(
            source,
            block.start_byte(),
            block.end_byte(),
            Severity::Warning,
            format!(
                "This block is passed to '{callee}' instead of running here; put ';' before 'do', or a new line"
            ),
        )
        .with_fix(Fix {
            start: before,
            end: block.start_byte(),
            replacement: "; ".to_owned(),
            title: Some("Run the block here".to_owned()),
        }),
    )
}

fn collect(source: &str, node: Node, found: &mut Vec<Problem>) {
    if matches!(node.kind(), "chunk" | "block") {
        found.extend(
            node.children()
                .filter_map(|statement| problem(source, statement)),
        );
    }

    for child in node.children() {
        collect(source, child, found);
    }
}

/// `do` blocks that look like a scope of their own, but are an argument of the call before them.
pub fn problems(source: &str) -> Vec<Problem> {
    let mut found = Vec::new();
    collect(source, parse(source).root_node(), &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::problems;

    #[test]
    fn a_block_that_reads_as_a_scope_is_found() {
        for (source, fixed) in [
            (
                "local x = f(1) do x = 2 end return x",
                "local x = f(1); do x = 2 end return x",
            ),
            (
                "local x = a.b(1) do\n\tprint(x)\nend\n",
                "local x = a.b(1); do\n\tprint(x)\nend\n",
            ),
            ("f() do g() end h()", "f(); do g() end h()"),
        ] {
            let found = problems(source);
            assert_eq!(found.len(), 1, "{source}");
            let fix = found[0].fix.as_ref().unwrap();
            assert_eq!(
                format!(
                    "{}{}{}",
                    &source[..fix.start],
                    fix.replacement,
                    &source[fix.end..]
                ),
                fixed
            );
        }
    }

    #[test]
    fn a_block_that_is_meant_for_the_call_is_fine() {
        for source in [
            "after(5) do f() end",
            "after(5) do f() end -- later",
            "local timer = after(5) do\n\tf()\nend\nprint(timer)\n",
            "if on then after(5) do f() end end",
            "f(1); do g() end h()",
            "f(1)\ndo g() end h()",
            "while f(x) do g() end h()",
        ] {
            assert_eq!(problems(source).len(), 0, "{source}");
        }
    }
}
