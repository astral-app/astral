use std::fmt::Write;

use crate::analysis::analyse;
use crate::syntax::concrete::{Node, parse};

/// Defines the functions that a source from `with_values` calls.
pub const RUNTIME: &str = include_str!("assert_values.lua");

const ASSERT: &str = "assert";

const PLAIN: [&str; 9] = [
    "number",
    "string",
    "true",
    "false",
    "nil",
    "table_constructor",
    "function_definition",
    "lambda_expression",
    "vararg_expression",
];

const CHAINS: [&str; 2] = ["dot_index_expression", "bracket_index_expression"];

struct Edit {
    at: usize,
    /// Text that closes goes before text that opens in the same place.
    opens: bool,
    text: String,
}

struct Rewriter<'s> {
    source: &'s str,
    edits: Vec<Edit>,
    asserts: usize,
}

fn quoted(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut quoted = String::from("\"");

    for letter in words.join(" ").chars() {
        match letter {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(letter);
            }
            letter if letter.is_control() => {
                let _ = write!(quoted, "\\{:03}", u32::from(letter));
            }
            _ => quoted.push(letter),
        }
    }

    quoted.push('"');
    quoted
}

fn conjuncts<'t>(node: Node<'t>, source: &str, found: &mut Vec<Node<'t>>) {
    let is_and = node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| &source[operator.start_byte()..operator.end_byte()] == "and");

    if !is_and {
        found.push(node);
        return;
    }

    for side in ["left", "right"] {
        if let Some(side) = node.child_by_field_name(side) {
            conjuncts(side, source, found);
        }
    }
}

/// Whether a `?.` in the chain may skip the rest of it, which then has to stay in one piece.
fn may_skip(node: Node) -> bool {
    let skips = node
        .children()
        .any(|child| matches!(child.kind(), "?." | "?" | "?:"));

    skips
        || node
            .child_by_field_name("table")
            .or_else(|| node.child_by_field_name("name"))
            .is_some_and(may_skip)
}

impl Rewriter<'_> {
    fn text(&self, node: Node) -> &str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn wrap(&mut self, node: Node, opening: String) {
        self.edits.push(Edit {
            at: node.start_byte(),
            opens: true,
            text: opening,
        });
        self.edits.push(Edit {
            at: node.end_byte(),
            opens: false,
            text: ")".into(),
        });
    }

    fn record(&mut self, node: Node, conjunct: usize, role: &str) {
        let opening = format!(
            "assert_part({}, {conjunct}, {}, {role}, ",
            self.asserts,
            quoted(self.text(node))
        );

        self.wrap(node, opening);
    }

    /// Records the values that decide what `node` is, each where it is evaluated anyway.
    fn parts(&mut self, node: Node, conjunct: usize) {
        match node.kind() {
            "parenthesized_expression" => {
                for inner in node.named_children() {
                    self.parts(inner, conjunct);
                }
            }
            "binary_expression" => {
                for side in ["left", "right"] {
                    if let Some(side) = node.child_by_field_name(side) {
                        self.parts(side, conjunct);
                    }
                }
            }
            "unary_expression" => {
                let Some(operand) = node.child_by_field_name("operand") else {
                    return;
                };

                if self.source[node.start_byte()..].starts_with('#') {
                    self.record(node, conjunct, "\"value\"");
                    self.table(operand, conjunct);
                } else {
                    self.parts(operand, conjunct);
                }
            }
            "identifier" | "function_call" | "safe_index_expression" => {
                self.record(node, conjunct, "\"value\"");
            }
            kind if CHAINS.contains(&kind) => {
                self.record(node, conjunct, "\"value\"");

                if !may_skip(node)
                    && let Some(table) = node.child_by_field_name("table")
                {
                    self.table(table, conjunct);
                }

                if kind == "bracket_index_expression"
                    && let Some(key) = node.child_by_field_name("field")
                {
                    self.parts(key, conjunct);
                }
            }
            _ => {}
        }
    }

    /// Records the table that a field is read from.
    fn table(&mut self, node: Node, conjunct: usize) {
        let is_api = self.text(node).split('.').next() == Some("astral");

        if !is_api && (node.kind() == "identifier" || CHAINS.contains(&node.kind())) {
            self.record(node, conjunct, "\"table\"");
        }
    }

    fn assertion(&mut self, call: Node, condition: Node, rest: &[Node]) {
        let mut found = Vec::new();
        conjuncts(condition, self.source, &mut found);
        self.asserts += 1;

        let texts: Vec<String> = found.iter().map(|node| quoted(self.text(*node))).collect();
        let line = self.source[..call.start_byte()].matches('\n').count() + 1;
        let name = call.child_by_field_name("name").unwrap_or(call);

        self.edits.push(Edit {
            at: name.end_byte(),
            opens: true,
            text: "_shown".into(),
        });
        self.edits.push(Edit {
            at: condition.start_byte(),
            opens: true,
            text: format!(
                "assert_open({}, {line}, {{ {} }}), ",
                self.asserts,
                texts.join(", ")
            ),
        });

        for (index, node) in found.iter().enumerate() {
            let is_single_call = found.len() == 1 && node.kind() == "function_call";

            if !is_single_call && !PLAIN.contains(&node.kind()) {
                self.parts(*node, index + 1);
            }
        }

        for node in rest {
            self.visit(*node);
        }
    }

    fn visit(&mut self, node: Node) {
        if node.kind() == "function_call"
            && let Some(name) = node.child_by_field_name("name")
            && self.text(name) == ASSERT
            && !node.has_error()
            && let Some(arguments) = node.child_by_field_name("arguments")
            && self.source[arguments.start_byte()..].starts_with('(')
            && let [condition, rest @ ..] = arguments.named_children().as_slice()
            && condition.kind() != "named_argument"
        {
            self.assertion(node, *condition, rest);
            return;
        }

        for child in node.children() {
            self.visit(child);
        }
    }

    fn finished(mut self) -> String {
        self.edits
            .sort_by(|left, right| (left.at, left.opens).cmp(&(right.at, right.opens)));
        let mut out = String::with_capacity(self.source.len() * 2);
        let mut at = 0;

        for edit in &self.edits {
            out.push_str(&self.source[at..edit.at]);
            out.push_str(&edit.text);
            at = edit.at;
        }

        out.push_str(&self.source[at..]);
        out
    }
}

/// The source of a test whose `assert` calls also hand over the values that they check. Every
/// part is still evaluated once, in the same order and on the same line.
pub fn with_values(source: &str) -> String {
    let has_its_own = || {
        analyse(source)
            .symbols
            .iter()
            .any(|symbol| symbol.name == ASSERT)
    };

    if !source.contains(ASSERT) || has_its_own() {
        return source.to_owned();
    }

    let tree = parse(source);

    let mut rewriter = Rewriter {
        source,
        edits: Vec::new(),
        asserts: 0,
    };

    rewriter.visit(tree.root_node());
    rewriter.finished()
}
