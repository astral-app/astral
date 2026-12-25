use astral_lint::syntax::concrete::Node;

use super::reader::{Reader, below, is_function};

const SOMETIMES: &str = "the value isn't always needed here";
const REPEATED: &str = "the loop works the value out again each time";
const ELSEWHERE: &str = "a value here can't stand on its own";

fn is_safe_chain(node: Node) -> bool {
    let is_safe = node.kind() == "safe_index_expression"
        || node
            .children()
            .any(|child| matches!(child.kind(), "?" | "?:" | "?."));

    is_safe
        || node
            .child_by_field_name("table")
            .or_else(|| node.child_by_field_name("name"))
            .is_some_and(is_safe_chain)
}

/// Whether `outer` works `inner` out exactly once whenever it runs itself.
fn reads_once(inner: Node, outer: Node, reader: &Reader) -> Result<(), String> {
    let field = inner.field_name();

    let is_fine = match outer.kind() {
        "arguments" => {
            return if outer.parent().is_some_and(is_safe_chain) {
                Err(SOMETIMES.into())
            } else {
                Ok(())
            };
        }
        "function_call"
        | "named_argument"
        | "expression_list"
        | "parenthesized_expression"
        | "unary_expression"
        | "table_constructor"
        | "field"
        | "interpolated_string"
        | "interpolation"
        | "return_statement"
        | "assignment_statement"
        | "compound_assignment_statement"
        | "variable_declaration"
        | "variable_list"
        | "record_test"
        | "membership_expression"
        | "dot_index_expression"
        | "method_index_expression"
        | "for_statement"
        | "for_generic_clause"
        | "for_numeric_clause"
        | "for_as_clause" => true,
        "safe_index_expression" => field == Some("table"),
        "bracket_index_expression" => field == Some("table") || !is_safe_chain(outer),
        "binary_expression" => {
            let is_choice = outer
                .child_by_field_name("operator")
                .is_some_and(|operator| {
                    matches!(reader.of_node(operator), "and" | "or" | "??" | "&&" | "||")
                });

            !is_choice || field == Some("left")
        }
        "if_statement" | "ternary_expression" | "if_expression" => field == Some("condition"),
        "switch_statement" | "match_statement" | "switch_expression" | "match_expression" => {
            field == Some("value")
        }
        "while_statement" | "repeat_statement" => return Err(REPEATED.into()),
        "try_expression" => return Err("'try' needs everything that the call gives".into()),
        "elseif_statement" => false,
        _ => return Err(ELSEWHERE.into()),
    };

    if is_fine {
        Ok(())
    } else {
        Err(SOMETIMES.into())
    }
}

/// Whether a value is written out, so that working it out has no effect and needs nothing.
pub(super) fn is_written_out(value: Node) -> bool {
    matches!(value.kind(), "number" | "string" | "true" | "false" | "nil")
}

/// Whether a value only depends on variables that never change.
pub(super) fn is_steady(value: Node, reader: &Reader) -> bool {
    match value.kind() {
        "identifier" => reader
            .symbol(value)
            .is_some_and(|symbol| reader.writes(symbol).is_empty()),
        "binary_expression" => ["left", "right"].iter().all(|side| {
            value
                .child_by_field_name(side)
                .is_some_and(|side| is_steady(side, reader))
        }),
        "unary_expression" => value
            .child_by_field_name("operand")
            .is_some_and(|operand| is_steady(operand, reader)),
        "parenthesized_expression" => value
            .named_children()
            .first()
            .is_some_and(|inner| is_steady(*inner, reader)),
        _ => is_written_out(value),
    }
}

fn runs_code(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_call" | "new_expression" | "pipe_expression"
    )
}

/// What `statement` works out before it reaches `place`, without the code in functions.
fn before<'t>(statement: Node<'t>, place: Node) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut waiting = vec![statement];

    while let Some(node) = waiting.pop() {
        if node.end_byte() <= place.start_byte() {
            found.push(node);
        }

        if !is_function(node) && node.start_byte() < place.start_byte() {
            waiting.extend(node.children());
        }
    }

    found
}

/// Whether `value` can be worked out right before `statement` instead of at `place`, or the other
/// way around, without a difference.
pub(super) fn moves_freely(
    reader: &Reader,
    value: Node,
    place: Node,
    statement: Node,
) -> Result<(), String> {
    let mut inner = place;

    while inner != statement {
        let Some(outer) = inner.parent() else {
            return Err(ELSEWHERE.into());
        };

        reads_once(inner, outer, reader)?;
        inner = outer;
    }

    let does_something = runs_code(value) || below(value).into_iter().any(runs_code);
    let earlier = before(statement, place);

    if earlier.iter().any(|node| runs_code(*node)) {
        return Err("a call before it in the same statement would run later".into());
    }

    let is_called = |node: &Node| {
        node.field_name() == Some("name")
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == "function_call")
    };

    let may_change = |node: &Node| match node.kind() {
        "dot_index_expression" | "safe_index_expression" | "bracket_index_expression" => {
            !is_called(node)
                && node.field_name() != Some("table")
                && node
                    .parent()
                    .is_none_or(|parent| parent.kind() != "variable_list")
        }
        "identifier" => reader
            .symbol(*node)
            .is_some_and(|symbol| !reader.writes(symbol).is_empty()),
        _ => false,
    };

    if does_something && earlier.iter().any(may_change) {
        return Err("it could change what the statement reads before it".into());
    }

    Ok(())
}

/// Whether everything that a call or `...` gives counts at this place, not only the first value.
pub(super) fn takes_all(place: Node) -> Result<bool, String> {
    let Some(parent) = place.parent() else {
        return Ok(false);
    };

    let is_last = |list: Node| {
        list.named_children()
            .last()
            .is_some_and(|last| *last == place)
    };

    Ok(match parent.kind() {
        "field" => {
            parent.child_by_field_name("name").is_none()
                && parent
                    .parent()
                    .and_then(|table| table.named_children().last().copied())
                    == Some(parent)
        }
        "arguments" => is_last(parent),
        "expression_list" => {
            let holder = parent.parent();
            let names = holder
                .filter(|holder| holder.kind() == "assignment_statement")
                .and_then(|holder| {
                    holder
                        .children()
                        .find(|child| child.kind() == "variable_list")
                })
                .map(|list| list.children_by_field_name("name").len());

            is_last(parent) && names != Some(parent.named_children().len())
        }
        _ => false,
    })
}
