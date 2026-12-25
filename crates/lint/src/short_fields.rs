use crate::syntax::concrete::{Node, parse};

/// A field such as `title = title`, which can be written `title=`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortField {
    pub start: usize,
    pub end: usize,
    pub name: String,
}

fn repeated_name(field: Node, source: &str) -> Option<ShortField> {
    let name = field
        .child(0)
        .filter(|name| name.field_name() == Some("name"))?;
    let value = field.child_by_field_name("value")?;
    let text = |node: Node| &source[node.start_byte()..node.end_byte()];
    let repeats = value.kind() == "identifier"
        && value.start_byte() != name.start_byte()
        && text(name) == text(value);

    repeats.then(|| ShortField {
        start: name.start_byte(),
        end: value.end_byte(),
        name: text(name).to_owned(),
    })
}

fn in_table(table: Node, source: &str) -> Vec<ShortField> {
    table
        .named_children()
        .into_iter()
        .filter(|field| field.kind() == "field")
        .filter_map(|field| repeated_name(field, source))
        .collect()
}

/// The fields that can be shortened in the innermost table around `start..end`.
pub fn around(source: &str, start: usize, end: usize) -> Vec<ShortField> {
    let tree = parse(source);
    let mut node = tree.root_node();
    let mut table = None;

    loop {
        if node.kind() == "table_constructor" {
            table = Some(node);
        }

        let inner = node
            .children()
            .find(|child| child.start_byte() <= start && end <= child.end_byte());

        match inner {
            Some(inner) => node = inner,
            None => break,
        }
    }

    table.map_or_else(Vec::new, |table| in_table(table, source))
}
