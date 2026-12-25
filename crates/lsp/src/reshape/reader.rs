use std::collections::{BTreeMap, HashMap};

use astral_lint::syntax::concrete::{Node, Tree, parse};

use crate::analysis::{Analysis, Span, analyse};
use crate::navigation::Edit;

const FUNCTIONS: [&str; 4] = [
    "function_declaration",
    "function_definition",
    "lambda_expression",
    "method_declaration",
];

/// A file with everything that a change of its shape has to know.
pub(super) struct Reader<'s> {
    pub text: &'s str,
    pub tree: Tree,
    pub analysis: Analysis,
    symbols: HashMap<usize, usize>,
}

pub(super) fn is_block(node: Node) -> bool {
    matches!(node.kind(), "block" | "chunk")
}

pub(super) fn is_function(node: Node) -> bool {
    FUNCTIONS.contains(&node.kind())
}

pub(super) fn span(node: Node) -> Span {
    Span {
        start: node.start_byte(),
        end: node.end_byte(),
    }
}

/// Every node below `node`, in the order of the file.
pub(super) fn below<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut waiting: Vec<Node> = node.children().collect();
    waiting.reverse();

    while let Some(next) = waiting.pop() {
        found.push(next);
        let mut children: Vec<Node> = next.children().collect();
        children.reverse();
        waiting.extend(children);
    }

    found
}

pub(super) fn ancestors<'t>(node: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    std::iter::successors(node.parent(), Node::parent)
}

/// Whether a name stands for a field and not for a variable.
pub(super) fn is_field_name(node: Node) -> bool {
    match node.field_name() {
        Some("field" | "method") => true,
        Some("name") => node
            .parent()
            .is_some_and(|parent| matches!(parent.kind(), "field" | "named_argument")),
        _ => false,
    }
}

/// The statement of a block that `node` belongs to, which can be `node` itself.
pub(super) fn statement_of(node: Node) -> Option<Node> {
    std::iter::once(node)
        .chain(ancestors(node))
        .find(|one| one.parent().is_some_and(is_block))
}

/// What an assignment changes.
pub(super) fn targets(node: Node) -> Vec<Node> {
    crate::infer::targets(node)
}

/// The text after `edits`, which don't overlap.
pub(super) fn apply(text: &str, edits: &[Edit]) -> String {
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|edit| edit.span.start);
    let mut found = String::with_capacity(text.len());
    let mut done = 0;

    for edit in edits {
        found.push_str(&text[done..edit.span.start]);
        found.push_str(&edit.text);
        done = edit.span.end;
    }

    found.push_str(&text[done..]);
    found
}

impl<'s> Reader<'s> {
    pub fn of(text: &'s str) -> Self {
        let analysis = analyse(text);
        let definitions = analysis
            .symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| (symbol.definition.start, index));
        let references = analysis
            .references
            .iter()
            .map(|reference| (reference.span.start, reference.symbol));
        let symbols = definitions.chain(references).collect();

