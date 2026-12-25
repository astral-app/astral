use std::collections::HashMap;

use super::Parser;
use crate::syntax::concrete::{self, Node};
use crate::syntax::tree::{Expression, StatementKind};

const PLAIN_VALUES: [&str; 11] = [
    "constant_call",
    "false",
    "function_call",
    "function_definition",
    "identifier",
    "interpolated_string",
    "nil",
    "number",
    "string",
    "table_constructor",
    "true",
];

const BLOCKS: [&str; 2] = ["block", "chunk"];

/// Where every statement and every value of a source ends, by where it starts. A statement or a
/// value that the flow editor has no blocks for stays as the code that stands there.
pub struct Extents {
    statements: HashMap<usize, usize>,
    values: HashMap<usize, usize>,
}

struct Place {
    position: usize,
    previous_end: usize,
    depth: usize,
    height: usize,
}

fn is_value(kind: &str) -> bool {
    kind.ends_with("_expression")
        || kind == "record_test"
        || kind == "record_copy"
        || PLAIN_VALUES.contains(&kind)
}

impl Extents {
    /// What stands where in a source without mistakes.
    pub fn of(source: &str) -> Option<Self> {
        let tree = concrete::parse(source);

        if !concrete::errors(source).is_empty() {
            return None;
        }

        let mut extents = Self {
            statements: HashMap::new(),
            values: HashMap::new(),
        };

        extents.collect(tree.root_node());
        Some(extents)
    }

    fn collect(&mut self, node: Node) {
        let in_block = BLOCKS.contains(&node.kind());

        for child in node.children().filter(Node::is_named) {
            let (start, end) = (child.start_byte(), child.end_byte());

            if in_block {
                self.statements.entry(start).or_insert(end);
            } else if is_value(child.kind()) {
                self.values.entry(start).or_insert(end);
            }

            self.collect(child);
        }
    }
}

impl Parser<'_> {
    fn place(&self) -> Place {
        Place {
            position: self.position,
            previous_end: self.previous_end,
            depth: self.depth,
            height: self.height,
        }
    }

    fn ends_at(&self, end: usize) -> bool {
        let (first, last) = (self.previous_end.min(end), self.previous_end.max(end));

        matches!(self.source[first..last].trim(), "" | ";")
    }

    /// Reads with `parse` what ends at `end`, or takes it as it is written.
    fn read_or_take<T>(
        &mut self,
        end: Option<usize>,
        parse: fn(&mut Self) -> Result<T, String>,
        code: fn(String) -> T,
    ) -> Result<T, String> {
        let Some(end) = end else {
            return parse(self);
        };

        let before = self.place();
        let start = self.peek().start;
        let behind = self.tokens.partition_point(|token| token.start < end);
        let tokens = self.tokens[before.position..behind].to_vec();
        let orphans = self.orphans.clone();
        let outer = self.branch;

        if let Ok(parsed) = parse(self)
            && self.ends_at(end)
        {
            return Ok(parsed);
        }

        self.tokens.splice(before.position..behind, tokens);
        self.orphans = orphans;
        self.branch = outer;
        self.depth = before.depth;
        self.height = before.height;
        self.position = before.position;
        self.previous_end = before.previous_end;
        self.advance();

        for token in &mut self.tokens[before.position..behind] {
            token.comments.clear();
        }

        self.position = behind;
        self.previous_end = end;
        Ok(code(self.source[start..end].to_owned()))
    }

    pub(super) fn statement_or_code(&mut self) -> Result<StatementKind, String> {
        let start = self.peek().start;
        let end = self
            .extents
            .as_ref()
            .and_then(|extents| extents.statements.get(&start).copied());

        self.read_or_take(end, Self::statement_kind, |text| StatementKind::Code {
            text,
        })
    }

    pub(super) fn expression_or_code(&mut self) -> Result<Expression, String> {
        let start = self.peek().start;
        let end = self
            .extents
            .as_ref()
            .and_then(|extents| extents.values.get(&start).copied());

        self.read_or_take(
            end,
            |parser| parser.binary(0),
            |text| Expression::Code { text },
        )
    }
}
