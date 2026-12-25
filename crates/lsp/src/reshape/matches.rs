use astral_lint::syntax::concrete::Node;

use super::Selection;
use super::place::is_written_out;
use super::reader::{Reader, ancestors, is_block, span};
use crate::analysis::Span;
use crate::navigation::Edit;

type Found = Result<(Vec<Edit>, Option<usize>), String>;

/// One test in a condition: what it tests, and the pattern that does the same.
struct Test<'s> {
    subject: &'s str,
    pattern: String,
}

fn is_path(node: Node) -> bool {
    match node.kind() {
        "identifier" => true,
        "dot_index_expression" => node.child_by_field_name("table").is_some_and(is_path),
        _ => false,
    }
}

/// The tests that `or` joins in a condition, when each of them compares a path with a value.
fn tests<'s>(reader: &Reader<'s>, condition: Node) -> Option<Vec<Test<'s>>> {
    let side = |field: &str| condition.child_by_field_name(field);

    match condition.kind() {
        "parenthesized_expression" => tests(reader, condition.named_children().first().copied()?),
        "record_test" => {
            let subject = side("value").filter(|value| is_path(*value))?;
            let kind = side("record")?;

            Some(vec![Test {
                subject: reader.of_node(subject),
                pattern: format!("is {}", reader.of_node(kind)),
            }])
        }
        "binary_expression" => {
            let (left, right) = (side("left")?, side("right")?);

            match reader.of_node(side("operator")?) {
                "or" => {
                    let mut found = tests(reader, left)?;
                    found.extend(tests(reader, right)?);
                    Some(found)
                }
                "==" => {
                    let (subject, value) = if is_written_out(left) {
                        (right, left)
                    } else {
                        (left, right)
                    };
                    let is_value = is_written_out(value)
                        || is_path(value) && value.kind() == "dot_index_expression";

                    (is_path(subject) && is_value).then(|| {
                        vec![Test {
                            subject: reader.of_node(subject),
                            pattern: reader.of_node(value).to_owned(),
                        }]
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

struct Branch<'t> {
    condition: Option<Node<'t>>,
    /// Everything between `then` or `else` and the next branch.
    body: Span,
}

fn branches<'t>(statement: Node<'t>) -> Vec<Branch<'t>> {
    let alternatives = statement.children_by_field_name("alternative");
    let mut ends: Vec<usize> = alternatives.iter().map(Node::start_byte).collect();
    ends.push(
        statement
            .children()
            .last()
            .map_or(statement.end_byte(), |end| end.start_byte()),
    );

    std::iter::once(statement)
        .chain(alternatives)
        .zip(ends)
        .filter_map(|(branch, end)| {
            let opening = branch
                .children()
                .find(|child| matches!(child.kind(), "then" | "else"))?;

            Some(Branch {
                condition: branch.child_by_field_name("condition"),
                body: Span {
                    start: opening.end_byte(),
                    end,
                },
            })
        })
        .collect()
}

pub(super) fn rewritten(reader: &Reader, selection: Selection) -> Option<Found> {
    let inner = reader.around(selection.start, selection.start);
    let statement = std::iter::once(inner)
        .chain(ancestors(inner))
        .take_while(|node| !is_block(*node))
        .find(|node| node.kind() == "if_statement")?;
    let found = branches(statement);
    let conditions: Vec<Node> = found.iter().filter_map(|branch| branch.condition).collect();
    let first = tests(reader, *conditions.first()?)?;

    (conditions.len() > 1).then(|| rewrite(reader, statement, &found, first[0].subject))
}

fn rewrite(reader: &Reader, statement: Node, found: &[Branch], subject: &str) -> Found {
    let indent = reader.indent(statement.start_byte());
    let mut text = format!("match {subject} do");
    let mut read = 0;

    for branch in found {
        let pattern = match branch.condition {
            Some(condition) => {
                let tests = tests(reader, condition)
                    .filter(|tests| tests.iter().all(|test| test.subject == subject))
                    .ok_or_else(|| {
                        format!("not every condition compares '{subject}' with a value")
                    })?;
                let patterns: Vec<String> = tests.into_iter().map(|test| test.pattern).collect();

                patterns.join(", ")
            }
            None => "_".to_owned(),
        };

        text.push_str(&format!("\n{indent}case {pattern} then"));
        text.push_str(&body_text(reader, branch.body, indent));
        read += comments_in(reader, branch.body);
    }

    if read != comments_in(reader, span(statement)) {
        return Err("a comment stands inside of a condition".into());
    }

    text.push_str(&format!("\n{indent}end"));

    Ok((
        vec![Edit {
            span: span(statement),
            text,
        }],
        None,
    ))
}

fn comments_in(reader: &Reader, part: Span) -> usize {
    reader
        .tree
        .comments()
        .iter()
        .filter(|[start, end]| part.start <= *start && *end <= part.end)
        .count()
}

/// The code of a branch, on lines of its own.
fn body_text(reader: &Reader, body: Span, indent: &str) -> String {
    let text = &reader.text[body.start..body.end];

    if text.trim().is_empty() {
        return String::new();
    }

    if text.contains('\n') {
        return text.trim_end().to_owned();
    }

    format!("\n{indent}\t{}", text.trim())
}