        Self {
            text,
            tree: parse(text),
            analysis,
            symbols,
        }
    }

    pub fn root(&self) -> Node<'_> {
        self.tree.root_node()
    }

    pub fn of_node(&self, node: Node) -> &'s str {
        &self.text[node.start_byte()..node.end_byte()]
    }

    pub fn symbol(&self, node: Node) -> Option<usize> {
        self.symbols
            .get(&node.start_byte())
            .copied()
            .filter(|_| node.kind() == "identifier")
    }

    /// The deepest node around everything between two places.
    pub fn around(&self, start: usize, end: usize) -> Node<'_> {
        let mut found = self.root();

        while let Some(inner) = found
            .children()
            .find(|child| child.start_byte() <= start && end <= child.end_byte())
        {
            found = inner;
        }

        found
    }

    /// The function that a place belongs to, or nothing for the file itself. The name of a function
    /// belongs to what is around it.
    pub fn owner(&self, place: Span) -> Option<usize> {
        let node = self.around(place.start, place.end);

        std::iter::once(node)
            .chain(ancestors(node))
            .zip(ancestors(node))
            .find(|(inner, outer)| is_function(*outer) && inner.field_name() != Some("name"))
            .map(|(_, outer)| outer.start_byte())
    }

    /// The places that give a symbol another value than the one it was declared with.
    pub fn writes(&self, symbol: usize) -> Vec<usize> {
        let definition = self.analysis.symbols[symbol].definition.start;

        below(self.root())
            .into_iter()
            .flat_map(targets)
            .filter(|target| self.symbol(*target) == Some(symbol))
            .map(|target| target.start_byte())
            .filter(|place| *place != definition)
            .collect()
    }

    /// Whether another function than the one with the variable uses it too.
    pub fn is_captured(&self, symbol: usize) -> bool {
        let places = self.analysis.occurrences(symbol);
        let owner = self.owner(places[0]);

        places.iter().any(|place| self.owner(*place) != owner)
    }

    /// How often the file uses each name that it doesn't declare.
    pub fn free_names(&self) -> BTreeMap<String, usize> {
        let mut found = BTreeMap::new();

        for node in below(self.root()) {
            if node.kind() == "identifier" && !is_field_name(node) && self.symbol(node).is_none() {
                *found.entry(self.of_node(node).to_owned()).or_default() += 1;
            }
        }

        found
    }

    /// `wanted`, or the same with a number when the file has that name already.
    pub fn new_name(&self, wanted: &str) -> String {
        let names: Vec<&str> = below(self.root())
            .into_iter()
            .filter(|node| node.kind() == "identifier" && !is_field_name(*node))
            .map(|node| self.of_node(node))
            .collect();

        std::iter::once(wanted.to_owned())
            .chain((2..).map(|number| format!("{wanted}{number}")))
            .find(|name| !names.contains(&name.as_str()))
            .unwrap_or_default()
    }

    pub fn line_start(&self, offset: usize) -> usize {
        self.text[..offset].rfind('\n').map_or(0, |index| index + 1)
    }

    pub fn indent(&self, offset: usize) -> &'s str {
        let line = &self.text[self.line_start(offset)..];
        &line[..line.len() - line.trim_start_matches(['\t', ' ']).len()]
    }

    /// The place before the comments that stand right above a statement.
    pub fn above_comments(&self, offset: usize) -> usize {
        let mut start = self.line_start(offset);

        while start > 0 {
            let before = self.line_start(start - 1);

            if !self.text[before..start].trim_start().starts_with("--") {
                break;
            }

            start = before;
        }

        start
    }

    /// Whether a line that starts at `offset` belongs to a text or a comment above it.
    fn is_inside_text(&self, offset: usize) -> bool {
        let is_inside = |start: usize, end: usize| start < offset && offset < end;

        self.tree
            .comments()
            .iter()
            .any(|[start, end]| is_inside(*start, *end))
            || std::iter::once(self.around(offset, offset))
                .chain(ancestors(self.around(offset, offset)))
                .any(|node| {
                    matches!(node.kind(), "string" | "interpolated_string")
                        && is_inside(node.start_byte(), node.end_byte())
                })
    }

    /// A part of the file with `to` in place of the indentation `from`.
    pub fn moved_text(&self, part: Span, from: &str, to: &str) -> String {
        let mut found = String::new();
        let mut offset = part.start;

        for (index, line) in self.text[part.start..part.end]
            .split_inclusive('\n')
            .enumerate()
        {
            if index == 0 {
                found.push_str(to);
                found.push_str(line);
            } else if self.is_inside_text(offset) || line.trim().is_empty() {
                found.push_str(line);
            } else {
                found.push_str(to);
                found.push_str(line.strip_prefix(from).unwrap_or(line));
            }

            offset += line.len();
        }

        found
    }

    /// The part to take out so that nothing is left of a statement, not even an empty line.
    pub fn whole_lines(&self, part: Span) -> Span {
        let start = self.line_start(part.start);
        let line = |from: usize| self.text[from..].split_inclusive('\n').next().unwrap_or("");
        let rest = line(part.end);

        if !self.text[start..part.start].trim().is_empty() || !rest.trim().is_empty() {
            return part;
        }

        let end = part.end + rest.len();
        let follows_gap = start == 0 || self.text[..start].ends_with("\n\n");

        let gap = if follows_gap && line(end) == "\n" {
            1
        } else {
            0
        };

        Span {
            start,
            end: end + gap,
        }
    }
}
