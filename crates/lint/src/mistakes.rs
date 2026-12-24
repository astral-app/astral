use crate::lint::{Problem, Severity};
use crate::syntax::concrete::{Node, parse};

const SHOWN: usize = 20;
const TEXT_LENGTH: usize = 30;
const CLOSES: [&str; 5] = ["end", "until", ")", "}", "]"];

const CLOSERS: [&str; 11] = [
    "end", "until", "else", "elseif", "then", "do", "case", ")", "}", "]", ",",
];

fn mistakes_in<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    if node.is_error() || node.is_missing() {
        found.push(node);
        return;
    }

    for child in node.children() {
        mistakes_in(child, found);
    }
}

fn holds_statements(node: Node) -> bool {
    matches!(node.kind(), "chunk" | "block")
}

fn statement_of(mut node: Node) -> Node {
    while let Some(parent) = node.parent().filter(|parent| !holds_statements(*parent)) {
        node = parent;
    }

    node
}

/// Whether the statement is what a mistake before it on the same line left over.
fn follows_a_mistake(source: &str, statement: Node) -> bool {
    let Some(parent) = statement.parent().filter(|_| statement.is_error()) else {
        return false;
    };

    parent
        .children()
        .take_while(|sibling| *sibling != statement)
        .last()
        .is_some_and(|previous| {
            previous.has_error()
                && !source[previous.end_byte()..statement.start_byte()].contains('\n')
        })
}

fn message(node: Node, text: &str) -> String {
    if node.is_missing() {
        return match node.kind() {
            "identifier" => "expected a name".to_owned(),
            "expression" => "expected a value".to_owned(),
            kind if node.is_named() => format!("expected {}", kind.replace('_', " ")),
            kind => format!("expected '{kind}'"),
        };
    }

    let line: String = text
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(TEXT_LENGTH)
        .collect();

    if node.children().any(|child| child.is_named()) {
        return format!("'{line}' does nothing here; call it or assign it");
    }

    format!("unexpected '{line}'")
}

fn mark(source: &str, node: Node) -> (usize, usize) {
    let (start, end) = (node.start_byte(), node.end_byte());

    if start < end {
        return (start, end);
    }

    let before = source[..start].trim_end();

    if start < source.len() && !source[before.len()..start].contains('\n') {
        let word = source[start..]
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        let first = source[start..].chars().next().map_or(0, char::len_utf8);

        return (start, start + word.max(first));
    }

    let last = before.chars().next_back().map_or(0, char::len_utf8);

    (before.len() - last, before.len())
}

/// The line of the word that stands where something is missing.
fn line_of_next_word(source: &str, missing: Node) -> usize {
    let rest = &source[missing.start_byte()..];
    let next = source.len() - rest.trim_start().len();

    source[..next].matches('\n').count() + 1
}

/// The syntax mistakes besides the one the compiler stopped at on `known` line: one for each
/// statement, without the ones that only follow from an earlier mistake.
pub fn others(source: &str, known: usize) -> Vec<Problem> {
    let tree = parse(source);
    let mut found = Vec::new();
    let mut last = None;
    mistakes_in(tree.root_node(), &mut found);

    let mut problems: Vec<Problem> = Vec::new();

    for node in found {
        let statement = statement_of(node);
        let text = &source[node.start_byte()..node.end_byte()];
        let repeats = last.replace(statement) == Some(statement);

        if repeats || CLOSERS.contains(&text) || follows_a_mistake(source, statement) {
            continue;
        }

        if node.is_missing() && line_of_next_word(source, node) == known {
            continue;
        }

        let (start, end) = mark(source, node);
        let problem = Problem::marking(source, start, end, Severity::Error, message(node, text));
        let may_follow = problem.line > known || !problems.is_empty();

        if may_follow && node.is_missing() && CLOSES.contains(&node.kind()) {
            continue;
        }

        if problem.line != known && problems.last().is_none_or(|last| last.line != problem.line) {
            problems.push(problem);
        }
    }

    problems.truncate(SHOWN);
    problems
}

#[cfg(test)]
mod tests {
    use super::others;

    fn found(source: &str, known: usize) -> Vec<(usize, String, String)> {
        others(source, known)
            .into_iter()
            .map(|problem| {
                let line = source.lines().nth(problem.line - 1).unwrap();
                let marked = line
                    .chars()
                    .skip(problem.column.unwrap() - 1)
                    .take(problem.length.unwrap())
                    .collect();
                (problem.line, marked, problem.message)
            })
            .collect()
    }

    #[test]
    fn every_statement_with_a_mistake_is_listed_once() {
        let source = "local a = 1 +\nlocal b = 2\nlocal fn f(x)\n\tif x print(x) end\n\tx.y\nend\nlocal 5 = 1\nprint(a, b)\n";
        let lines: Vec<usize> = found(source, 0)
            .into_iter()
            .map(|(line, ..)| line)
            .collect();

        assert_eq!(lines, [1, 4, 5, 7]);
        assert_eq!(
            found(source, 1)[0],
            (4, "print".into(), "expected 'then'".into())
        );
        assert_eq!(
            found(source, 1)[1],
            (
                5,
                "x.y".into(),
                "'x.y' does nothing here; call it or assign it".into()
            )
        );
    }

    #[test]
    fn what_follows_from_a_mistake_is_left_out() {
        assert_eq!(
            found("function f()\n\tg(function()\n\t\th()\n\t)\nend\n", 4),
            []
        );
        assert_eq!(found("fn f()\n\tg(1,\nend\n", 3), []);
        assert_eq!(found("local x =\nlocal y = 2\n", 2), []);
        assert_eq!(found("local x = 5 5\nprint(x)\n", 1), []);
        assert_eq!(found("local x = 1\nprint(x)\n", 1), []);
    }
}
