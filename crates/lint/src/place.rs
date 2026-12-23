use std::fmt;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::syntax::concrete::{Node, Tree, parse};

const EDGES: usize = 4;
const MARGIN: &str = "margin";
const WIDEST_MARGIN: f64 = 64.0;
const RANGES: [(&str, f64, f64); 3] = [
    ("width", 0.0, 1000.0),
    ("height", 0.0, 1000.0),
    ("size", 6.0, 48.0),
];

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Want {
    Number { field: String, value: f64 },
    Edge { edge: usize, value: f64 },
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Placed {
    pub source: String,
    pub offset: usize,
    pub shared: bool,
}

#[derive(Debug, PartialEq)]
pub enum Refusal {
    NoTable,
    Computed {
        line: usize,
        field: String,
    },
    OutOfRange {
        field: String,
        least: f64,
        most: f64,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoTable => write!(formatter, "This element's table is no longer in the code"),
            Refusal::Computed { line, field } => {
                write!(
                    formatter,
                    "Line {line} works out `{field}`, so change it there"
                )
            }
            Refusal::OutOfRange { field, least, most } => {
                write!(formatter, "`{field}` goes from {least} to {most}")
            }
        }
    }
}

struct Edit {
    range: Range<usize>,
    text: String,
}

struct Editor<'a> {
    source: &'a str,
    tree: &'a Tree,
    edits: Vec<Edit>,
    shared: bool,
}

fn walk<'t>(node: Node<'t>, visit: &mut impl FnMut(Node<'t>)) {
    visit(node);

    for child in node.children() {
        walk(child, visit);
    }
}

fn written(value: f64) -> String {
    format!("{}", value.round() as i64)
}

fn is_number(node: &Node) -> bool {
    node.kind() == "number"
        || (node.kind() == "unary_expression"
            && node
                .child_by_field_name("operand")
                .is_some_and(|operand| operand.kind() == "number"))
}

fn within(field: &str, value: f64) -> Result<f64, Refusal> {
    let (least, most) = RANGES
        .iter()
        .find(|(name, ..)| *name == field)
        .map_or((-WIDEST_MARGIN, WIDEST_MARGIN), |(_, least, most)| {
            (*least, *most)
        });

    if (least..=most).contains(&value.round()) {
        Ok(value)
    } else {
        Err(Refusal::OutOfRange {
            field: field.to_owned(),
            least,
            most,
        })
    }
}

