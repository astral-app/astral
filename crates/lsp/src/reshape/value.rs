use astral_lint::syntax::concrete::Node;

use super::Selection;
use super::place::{is_steady, is_written_out, moves_freely, takes_all};
use super::reader::{Reader, ancestors, is_block, span, statement_of};
use crate::analysis::{Shorthand, Span, SymbolKind};
use crate::infer::{ReadModule, gives_one_value};
use crate::navigation::{Edit, valid_identifier};

const VALUES: [&str; 22] = [
    "binary_expression",
    "bracket_index_expression",
    "dot_index_expression",
    "false",
    "function_call",
    "function_definition",
    "if_expression",
    "interpolated_string",
    "lambda_expression",
    "list_expression",
    "match_expression",
    "membership_expression",
    "nil",
    "number",
    "parenthesized_expression",
    "safe_index_expression",
    "string",
    "switch_expression",
    "table_constructor",
    "ternary_expression",
    "true",
    "unary_expression",
];

/// Values that need no brackets wherever they stand.
const TIGHT: [&str; 6] = [
    "bracket_index_expression",
    "dot_index_expression",
    "function_call",
    "identifier",
    "parenthesized_expression",
    "safe_index_expression",
];

const NEW_VALUE: &str = "value";
const LOCAL: &str = "local ";

type Found = Result<(Vec<Edit>, Option<usize>), String>;

fn gives_many(value: Node) -> bool {
    matches!(value.kind(), "function_call" | "vararg_expression")
}

/// A name for a value: the last name in `astral.discord.user(id)` or `message.author`.
fn name_for(reader: &Reader, value: Node) -> String {
    let named = match value.kind() {
        "function_call" => value.child_by_field_name("name"),
        _ => Some(value),
    };

    let last = named.and_then(|named| match named.kind() {
        "identifier" => Some(named),
        "method_index_expression" => named.child_by_field_name("method"),
        _ => named.child_by_field_name("field"),
    });

    let name = last
        .filter(|last| last.kind() == "identifier")
        .map(|last| reader.of_node(last))
        .map(|name| name.strip_prefix("get_").unwrap_or(name))
        .filter(|name| valid_identifier(name))
        .unwrap_or(NEW_VALUE);

    reader.new_name(name)
}

fn selected_value<'t>(reader: &'t Reader, selection: Selection) -> Option<Node<'t>> {
    let inner = reader.around(selection.start, selection.end);

    let value = std::iter::once(inner)
        .chain(ancestors(inner))
        .take_while(|node| node.start_byte() == selection.start && node.end_byte() == selection.end)
        .find(|node| VALUES.contains(&node.kind()))?;

    let is_target = value
        .parent()
        .is_some_and(|parent| parent.kind() == "variable_list");
    let is_plain_argument = value.field_name() == Some("arguments");
    let is_callee_name = value.field_name() == Some("name");

    (!is_target && !is_plain_argument && !is_callee_name).then_some(value)
}

pub(super) fn extracted(
    reader: &Reader,
    modules: ReadModule,
    selection: Selection,
) -> Option<Found> {
    let selection = selection.trimmed(reader.text);

    if selection.is_empty() {
        return None;
    }

    let value = selected_value(reader, selection)?;
    Some(extract(reader, modules, value))
}

fn extract(reader: &Reader, modules: ReadModule, value: Node) -> Found {
    let statement = statement_of(value).ok_or("a value here can't stand on its own")?;
    let name = name_for(reader, value);
    let start = statement.start_byte();
    let offset = Some(start + LOCAL.len());

    if value == statement {
        return Ok((
            vec![Edit {
                span: Span { start, end: start },
                text: format!("{LOCAL}{name} = "),
            }],
            offset,
        ));
    }

    if !is_written_out(value) {
        moves_freely(reader, value, value, statement)?;

        if gives_many(value)
            && takes_all(value)?
            && !gives_one_value(reader.text, modules, value.end_byte())
        {
            return Err("it may give more than one value here".into());
        }
    }

    if start == value.start_byte() && !reader.of_node(value).starts_with('(') {
        return extract_first(reader, value, statement, &name);
    }

    if reader.of_node(statement).starts_with('(') {
        return Err("a statement that starts with '(' would go on with the new line".into());
    }

    Ok((
        vec![
            Edit {
                span: Span { start, end: start },
                text: declaration(reader, value, start, &name),
            },
            Edit {
                span: span(value),
                text: name,
            },
        ],
        offset,
    ))
}

fn declaration(reader: &Reader, value: Node, start: usize, name: &str) -> String {
    format!(
        "{LOCAL}{name} = {}\n{}",
        reader.of_node(value),
        reader.indent(start)
    )
}

/// Names a value that its statement starts with, where both changes touch the same place.
fn extract_first(reader: &Reader, value: Node, statement: Node, name: &str) -> Found {
    let start = statement.start_byte();

    Ok((
        vec![Edit {
            span: span(value),
            text: format!("{}{name}", declaration(reader, value, start, name)),
        }],
        Some(start + LOCAL.len()),
    ))
}

