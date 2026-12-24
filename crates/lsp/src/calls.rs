use std::path::PathBuf;

use astral_lint::syntax::concrete::{Node, parse};

use crate::analysis::{Analysis, Span, analyse};
use crate::navigation::{Context, Location, Target, definition, references, target_at};

/// A function with a name, or a whole file for the calls outside its functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub path: PathBuf,
    pub name: Option<String>,
    pub span: Span,
    pub selection: Span,
}

pub struct Calls {
    pub function: Caller,
    /// Where the calls are, in the file of the function that makes them.
    pub from: Vec<Span>,
}

fn span_of(node: Node) -> Span {
    Span {
        start: node.start_byte(),
        end: node.end_byte(),
    }
}

fn is_function(node: Node) -> bool {
    matches!(node.kind(), "function_definition" | "lambda_expression")
}

fn assigned(node: Node) -> Vec<(Span, Span)> {
    let children = node.named_children();

    let list = |kind: &str| {
        children
            .iter()
            .find(|child| child.kind() == kind)
            .map(Node::named_children)
            .unwrap_or_default()
    };

    list("variable_list")
        .into_iter()
        .zip(list("expression_list"))
        .filter(|(_, value)| is_function(*value))
        .map(|(name, _)| (span_of(name), span_of(node)))
        .collect()
}

fn collect(node: Node, found: &mut Vec<(Span, Span)>) {
    match node.kind() {
        "function_declaration" | "method_declaration" => found.extend(
            node.child_by_field_name("name")
                .map(|name| (span_of(name), span_of(node))),
        ),
        "assignment_statement" => found.extend(assigned(node)),
        _ => {}
    }

    for child in node.children() {
        collect(child, found);
    }
}

struct Functions {
    path: PathBuf,
    text: String,
    named: Vec<(Span, Span)>,
}

impl Functions {
    fn read(context: &Context, path: &PathBuf) -> Option<Self> {
        let text = if *path == context.path {
            context.text.to_owned()
        } else {
            context.files.read(path)?
        };

        let mut named = Vec::new();
        collect(parse(&text).root_node(), &mut named);

        Some(Self {
            path: path.clone(),
            text,
            named,
        })
    }

    fn caller(&self, (selection, span): (Span, Span)) -> Caller {
        Caller {
            path: self.path.clone(),
            name: Some(self.text[selection.start..selection.end].to_owned()),
            span,
            selection,
        }
    }

    fn named_at(&self, offset: usize) -> Option<Caller> {
        self.named
            .iter()
            .find(|(selection, _)| selection.contains(offset))
            .map(|found| self.caller(*found))
    }

    fn around(&self, offset: usize) -> Caller {
        self.named
            .iter()
            .filter(|(_, span)| span.start <= offset && offset < span.end)
            .min_by_key(|(_, span)| span.end - span.start)
            .map_or_else(|| self.whole(), |found| self.caller(*found))
    }

    fn whole(&self) -> Caller {
        Caller {
            path: self.path.clone(),
            name: None,
            span: Span {
                start: 0,
                end: self.text.len(),
            },
            selection: Span { start: 0, end: 0 },
        }
    }
}

fn add(calls: &mut Vec<Calls>, function: Caller, from: Span) {
    match calls.iter_mut().find(|calls| calls.function == function) {
        Some(calls) => calls.from.push(from),
        None => calls.push(Calls {
            function,
            from: vec![from],
        }),
    }
}

fn defined(context: &Context, analysis: &Analysis, offset: usize) -> Option<Caller> {
    let target = target_at(context, analysis, offset)?;

    if !matches!(target, Target::Local(_) | Target::Field { .. }) {
        return None;
    }

    let Location { path, span } = definition(context, analysis, &target).pop()?;

    Functions::read(context, &path)?.named_at(span.start)
}

/// The function whose name or call is at `offset`.
pub fn function_at(context: &Context, offset: usize) -> Option<Caller> {
    defined(context, &analyse(context.text), offset)
        .or_else(|| Functions::read(context, &context.path)?.named_at(offset))
}

/// The functions that call the one whose name is at `offset`.
pub fn incoming(context: &Context, offset: usize) -> Vec<Calls> {
    let analysis = analyse(context.text);

    let Some(target) = target_at(context, &analysis, offset) else {
        return Vec::new();
    };

    let mut found = Vec::new();
    let mut file: Option<(Functions, Analysis)> = None;

    for location in references(context, &analysis, &target, false) {
        if file
            .as_ref()
            .is_none_or(|(functions, _)| functions.path != location.path)
        {
            file = Functions::read(context, &location.path).map(|functions| {
                let analysis = analyse(&functions.text);
                (functions, analysis)
            });
        }

        let Some((functions, analysis)) = &file else {
            continue;
        };

        if analysis
            .calls
            .iter()
            .any(|call| call.name == Some(location.span))
        {
            add(
                &mut found,
                functions.around(location.span.start),
                location.span,
            );
        }
    }

    found
}

/// The functions of the addon that the one whose name is at `offset` calls, or that the file calls
/// outside its functions.
pub fn outgoing(context: &Context, offset: Option<usize>) -> Vec<Calls> {
    let analysis = analyse(context.text);

    let Some(functions) = Functions::read(context, &context.path) else {
        return Vec::new();
    };

    let caller = match offset {
        Some(offset) => functions
            .named_at(offset)
            .unwrap_or_else(|| functions.around(offset)),
        None => functions.whole(),
    };

    let mut found = Vec::new();

    for name in analysis.calls.iter().filter_map(|call| call.name) {
        if functions.around(name.start) == caller
            && let Some(called) = defined(context, &analysis, name.start)
        {
            add(&mut found, called, name);
        }
    }

    found
}
