mod highlight;
mod lexer;
mod parser;

pub use highlight::{Span, capture_names, highlight};
pub(super) use lexer::escape_end;
pub use lexer::{Token, TokenKind, tokens};

#[derive(Debug, Clone)]
struct NodeData {
    kind: &'static str,
    named: bool,
    field: Option<&'static str>,
    start: usize,
    end: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    missing: bool,
    height: usize,
}

#[derive(Debug, Clone)]
pub struct Tree {
    nodes: Vec<NodeData>,
    root: usize,
    comments: Vec<[usize; 2]>,
    unclosed: Vec<[usize; 2]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Node<'t> {
    tree: &'t Tree,
    id: usize,
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for Node<'_> {}

impl Tree {
    pub fn root_node(&self) -> Node<'_> {
        Node {
            tree: self,
            id: self.root,
        }
    }

    pub fn comments(&self) -> &[[usize; 2]] {
        &self.comments
    }

    fn node(&self, id: usize) -> Node<'_> {
        Node { tree: self, id }
    }
}

impl<'t> Node<'t> {
    fn data(&self) -> &'t NodeData {
        &self.tree.nodes[self.id]
    }

    pub fn kind(&self) -> &'static str {
        self.data().kind
    }

    pub fn start_byte(&self) -> usize {
        self.data().start
    }

    pub fn end_byte(&self) -> usize {
        self.data().end
    }

    pub fn is_named(&self) -> bool {
        self.data().named
    }

    pub fn is_error(&self) -> bool {
        self.kind() == "ERROR"
    }

    pub fn is_missing(&self) -> bool {
        self.data().missing
    }

    pub fn has_error(&self) -> bool {
        self.is_error() || self.is_missing() || self.children().any(|child| child.has_error())
    }

    /// Whether the compiler works this out itself, so that it can't hold calls to anything else.
    pub fn is_constant(&self) -> bool {
        matches!(self.kind(), "constant_call" | "define_statement")
            || self.field_name() == Some("condition")
                && self
                    .parent()
                    .is_some_and(|parent| parent.kind().starts_with("compile_time_"))
    }

    pub fn field_name(&self) -> Option<&'static str> {
        self.data().field
    }

    pub fn parent(&self) -> Option<Node<'t>> {
        self.data().parent.map(|id| self.tree.node(id))
    }

    pub fn children(&self) -> impl Iterator<Item = Node<'t>> + 't {
        let tree = self.tree;

        self.data().children.iter().map(move |&id| tree.node(id))
    }

    pub fn child(&self, index: usize) -> Option<Node<'t>> {
        self.data()
            .children
            .get(index)
            .map(|&id| self.tree.node(id))
    }

    pub fn named_children(&self) -> Vec<Node<'t>> {
        self.children().filter(Node::is_named).collect()
    }

    pub fn child_by_field_name(&self, field: &str) -> Option<Node<'t>> {
        self.children()
            .find(|child| child.field_name() == Some(field))
    }

    pub fn children_by_field_name(&self, field: &str) -> Vec<Node<'t>> {
        self.children()
            .filter(|child| child.field_name() == Some(field))
            .collect()
    }

    pub fn to_sexp(&self) -> String {
        let named: Vec<String> = self
            .children()
            .filter(Node::is_named)
            .map(|child| match child.field_name() {
                Some(field) => format!("{field}: {}", child.to_sexp()),
                None => child.to_sexp(),
            })
            .collect();

        let kind = if self.is_missing() {
            format!("MISSING {}", self.kind())
        } else {
            self.kind().to_owned()
        };

        if named.is_empty() {
            format!("({kind})")
        } else {
            format!("({kind} {})", named.join(" "))
        }
    }
}

pub fn parse(source: &str) -> Tree {
    parser::parse(source)
}

pub fn errors(source: &str) -> Vec<[usize; 2]> {
    errors_in(&parse(source))
}

fn errors_in(tree: &Tree) -> Vec<[usize; 2]> {
    let mut found = tree.unclosed.clone();

    collect_errors(tree.root_node(), &mut found);
    found.sort_unstable();
    found
}

fn collect_errors(node: Node, found: &mut Vec<[usize; 2]>) {
    if node.is_error() || node.is_missing() {
        found.push([node.start_byte(), node.end_byte()]);
        return;
    }

    for child in node.children() {
        collect_errors(child, found);
    }
}
