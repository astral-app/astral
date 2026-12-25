use astral_lint::syntax::concrete::Node;

use super::Selection;
use super::reader::{Reader, ancestors, below, is_block, is_function, statement_of, targets};
use crate::analysis::Span;
use crate::navigation::Edit;

const NEW_FUNCTION: &str = "extracted";
const TYPES: [&str; 4] = [
    "class_declaration",
    "enum_declaration",
    "record_declaration",
    "type_statement",
];

type Found = Result<(Vec<Edit>, Option<usize>), String>;

struct Selected<'t> {
    block: Node<'t>,
    statements: Vec<Node<'t>>,
    part: Span,
}

/// What the function takes and gives back.
#[derive(Default)]
struct Shape {
    parameters: Vec<usize>,
    /// Variables around the selection that it changes.
    changed: Vec<usize>,
    /// Variables of the selection that the code after it uses.
    kept: Vec<usize>,
    takes_self: bool,
    takes_more: bool,
    returns: bool,
}

fn keyword(text: &str) -> &'static str {
    if text.contains("fn ") {
        "fn"
    } else {
        "function"
    }
}

pub(super) fn extracted(reader: &Reader, selection: Selection) -> Option<Found> {
    let selection = selection.trimmed(reader.text);

    if selection.is_empty() {
        return None;
    }

    let inner = reader.around(selection.start, selection.end);
    let block = std::iter::once(inner)
        .chain(ancestors(inner))
        .find(|node| is_block(*node))
        .filter(|block| {
            let is_whole = inner == *block;
            is_whole || statement_of(inner).is_some_and(|one| one.start_byte() == selection.start)
        })?;
    let statements: Vec<Node> = block
        .named_children()
        .into_iter()
        .filter(|one| one.start_byte() < selection.end && selection.start < one.end_byte())
        .collect();
    let is_whole = statements
        .iter()
        .all(|one| selection.start <= one.start_byte() && one.end_byte() <= selection.end);

    if statements.is_empty() || !is_whole {
        let has_lines = reader.text[selection.start..selection.end].contains('\n');
        return has_lines.then(|| Err("select whole statements".into()));
    }

    Some(extract(
        reader,
        &Selected {
            block,
            statements,
            part: Span {
                start: selection.start,
                end: selection.end,
            },
        },
    ))
}

/// Refuses code that can't leave its place. `loops` and `switches` count what is around `node`
/// inside of the selection.
fn check_leaves(node: Node, returns: bool, loops: usize, switches: usize) -> Result<(), String> {
    let refused = match node.kind() {
        "return_statement" | "try_expression" if !returns => {
            Some("it returns only in some cases; let the selection end with a 'return'")
        }
        "break_statement" if !node.named_children().is_empty() || loops + switches == 0 => {
            Some("its 'break' ends a loop around the selection")
        }
        "continue_statement" if !node.named_children().is_empty() || loops == 0 => {
            Some("its 'continue' belongs to a loop around the selection")
        }
        "goto_statement" | "label_statement" => Some("a 'goto' can't leave its function"),
        "defer_statement" => Some("its 'defer' would run too early"),
        "define_statement" | "preprocessor_statement" => {
            Some("it holds lines for the compiler that start with '$'")
        }
        "attribute" if node.named_children().len() == 1 => None,
        _ => None,
    };

    if let Some(reason) = refused {
        return Err(reason.into());
    }

    if is_function(node) {
        return Ok(());
    }

    let is_loop = matches!(
        node.kind(),
        "while_statement" | "repeat_statement" | "for_statement"
    );
    let is_switch = node.kind() == "switch_statement";

    for child in node.children() {
        check_leaves(
            child,
            returns,
            loops + usize::from(is_loop),
            switches + usize::from(is_switch),
        )?;
    }

    Ok(())
}

/// The nodes of the selection that belong to the function around it and not to one inside of it.
fn own_nodes<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    found.push(node);

    if !is_function(node) {
        for child in node.children() {
            own_nodes(child, found);
        }
    }
}

fn contains(part: Span, offset: usize) -> bool {
    part.start <= offset && offset < part.end
}

