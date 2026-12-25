use std::collections::HashMap;

use crate::syntax::concrete::{Node, TokenKind, Tree, parse, tokens};

/// A token, with what the tree says about it.
pub struct Piece<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
    /// The kind of the node that a symbol or a keyword belongs to.
    pub owner: &'static str,
    /// Whether it is a `..` that copies the fields of the value after it.
    pub copies: bool,
}

fn copies(token: Node) -> bool {
    token.kind() == ".."
        && token.parent().is_some_and(|parent| {
            parent
                .child(0)
                .is_some_and(|left| left == token || left.start_byte() == left.end_byte())
        })
}

fn owners(tree: &Tree) -> HashMap<usize, (&'static str, bool)> {
    let mut found = HashMap::new();
    let mut waiting = vec![tree.root_node()];

    while let Some(node) = waiting.pop() {
        if !node.is_named()
            && node.end_byte() > node.start_byte()
            && let Some(parent) = node.parent()
        {
            found.insert(node.start_byte(), (parent.kind(), copies(node)));
        }

        waiting.extend(node.children());
    }

    found
}

pub fn pieces<'a>(source: &'a str, tree: &Tree) -> Vec<Piece<'a>> {
    let owners = owners(tree);

    tokens(source)
        .iter()
        .filter(|token| token.kind != TokenKind::End)
        .map(|token| {
            let (owner, copies) = owners.get(&token.start).copied().unwrap_or_default();

            Piece {
                kind: token.kind,
                text: &source[token.start..token.end],
                start: token.start,
                end: token.end,
                owner,
                copies,
            }
        })
        .collect()
}

fn code_of(source: &str) -> Vec<&str> {
    let mut words: Vec<&str> = Vec::new();

    for token in tokens(source) {
        let text = &source[token.start..token.end];

        if text == "}" && words.last() == Some(&",") {
            words.pop();
        }

        words.push(if token.kind == TokenKind::Comment {
            text.trim_end()
        } else {
            text
        });
    }

    words
}

/// Whether two texts hold the same tokens in the same structure. Only the comma after the last
/// field of a table may differ.
pub fn same_code(before: &str, after: &str) -> bool {
    code_of(before) == code_of(after)
        && parse(before).root_node().to_sexp() == parse(after).root_node().to_sexp()
}