impl<'a> Editor<'a> {
    fn text(&self, node: &Node) -> &'a str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn line(&self, node: &Node) -> usize {
        self.source[..node.start_byte()].matches('\n').count() + 1
    }

    fn all(&self, wanted: impl Fn(&Node) -> bool) -> Vec<Node<'a>> {
        let mut found = Vec::new();
        walk(self.tree.root_node(), &mut |node| {
            if wanted(&node) {
                found.push(node);
            }
        });

        found
    }

    fn table_at(&self, offset: usize) -> Option<Node<'a>> {
        self.all(|node| node.kind() == "table_constructor" && node.start_byte() == offset)
            .into_iter()
            .next()
    }

    fn value_of(&self, table: &Node<'a>, field: &str) -> Option<Node<'a>> {
        table
            .named_children()
            .into_iter()
            .filter(|entry| entry.kind() == "field")
            .find(|entry| {
                entry
                    .child_by_field_name("name")
                    .is_some_and(|name| self.text(&name) == field)
            })?
            .child_by_field_name("value")
    }

    fn constant(&self, name: &Node<'a>) -> Option<Node<'a>> {
        let called = self.text(name);
        let named = |node: &Node<'a>| node.kind() == "identifier" && self.text(node) == called;
        let assignments: Vec<Node<'a>> = self
            .all(|node| node.kind() == "assignment_statement")
            .into_iter()
            .filter(|statement| {
                statement
                    .child(0)
                    .is_some_and(|names| names.named_children().iter().any(&named))
            })
            .collect();
        let [only] = assignments[..] else {
            return None;
        };

        if only.parent()?.kind() != "variable_declaration" || only.start_byte() > name.start_byte()
        {
            return None;
        }

        let position = only
            .child(0)?
            .children_by_field_name("name")
            .iter()
            .position(&named)?;
        let values = only
            .children()
            .find(|child| child.kind() == "expression_list")?;

        values
            .children_by_field_name("value")
            .into_iter()
            .nth(position)
            .filter(is_number)
    }

    fn uses(&self, name: &Node<'a>) -> usize {
        let called = self.text(name);

        self.all(|node| node.kind() == "identifier" && self.text(node) == called)
            .len()
    }

    fn replace(&mut self, node: &Node, text: String) {
        self.edits.push(Edit {
            range: node.start_byte()..node.end_byte(),
            text,
        });
    }

    fn set_value(&mut self, value: Node<'a>, field: &str, wanted: f64) -> Result<(), Refusal> {
        if is_number(&value) {
            self.replace(&value, written(wanted));
            return Ok(());
        }

        let constant = (value.kind() == "identifier")
            .then(|| self.constant(&value))
            .flatten()
            .ok_or_else(|| Refusal::Computed {
                line: self.line(&value),
                field: field.to_owned(),
            })?;
        self.shared |= self.uses(&value) > 2;
        self.replace(&constant, written(wanted));

        Ok(())
    }

    fn add_field(&mut self, table: &Node<'a>, text: String) {
        let entries: Vec<Node<'a>> = table
            .named_children()
            .into_iter()
            .filter(|entry| entry.kind() == "field")
            .collect();
        let Some(last) = entries.last() else {
            let inside = table.start_byte() + 1..table.end_byte() - 1;
            self.edits.push(Edit {
                range: inside,
                text: format!(" {text} "),
            });
            return;
        };
        let above = self.source[..last.start_byte()]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let indent = &self.source[above..last.start_byte()];
        let own_line = above > table.start_byte() && indent.trim().is_empty();
        let gap = if own_line {
            format!("\n{indent}")
        } else {
            " ".to_owned()
        };
        self.edits.push(Edit {
            range: last.end_byte()..last.end_byte(),
            text: format!(",{gap}{text}"),
        });
    }

    fn set_number(&mut self, table: &Node<'a>, field: &str, value: f64) -> Result<(), Refusal> {
        let value = within(field, value)?;

        match self.value_of(table, field) {
            Some(known) => self.set_value(known, field, value),
            None => {
                self.add_field(table, format!("{field} = {}", written(value)));
                Ok(())
            }
        }
    }

    fn set_edges(&mut self, table: &Node<'a>, edges: [Option<f64>; EDGES]) -> Result<(), Refusal> {
        for edge in edges.into_iter().flatten() {
            within(MARGIN, edge)?;
        }

        let list = |inner: &str| {
            let sides: Vec<String> = edges
                .iter()
                .map(|edge| edge.map_or_else(|| inner.to_owned(), written))
                .collect();
            format!("{{ {} }}", sides.join(", "))
        };
        let Some(known) = self.value_of(table, MARGIN) else {
            self.add_field(table, format!("{MARGIN} = {}", list("0")));
            return Ok(());
        };

        if is_number(&known) {
            let text = list(self.text(&known));
            self.replace(&known, text);
            return Ok(());
        }

        let sides: Vec<Node<'a>> = known
            .named_children()
            .into_iter()
            .filter_map(|entry| entry.child_by_field_name("value"))
            .collect();

        if known.kind() != "table_constructor" || sides.len() != EDGES {
            return Err(Refusal::Computed {
                line: self.line(&known),
                field: MARGIN.to_owned(),
            });
        }

        for (side, edge) in sides.into_iter().zip(edges) {
            if let Some(edge) = edge {
                self.set_value(side, MARGIN, edge)?;
            }
        }

        Ok(())
    }

    fn finish(mut self, offset: usize) -> Placed {
        self.edits.sort_by_key(|edit| edit.range.start);
        let mut source = self.source.to_owned();
        let moved: isize = self
            .edits
            .iter()
            .filter(|edit| edit.range.end <= offset)
            .map(|edit| edit.text.len() as isize - edit.range.len() as isize)
            .sum();

        for edit in self.edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }

        Placed {
            source,
            offset: offset.saturating_add_signed(moved),
            shared: self.shared,
        }
    }
}

pub fn place(source: &str, offset: usize, wants: &[Want]) -> Result<Placed, Refusal> {
    let tree = parse(source);
    let mut editor = Editor {
        source,
        tree: &tree,
        edits: Vec::new(),
        shared: false,
    };
    let table = editor.table_at(offset).ok_or(Refusal::NoTable)?;
    let mut edges = [None; EDGES];

    for want in wants {
        match want {
            Want::Number { field, value } => editor.set_number(&table, field, *value)?,
            Want::Edge { edge, value } => {
                if let Some(slot) = edges.get_mut(*edge) {
                    *slot = Some(*value);
                }
            }
        }
    }

    if edges.iter().any(Option::is_some) {
        editor.set_edges(&table, edges)?;
    }

    Ok(editor.finish(offset))
}