fn shape_of(reader: &Reader, selected: &Selected, insertion: usize) -> Result<Shape, String> {
    let part = selected.part;
    let mut shape = Shape {
        returns: selected
            .statements
            .last()
            .is_some_and(|last| last.kind() == "return_statement"),
        ..Shape::default()
    };

    for statement in &selected.statements {
        check_leaves(*statement, shape.returns, 0, 0)?;

        if TYPES.contains(&statement.kind()) {
            return Err("it declares a type that the code after it can use".into());
        }
    }

    let mut own = Vec::new();

    for statement in &selected.statements {
        own_nodes(*statement, &mut own);
    }

    shape.takes_more = own.iter().any(|node| node.kind() == "vararg_expression");
    let is_chunk = selected.block.kind() == "chunk";

    for statement in &selected.statements {
        for node in std::iter::once(*statement).chain(below(*statement)) {
            if node.kind() != "identifier" {
                continue;
            }

            let Some(symbol) = reader.symbol(node) else {
                shape.takes_self |= reader.of_node(node) == "self" && !is_field_name(node);
                continue;
            };

            let definition = reader.analysis.symbols[symbol].definition;
            let is_outer = !contains(part, definition.start);
            let is_visible =
                is_chunk || definition.end <= insertion && is_of_file(reader, definition);

            if is_outer && !is_visible && !shape.parameters.contains(&symbol) {
                shape.parameters.push(symbol);
            }
        }
    }

    let written: Vec<usize> = selected
        .statements
        .iter()
        .flat_map(|statement| std::iter::once(*statement).chain(below(*statement)))
        .flat_map(targets)
        .filter_map(|target| reader.symbol(target))
        .collect();
    shape.changed = shape
        .parameters
        .iter()
        .copied()
        .filter(|symbol| written.contains(symbol))
        .collect();
    shape.kept = (0..reader.analysis.symbols.len())
        .filter(|symbol| {
            let definition = reader.analysis.symbols[*symbol].definition;
            contains(part, definition.start)
                && reader
                    .analysis
                    .occurrences(*symbol)
                    .iter()
                    .any(|place| place.start >= part.end)
        })
        .collect();

    for symbol in shape.parameters.iter().chain(&shape.kept) {
        if reader.is_captured(*symbol) && !reader.writes(*symbol).is_empty() {
            return Err(format!(
                "'{}' changes while another function uses it",
                reader.analysis.symbols[*symbol].name
            ));
        }
    }

    let closes = selected.statements.iter().any(|statement| {
        below(*statement)
            .into_iter()
            .any(|node| node.kind() == "attribute" && reader.of_node(node).contains("close"))
    });

    if closes {
        return Err("it holds a variable that is closed at the end of the block".into());
    }

    Ok(shape)
}

fn is_field_name(node: Node) -> bool {
    matches!(node.field_name(), Some("field" | "method"))
}

/// Whether a variable belongs to the file itself, so that every function after it sees it.
fn is_of_file(reader: &Reader, definition: Span) -> bool {
    let node = reader.around(definition.start, definition.end);

    ancestors(node)
        .find(|outer| is_block(*outer) || is_function(*outer) && node.field_name() != Some("name"))
        .is_some_and(|block| block.kind() == "chunk")
}

fn extract(reader: &Reader, selected: &Selected) -> Found {
    let part = selected.part;
    let is_chunk = selected.block.kind() == "chunk";
    let outermost = ancestors(selected.statements[0])
        .chain(std::iter::once(selected.statements[0]))
        .find(|node| node.parent().is_some_and(|parent| parent.kind() == "chunk"))
        .ok_or("it can't stand on its own")?;
    let insertion = if is_chunk {
        part.start
    } else {
        reader.above_comments(outermost.start_byte())
    };
    let shape = shape_of(reader, selected, insertion)?;
    let name = reader.new_name(NEW_FUNCTION);
    let named = |symbols: &[usize]| -> Vec<&str> {
        symbols
            .iter()
            .map(|symbol| reader.analysis.symbols[*symbol].name.as_str())
            .collect()
    };

    let mut parameters = named(&shape.parameters);

    if shape.takes_self {
        parameters.insert(0, "self");
    }

    if shape.takes_more {
        parameters.push("...");
    }

    let parameters = parameters.join(", ");
    let results: Vec<&str> = named(&shape.changed)
        .into_iter()
        .chain(named(&shape.kept))
        .collect();
    let results = results.join(", ");
    let indent = reader.indent(part.start);
    let call = format!("{name}({parameters})");

    let call = match (shape.changed.is_empty(), shape.kept.is_empty()) {
        _ if shape.returns => format!("return {call}"),
        (true, true) => call,
        (true, false) => format!("local {results} = {call}"),
        (false, true) => format!("{results} = {call}"),
        (false, false) => format!(
            "local {}\n{indent}{results} = {call}",
            named(&shape.kept).join(", ")
        ),
    };

    let outer_indent = if is_chunk { indent } else { "" };
    let body = reader.moved_text(part, indent, &format!("{outer_indent}\t"));
    let returned = if shape.returns || results.is_empty() {
        String::new()
    } else {
        format!("\n{outer_indent}\treturn {results}")
    };
    let head = format!("local {} ", keyword(reader.text));
    let offset = insertion + head.len();
    let function = format!(
        "{head}{name}({parameters})\n{body}{returned}\n{outer_indent}end\n\n{outer_indent}"
    );

    let edits = if is_chunk {
        vec![Edit {
            span: part,
            text: format!("{function}{call}"),
        }]
    } else {
        vec![
            Edit {
                span: Span {
                    start: insertion,
                    end: insertion,
                },
                text: function,
            },
            Edit {
                span: part,
                text: call,
            },
        ]
    };

    Ok((edits, Some(offset)))
}
