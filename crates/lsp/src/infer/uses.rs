use std::collections::{HashMap, HashSet};

use astral_lint::syntax::concrete::Node;

use super::certain::Sources;
use super::walk::{Writes, is_function};
use crate::analysis::Analysis;

/// Built-in functions that only read the tables they get, or that add what `Walker` keeps track of.
const READERS: [&str; 34] = [
    "dumpvar",
    "ipairs",
    "json.encode",
    "next",
    "pairs",
    "print",
    "rawequal",
    "rawget",
    "rawlen",
    "table.back",
    "table.checkall",
    "table.chunk",
    "table.concat",
    "table.contains",
    "table.countvalues",
    "table.deduped",
    "table.filtered",
    "table.find",
    "table.findindex",
    "table.findkey",
    "table.foreach",
    "table.insert",
    "table.isarray",
    "table.keys",
    "table.max",
    "table.min",
    "table.remove",
    "table.reversed",
    "table.size",
    "table.slice",
    "table.sort",
    "table.sorted",
    "table.unpack",
    "table.values",
];

const PLAIN: [&str; 4] = ["tostring", "type", "unpack", "assert"];

/// What is known about every place that names a variable.
#[derive(Default)]
pub struct Uses {
    /// Tables that only this code fills, so that all their items are known.
    pub filled: HashSet<usize>,
    /// Functions that are only called by their name, with the number of their calls.
    pub called: HashMap<usize, usize>,
}

struct Reader<'s> {
    source: &'s str,
    symbols: &'s HashMap<usize, usize>,
    analysis: &'s Analysis,
    shared: HashSet<usize>,
    passed: HashSet<usize>,
    calls: HashMap<usize, usize>,
}

fn is_field(node: Node, field: &str) -> bool {
    node.field_name() == Some(field)
}

impl Reader<'_> {
    fn text(&self, node: Node) -> &str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn only_reads(&self, call: Node) -> bool {
        call.child_by_field_name("name").is_some_and(|name| {
            let name = self.text(name);

            READERS.contains(&name) || PLAIN.contains(&name) || name.starts_with("astral.")
        })
    }

    /// Whether nothing else can hold on to the table that `node` names and fill it unseen.
    fn keeps_table(&self, node: Node) -> bool {
        let Some(parent) = node.parent() else {
            return false;
        };

        match parent.kind() {
            "dot_index_expression"
            | "safe_index_expression"
            | "bracket_index_expression"
            | "append_expression" => is_field(node, "table"),
            "method_index_expression" => {
                let method = parent.child_by_field_name("method");

                is_field(node, "table")
                    && method.is_some_and(|method| {
                        READERS.contains(&format!("table.{}", self.text(method)).as_str())
                    })
            }
            "unary_expression" => !self.text(parent).starts_with("..."),
            "binary_expression" => parent
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(self.text(operator), "==" | "~=" | "!=")),
            "arguments" => parent.parent().is_some_and(|call| self.only_reads(call)),
            "for_generic_clause" | "for_as_clause" => true,
            "interpolation" | "return_statement" => true,
            "expression_list" => parent.parent().is_some_and(|outer| {
                matches!(outer.kind(), "return_statement" | "for_generic_clause")
            }),
            "field" => {
                is_field(node, "value")
                    && parent.parent().is_some_and(|table| {
                        table.kind() == "table_constructor" && self.keeps_table(table)
                    })
            }
            "parenthesized_expression" => self.keeps_table(parent),
            _ => false,
        }
    }

    fn read(&mut self, node: Node) {
        if node.kind() == "identifier"
            && let Some(&symbol) = self.symbols.get(&node.start_byte())
            && self.analysis.symbols[symbol].definition.start != node.start_byte()
        {
            let is_call = is_field(node, "name")
                && node
                    .parent()
                    .is_some_and(|parent| parent.kind() == "function_call");

            if is_call {
                *self.calls.entry(symbol).or_default() += 1;
            } else {
                self.passed.insert(symbol);
            }

            if !self.keeps_table(node) {
                self.shared.insert(symbol);
            }
        }

        for child in node.children() {
            self.read(child);
        }
    }
}

/// The function that a symbol always is, by the place where it starts.
fn functions<'t>(
    node: Node<'t>,
    symbols: &HashMap<usize, usize>,
    found: &mut HashMap<usize, usize>,
) {
    if node.kind() == "function_declaration"
        && let Some(name) = node.child_by_field_name("name")
        && name.kind() == "identifier"
        && let Some(&symbol) = symbols.get(&name.start_byte())
        && node.child(0).is_some_and(|first| first.kind() == "local")
    {
        found.insert(symbol, node.start_byte());
    }

    for child in node.named_children() {
        functions(child, symbols, found);
    }
}

pub fn collect_uses<'t>(
    root: Node<'t>,
    source: &str,
    analysis: &Analysis,
    symbols: &HashMap<usize, usize>,
    writes: &Writes,
    sources: &Sources<'t>,
) -> Uses {
    let mut reader = Reader {
        source,
        symbols,
        analysis,
        shared: HashSet::new(),
        passed: HashSet::new(),
        calls: HashMap::new(),
    };

    reader.read(root);

    let is_shared = |symbol: &usize| {
        analysis.exported == Some(*symbol) || analysis.exports.values().any(|one| one == symbol)
    };

    let only_value = |symbol: &usize| match sources.get(symbol) {
        Some(Some(values)) => match values.as_slice() {
            [only] => Some(*only),
            _ => None,
        },
        _ => None,
    };

    let mut found = HashMap::new();
    functions(root, symbols, &mut found);
    found.extend((0..analysis.symbols.len()).filter_map(|symbol| {
        let value = only_value(&symbol).filter(|value| is_function(*value))?;
        Some((symbol, value.start_byte()))
    }));

    Uses {
        filled: (0..analysis.symbols.len())
            .filter(|symbol| {
                only_value(symbol).is_some_and(|value| value.kind() == "table_constructor")
                    && analysis.symbols[*symbol].hint.is_none()
                    && !is_shared(symbol)
                    && !reader.shared.contains(symbol)
                    && !writes.symbols.contains(symbol)
            })
            .collect(),
        called: found
            .into_iter()
            .filter(|(symbol, _)| {
                !is_shared(symbol)
                    && !reader.passed.contains(symbol)
                    && !writes.symbols.contains(symbol)
            })
            .filter_map(|(symbol, function)| Some((function, *reader.calls.get(&symbol)?)))
            .collect(),
    }
}
