//! Finds the functions a plugin's source gives to the `astral` API.

use std::collections::BTreeSet;

use astral_lint::syntax::concrete::{Node, parse};
use serde::Serialize;

const API: &str = "astral.";
const LONGEST_SUBJECT: usize = 60;

/// A function given to an API call, by where it stands among the call's arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Handler {
    pub at: usize,
    pub line: usize,
    pub call: String,
    pub subject: String,
}

fn text<'a>(source: &'a str, node: &Node) -> &'a str {
    &source[node.start_byte()..node.end_byte()]
}

fn is_function(node: &Node) -> bool {
    matches!(node.kind(), "function_definition" | "lambda_expression")
}

fn api_call<'a>(source: &'a str, call: &Node) -> Option<&'a str> {
    let name = Some(call)
        .filter(|call| call.kind() == "function_call")?
        .child_by_field_name("name")?;

    (name.kind() == "dot_index_expression")
        .then(|| text(source, &name))
        .filter(|name| name.starts_with(API))
}

fn arguments<'t>(call: &Node<'t>) -> Vec<Node<'t>> {
    call.child_by_field_name("arguments")
        .map(|arguments| arguments.named_children())
        .unwrap_or_default()
}

/// The arguments of `call` that may be functions, when it calls the API.
pub(crate) fn given<'t>(source: &str, call: &Node<'t>) -> Vec<Node<'t>> {
    if api_call(source, call).is_none() {
        return Vec::new();
    }

    arguments(call)
        .into_iter()
        .filter(|argument| is_function(argument) || argument.kind() == "identifier")
        .collect()
}

fn line_of(source: &str, offset: usize) -> usize {
    source[..offset].matches('\n').count() + 1
}

fn named_functions<'a>(source: &'a str, node: Node, names: &mut BTreeSet<&'a str>) {
    match node.kind() {
        "function_declaration" => {
            names.extend(
                node.child_by_field_name("name")
                    .map(|name| text(source, &name)),
            );
        }
        "assignment_statement" => {
            let sides = node.named_children();

            if let [left, right] = sides.as_slice()
                && right.named_children().iter().any(is_function)
            {
                names.insert(text(source, left));
            }
        }
        _ => {}
    }

    for child in node.children() {
        named_functions(source, child, names);
    }
}

fn collect(source: &str, node: Node, names: &BTreeSet<&str>, found: &mut Vec<Handler>) {
    if let Some(call) = api_call(source, &node) {
        let arguments = arguments(&node);

        for (index, argument) in arguments.iter().enumerate() {
            if !is_function(argument) && !names.contains(text(source, argument)) {
                continue;
            }

            let subject = arguments[..index]
                .iter()
                .map(|earlier| text(source, earlier))
                .filter(|earlier| !earlier.contains('\n'))
                .collect::<Vec<_>>()
                .join(", ");

            found.push(Handler {
                at: argument.start_byte(),
                line: line_of(source, argument.start_byte()),
                call: call.to_owned(),
                subject: subject.chars().take(LONGEST_SUBJECT).collect(),
            });
        }
    }

    for child in node.children() {
        collect(source, child, names, found);
    }
}

/// Every function `source` gives to the API, in the order they are written.
pub fn handlers(source: &str) -> Vec<Handler> {
    let tree = parse(source);
    let mut names = BTreeSet::new();
    let mut found = Vec::new();
    named_functions(source, tree.root_node(), &mut names);
    collect(source, tree.root_node(), &names, &mut found);

    found
}
