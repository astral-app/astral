mod scanner;

use std::sync::OnceLock;

use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator, Tree};
use tree_sitter_language::LanguageFn;

pub const HIGHLIGHTS_QUERY: &str = include_str!("../queries/highlights.scm");
pub const NODE_TYPES: &str = include_str!("node-types.json");

unsafe extern "C" {
    fn tree_sitter_pluto() -> *const ();
}

pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_pluto) };

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub name: &'static str,
}

pub fn language() -> Language {
    LANGUAGE.into()
}

pub fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language()).ok()?;
    parser.parse(source, None)
}

fn highlights() -> &'static Query {
    static QUERY: OnceLock<Query> = OnceLock::new();
    QUERY.get_or_init(|| Query::new(&language(), HIGHLIGHTS_QUERY).expect("valid highlights query"))
}

pub fn capture_names() -> &'static [&'static str] {
    highlights().capture_names()
}

struct Capture {
    start: usize,
    end: usize,
    pattern: usize,
    name: u32,
}

fn captures(tree: &Tree, source: &str) -> Vec<Capture> {
    let query = highlights();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, tree.root_node(), source.as_bytes());
    let mut found = Vec::new();

    while let Some(found_match) = matches.next() {
        for capture in found_match.captures() {
            found.push(Capture {
                start: capture.node.start_byte(),
                end: capture.node.end_byte(),
                pattern: found_match.pattern_index,
                name: capture.index,
            });
        }
    }

    found.sort_by(|left, right| {
        (right.end - right.start)
            .cmp(&(left.end - left.start))
            .then(left.pattern.cmp(&right.pattern))
    });
    found
}

fn painted(source: &str, captures: &[Capture]) -> Vec<Option<u32>> {
    let mut paint = vec![None; source.len()];

    for capture in captures {
        paint[capture.start..capture.end].fill(Some(capture.name));
    }

    paint
}

fn runs(paint: &[Option<u32>]) -> Vec<Span> {
    let names = capture_names();
    let mut spans: Vec<Span> = Vec::new();
    let mut start = 0;

    for index in 1..=paint.len() {
        if index < paint.len() && paint[index] == paint[start] {
            continue;
        }

        if let Some(name) = paint[start] {
            spans.push(Span {
                start,
                end: index,
                name: names[name as usize],
            });
        }

        start = index;
    }

    spans
}

pub fn highlight(source: &str) -> Vec<Span> {
    let Some(tree) = parse(source) else {
        return Vec::new();
    };

    runs(&painted(source, &captures(&tree, source)))
}

pub fn errors(source: &str) -> Vec<[usize; 2]> {
    let Some(tree) = parse(source) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut cursor = tree.walk();

    loop {
        let node = cursor.node();

        if node.is_error() || node.is_missing() {
            found.push([node.start_byte(), node.end_byte()]);
        }

        if node.has_error() && cursor.goto_first_child() {
            continue;
        }

        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return found;
            }
        }
    }
}