/// The one value that a variable is declared with, and the statement that does it.
fn declared_value<'t>(reader: &'t Reader, symbol: usize) -> Result<(Node<'t>, Node<'t>), String> {
    let definition = reader.analysis.symbols[symbol].definition;
    let name = reader.around(definition.start, definition.end);
    let statement = statement_of(name)
        .filter(|statement| statement.kind() == "variable_declaration")
        .ok_or("it isn't declared with a value")?;
    let assignment = statement
        .named_children()
        .into_iter()
        .find(|child| child.kind() == "assignment_statement")
        .ok_or("it isn't declared with a value")?;

    let part = |kind: &str| {
        assignment
            .children()
            .find(|child| child.kind() == kind)
            .map(|list| list.named_children())
            .unwrap_or_default()
    };

    let names: Vec<Node> = part("variable_list")
        .into_iter()
        .filter(|child| child.field_name() == Some("name"))
        .collect();
    let values = part("expression_list");

    if statement.child_by_field_name("guard").is_some() {
        return Err("its declaration has an 'else'".into());
    }

    if part("variable_list")
        .iter()
        .any(|child| child.kind() == "attribute" && reader.of_node(*child).contains("close"))
    {
        return Err("it is closed at the end of the block".into());
    }

    match (names.as_slice(), values.as_slice()) {
        ([only], [value]) if *only == name => Ok((*value, statement)),
        _ => Err("it is declared together with others".into()),
    }
}

pub(super) fn inlined(reader: &Reader, modules: ReadModule, selection: Selection) -> Option<Found> {
    let symbol = reader.analysis.symbol_at(selection.start)?;
    let known = &reader.analysis.symbols[symbol];
    let definition = known.definition;
    let is_variable = known.kind == SymbolKind::Local
        && statement_of(reader.around(definition.start, definition.end))
            .is_some_and(|statement| statement.kind() == "variable_declaration");

    is_variable.then(|| inline(reader, modules, symbol))
}

fn inline(reader: &Reader, modules: ReadModule, symbol: usize) -> Found {
    let (value, declaration) = declared_value(reader, symbol)?;
    let places = reader.analysis.occurrences(symbol);

    if !reader.writes(symbol).is_empty() {
        return Err("it gets another value later".into());
    }

    let [_, place] = places.as_slice() else {
        return Err(match places.len() {
            1 => "nothing uses it".into(),
            uses => format!("it is used {} times", uses - 1),
        });
    };

    let used = reader.around(place.start, place.end);
    let statement = statement_of(used).ok_or("it can't be replaced here")?;

    if !is_steady(value, reader) || is_hidden(reader, value, *place) {
        let is_next = declaration
            .parent()
            .zip(statement.parent())
            .is_some_and(|(block, other)| block == other && follows(block, declaration, statement));

        if !is_next {
            return Err("other code runs between its declaration and its use".into());
        }

        moves_freely(reader, value, used, statement)?;
    }

    let removed = reader.whole_lines(span(declaration));

    if reader.text[declaration.end_byte()..]
        .trim_start()
        .starts_with('(')
    {
        return Err("the next line starts with '(' and would go on with the one before".into());
    }

    Ok((
        vec![
            Edit {
                span: removed,
                text: String::new(),
            },
            replacement(reader, modules, value, used)?,
        ],
        None,
    ))
}

fn follows(block: Node, first: Node, second: Node) -> bool {
    debug_assert!(is_block(block));
    let statements = block.named_children();
    let place = |wanted: Node| statements.iter().position(|one| *one == wanted);

    place(first)
        .zip(place(second))
        .is_some_and(|(first, second)| first + 1 == second)
}

/// Whether a name in `value` means something else at `place`.
fn is_hidden(reader: &Reader, value: Node, place: Span) -> bool {
    let names: Vec<&str> = std::iter::once(value)
        .chain(super::reader::below(value))
        .filter(|node| node.kind() == "identifier")
        .map(|node| reader.of_node(node))
        .collect();

    reader.analysis.symbols.iter().any(|symbol| {
        names.contains(&symbol.name.as_str())
            && symbol.definition.start >= value.end_byte()
            && symbol.definition.start < place.start
    })
}

fn replacement(
    reader: &Reader,
    modules: ReadModule,
    value: Node,
    used: Node,
) -> Result<Edit, String> {
    let text = reader.of_node(value);

    if let Some(Shorthand::Field(whole)) = reader.analysis.shorthand_at(span(used)) {
        return Ok(Edit {
            span: whole,
            text: format!("{} = {text}", reader.of_node(used)),
        });
    }

    if ancestors(used).any(|outer| outer.kind() == "interpolated_string") {
        let is_plain = !text.contains(['"', '\'', '`', '{', '}', '\n', ':', '?']);

        if !is_plain {
            return Err("the value can't be written inside of a text".into());
        }
    }

    let is_alone = used.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            "arguments"
                | "expression_list"
                | "field"
                | "parenthesized_expression"
                | "interpolation"
                | "named_argument"
        )
    });
    let needs_one = gives_many(value)
        && takes_all(used)?
        && !gives_one_value(reader.text, modules, value.end_byte());
    let is_base = matches!(used.field_name(), Some("table" | "name"));
    let is_tight = TIGHT.contains(&value.kind()) || is_written_out(value) && !is_base;

    Ok(Edit {
        span: span(used),
        text: if needs_one || !is_alone && !is_tight {
            format!("({text})")
        } else {
            text.to_owned()
        },
    })
}
