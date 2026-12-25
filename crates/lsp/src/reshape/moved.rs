use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use astral_lint::syntax::concrete::Node;

use super::reader::{Reader, ancestors, apply, below, is_field_name, span, statement_of};
use super::{Change, MOVE, Proposal, Selection};
use crate::Compile;
use crate::analysis::{Shorthand, Span, SymbolKind, Value};
use crate::navigation::{Context, Edit};
use crate::workspace::module_name;

const MOST_FILES: usize = 12;
const NEW_FOLDER: &str = "lib";
const NEW_FILE: &str = "local M = {}\n\nreturn M\n";

/// How a file declares the function that moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `local function f`.
    Local(usize),
    /// `export function f`.
    Exported(usize),
    /// `function M.f`, in the table that the file gives back.
    Member,
}

struct Moving<'s, 't> {
    reader: &'t Reader<'s>,
    name: &'s str,
    kind: Kind,
    function: Node<'t>,
    statement: Node<'t>,
}

/// How a file gives its functions to others.
enum Giving<'t> {
    /// `return M` at the end, with the name of the table.
    Table(&'t str, usize),
    /// `return { a = a }` at the end.
    List(Node<'t>),
    /// `export function a`.
    Exports,
}

fn moving<'s, 't>(reader: &'t Reader<'s>, offset: usize) -> Option<Moving<'s, 't>> {
    let inner = reader.around(offset, offset);
    let function = std::iter::once(inner)
        .chain(ancestors(inner))
        .find(|node| node.kind() == "function_declaration")?;
    let named = function.child_by_field_name("name")?;
    let statement = statement_of(function)?;
    let is_of_file = statement
        .parent()
        .is_some_and(|parent| parent.kind() == "chunk");

    if !is_of_file || !span(named).contains(offset) {
        return None;
    }

    let (name, kind) = if named.kind() == "identifier" {
        let symbol = reader.symbol(named)?;
        let is_exported = statement.kind() == "export_statement";
        let is_local = reader.of_node(statement).starts_with("local");

        let kind = match (is_exported, is_local) {
            (true, _) => Kind::Exported(symbol),
            (_, true) => Kind::Local(symbol),
            _ => return None,
        };

        (named, kind)
    } else {
        let table = named.child_by_field_name("table")?;
        let is_given = named.kind() == "dot_index_expression"
            && reader.symbol(table).is_some()
            && reader.symbol(table) == reader.analysis.exported;

        if !is_given {
            return None;
        }

        (named.child_by_field_name("field")?, Kind::Member)
    };

    Some(Moving {
        reader,
        name: reader.of_node(name),
        kind,
        function,
        statement,
    })
}

fn last_statement<'t>(reader: &'t Reader) -> Option<Node<'t>> {
    reader.root().named_children().last().copied()
}

fn giving<'t>(reader: &'t Reader) -> Option<Giving<'t>> {
    if !reader.analysis.exports.is_empty() {
        return Some(Giving::Exports);
    }

    let returned = last_statement(reader).filter(|last| last.kind() == "return_statement")?;
    let value = returned
        .named_children()
        .first()
        .and_then(|list| list.named_children().first().copied())?;

    match value.kind() {
        "identifier" if reader.symbol(value) == reader.analysis.exported => {
            Some(Giving::Table(reader.of_node(value), reader.symbol(value)?))
        }
        "table_constructor" => Some(Giving::List(value)),
        _ => None,
    }
}

fn insertion(at: usize, text: String) -> Edit {
    Edit {
        span: Span { start: at, end: at },
        text,
    }
}

/// The place for a line at the top of a file: after the files that it loads already.
fn top_of(reader: &Reader) -> (usize, bool) {
    let statements = reader.root().named_children();
    let last_loaded = statements.iter().rev().find(|statement| {
        reader.of_node(**statement).starts_with("local ")
            && reader.of_node(**statement).contains("= require(")
    });

    match last_loaded {
        Some(statement) => (reader.whole_lines(span(*statement)).end, true),
        None => (
            statements.first().map_or(reader.text.len(), |first| {
                reader.above_comments(first.start_byte())
            }),
            false,
        ),
    }
}

/// Lines for the top of a file, with an empty line after them unless other loaded files stand
/// there.
fn at_top(reader: &Reader, lines: &[String]) -> Edit {
    let (place, follows_others) = top_of(reader);
    let gap = if follows_others { "" } else { "\n" };

    insertion(place, format!("{}\n{gap}", lines.join("\n")))
}

fn variable_for(module: &str) -> String {
    let last = module.rsplit('.').next().unwrap_or(module);

    last.chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect()
}

struct Addon<'a> {
    context: &'a Context<'a>,
    root: &'a Path,
}

impl Addon<'_> {
    fn read(&self, path: &Path) -> Option<String> {
        if path == self.context.path {
            Some(self.context.text.to_owned())
        } else {
            self.context.files.read(path)
        }
    }

    fn path_of(&self, module: &str) -> PathBuf {
        crate::workspace::module_file(self.root, module)
    }

    /// Whether `from` loads `wanted`, itself or through other files.
    fn loads(&self, from: &str, wanted: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut waiting = vec![from.to_owned()];

        while let Some(module) = waiting.pop() {
            if module == wanted {
                return true;
            }

            if !seen.insert(module.clone()) {
                continue;
            }

            let Some(text) = self.read(&self.path_of(&module)) else {
                continue;
            };

            waiting.extend(loaded_by(&Reader::of(&text)));
        }

        false
    }
}

fn loaded_by(reader: &Reader) -> Vec<String> {
    reader
        .analysis
        .calls
        .iter()
        .filter(|call| call.path == "require")
        .filter_map(|call| Some(call.arguments.first()?.string.as_ref()?.0.clone()))
        .collect()
}

/// What the function needs from its file, and takes along.
#[derive(Default)]
struct Needs {
    /// Declarations that the other file needs too, each by its place and with its name.
    carried: BTreeMap<usize, (String, String)>,
    /// Declarations that only the function used.
    unused: Vec<Span>,
    /// Names of the other file's own table in the function.
    own: Vec<Span>,
    loads: Vec<String>,
}

fn needs(moving: &Moving, module: &str) -> Result<Needs, String> {
    let reader = moving.reader;
    let part = span(moving.function);
    let is_inside = |place: Span| part.start <= place.start && place.end <= part.end;

    let itself = match moving.kind {
        Kind::Local(symbol) | Kind::Exported(symbol) => Some(symbol),
        Kind::Member => None,
    };

    let mut found = Needs::default();
    let mut seen = BTreeSet::new();

    for reference in &reader.analysis.references {
        let known = &reader.analysis.symbols[reference.symbol];

        if !is_inside(reference.span)
            || is_inside(known.definition)
            || Some(reference.symbol) == itself
            || reference.span.start == name_start(moving)
        {
            continue;
        }

        if reader.analysis.exported == Some(reference.symbol) {
            let field = reader.analysis.fields.iter().find(|field| {
                field.span.start > reference.span.end && field.span.start <= reference.span.end + 2
            });

            if moving.kind == Kind::Member && field.is_some_and(|field| field.field == moving.name)
            {
                continue;
            }
        }

        if known.value == Value::Module(module.to_owned()) {
            found.own.push(reference.span);
            continue;
        }

        if !seen.insert(reference.symbol) {
            continue;
        }

        let refused = || format!("it uses '{}', which stays in this file", known.name);
        let node = reader.around(known.definition.start, known.definition.end);
        let declaration = statement_of(node)
            .filter(|statement| {
                statement.kind() == "variable_declaration"
                    && known.kind == SymbolKind::Local
                    && reader.writes(reference.symbol).is_empty()
                    && reader.of_node(*statement).matches(['=', ',']).count() == 1
            })
            .ok_or_else(refused)?;
        let is_used_by_others = reader
            .analysis
            .occurrences(reference.symbol)
            .iter()
            .skip(1)
            .any(|place| !is_inside(*place));

        match &known.value {
            Value::Module(loaded) => found.loads.push(loaded.clone()),
            Value::Call(path) if path.starts_with("astral.") && !path.ends_with(')') => {}
            Value::Literal(kind) if *kind != "table" && !is_used_by_others => {}
            _ => return Err(refused()),
        }

        found.carried.insert(
            declaration.start_byte(),
            (known.name.clone(), reader.of_node(declaration).to_owned()),
        );

        if !is_used_by_others {
            found.unused.push(reader.whole_lines(span(declaration)));
        }
    }

    Ok(found)
}

fn name_start(moving: &Moving) -> usize {
    moving
        .function
        .child_by_field_name("name")
        .map_or(0, |name| name.start_byte())
}

/// The function's text for its new file, where it is called `name`.
fn function_text(moving: &Moving, name: &str, own: &[Span], table: Option<&str>) -> String {
    let reader = moving.reader;
    let part = span(moving.function);
    let mut edits: Vec<Edit> = own
        .iter()
        .map(|place| Edit {
            span: *place,
            text: table.unwrap_or_default().to_owned(),
        })
        .collect();

    edits.extend(
        own_uses(moving)
            .into_iter()
            .filter(|place| part.start <= place.start && place.end <= part.end)
            .map(|place| Edit {
                span: place,
                text: name.to_owned(),
            }),
    );

    let moved: Vec<Edit> = edits
        .into_iter()
        .map(|edit| Edit {
            span: Span {
                start: edit.span.start - part.start,
                end: edit.span.end - part.start,
            },
            text: edit.text,
        })
        .collect();
    let text = apply(reader.of_node(moving.function), &moved);

    text.strip_prefix("local ").unwrap_or(&text).to_owned()
}

/// Every place in the function's own file that names it, its declaration first.
fn own_uses(moving: &Moving) -> Vec<Span> {
    let reader = moving.reader;

    match moving.kind {
        Kind::Local(symbol) | Kind::Exported(symbol) => reader.analysis.occurrences(symbol),
        Kind::Member => reader
            .analysis
            .fields
            .iter()
            .filter(|field| field.table == reader.analysis.exported && field.field == moving.name)
            .filter_map(|field| {
                let node = reader.around(field.span.start, field.span.end);
                node.parent().map(span)
            })
            .collect(),
    }
}

/// The edits to the file that the function moves to.
fn received(
    moving: &Moving,
    reader: &Reader,
    needs: &Needs,
    comments: &str,
) -> Result<Vec<Edit>, String> {
    let name = moving.name;

    let taken = |wanted: &str| {
        reader
            .analysis
            .symbols
            .iter()
            .any(|symbol| symbol.name == wanted)
    };

    let giving = giving(reader).ok_or("that file gives nothing to others")?;
    let mut edits = Vec::new();

    let (text, table) = match &giving {
        Giving::Table(table, symbol) => {
            let has_it =
                reader.analysis.fields.iter().any(|field| {
                    field.table == Some(*symbol) && field.field == name && field.assigns
                });

            if has_it {
                return Err(format!("that file has another '{name}'"));
            }

            let is_hidden = below(moving.function).into_iter().any(|node| {
                node.kind() == "identifier"
                    && moving.reader.of_node(node) == *table
                    && !needs.own.contains(&span(node))
                    && moving.reader.symbol(node).is_some()
                    && !own_uses(moving)
                        .iter()
                        .any(|place| place.start == node.start_byte())
            });

            if is_hidden {
                return Err(format!("it uses the name '{table}' for something else"));
            }

            (
                function_text(moving, &format!("{table}.{name}"), &needs.own, Some(table)),
                Some(*table),
            )
        }
        Giving::Exports | Giving::List(_) if taken(name) => {
            return Err(format!("that file has another '{name}'"));
        }
        Giving::Exports => (
            format!("export {}", function_text(moving, name, &[], None)),
            None,
        ),
        Giving::List(_) => (
            format!("local {}", function_text(moving, name, &[], None)),
            None,
        ),
    };

    if table.is_none() && !needs.own.is_empty() {
        return Err("it uses that file itself".into());
    }

    let text = format!("{comments}{text}");

    match giving {
        Giving::Exports => {
            let end = reader.text.trim_end().len();
            edits.push(insertion(end, format!("\n\n{text}")));
        }
        Giving::Table(..) | Giving::List(_) => {
            let last = last_statement(reader).map_or(reader.text.len(), |last| last.start_byte());
            edits.push(insertion(
                reader.above_comments(last),
                format!("{text}\n\n"),
            ));
        }
    }

    if let Giving::List(list) = giving {
        edits.push(listed(reader, list, name));
    }

    let mut lines = Vec::new();

    for (wanted, line) in needs.carried.values() {
        if !taken(wanted) {
            lines.push(line.clone());
        } else if !reader.text.contains(line.as_str()) {
            return Err(format!("that file has another '{wanted}'"));
        }
    }

    let free = moving.reader.free_names();
    let used_free = below(moving.function).into_iter().find(|node| {
        node.kind() == "identifier"
            && free.contains_key(moving.reader.of_node(*node))
            && moving.reader.symbol(*node).is_none()
            && !is_field_name(*node)
            && taken(moving.reader.of_node(*node))
    });

    if let Some(node) = used_free {
        return Err(format!(
            "that file has another '{}'",
            moving.reader.of_node(node)
        ));
    }

    if !lines.is_empty() {
        edits.push(at_top(reader, &lines));
    }

    Ok(edits)
}

/// Adds `name = name` to `return { ... }`.
fn listed(reader: &Reader, list: Node, name: &str) -> Edit {
    let fields = list.named_children();

    let Some(last) = fields.last() else {
        return Edit {
            span: span(list),
            text: format!("{{ {name} = {name} }}"),
        };
    };

    let separator = if reader.of_node(list).contains('\n') {
        format!(",\n{}", reader.indent(last.start_byte()))
    } else {
        ", ".to_owned()
    };

    insertion(last.end_byte(), format!("{separator}{name} = {name}"))
}

/// Lets uses of the function go to its new file. Loads that file when `reader` doesn't yet.
fn pointed(
    reader: &Reader,
    uses: &[Span],
    module: &str,
    name: &str,
    is_other: bool,
) -> Result<Vec<Edit>, String> {
    if uses.is_empty() {
        return Ok(Vec::new());
    }

    let known = reader
        .analysis
        .symbols
        .iter()
        .enumerate()
        .find(|(index, symbol)| {
            symbol.value == Value::Module(module.to_owned())
                && reader.owner(symbol.definition).is_none()
                && reader.writes(*index).is_empty()
                && symbol.definition.end < uses.iter().map(|place| place.start).min().unwrap_or(0)
                && reader
                    .analysis
                    .symbols
                    .iter()
                    .filter(|other| other.name == symbol.name)
                    .count()
                    == 1
        });

    let mut edits = Vec::new();

    let variable = match known {
        Some((_, symbol)) => symbol.name.clone(),
        None => {
            let variable = reader.new_name(&variable_for(module));
            edits.push(at_top(
                reader,
                &[format!("local {variable} = require(\"{module}\")")],
            ));
            variable
        }
    };

    for place in uses {
        let shorthand = reader.analysis.shorthand_at(*place);

        if is_other && shorthand.is_some() {
            return Err("another file takes it out of the table by its name".into());
        }

        edits.push(match shorthand {
            Some(Shorthand::Field(whole)) => Edit {
                span: whole,
                text: format!("{name} = {variable}.{name}"),
            },
            Some(Shorthand::Binding) => return Err("it is taken out of a table".into()),
            None => Edit {
                span: *place,
                text: format!("{variable}.{name}"),
            },
        });
    }

    Ok(edits)
}

/// Where another file uses `name` of `module`.
fn uses_elsewhere(reader: &Reader, module: &str, name: &str) -> Result<Vec<Span>, String> {
    if !loaded_by(reader).iter().any(|loaded| loaded == module) {
        return Ok(Vec::new());
    }

    let loaders: Vec<usize> = (0..reader.analysis.symbols.len())
        .filter(|symbol| reader.analysis.module_of(*symbol) == Some(module))
        .collect();

    let is_loose = reader.analysis.calls.iter().any(|call| {
        call.path == "require"
            && call
                .arguments
                .first()
                .and_then(|argument| argument.string.as_ref())
                .is_some_and(|(loaded, _)| loaded == module)
            && call.name.is_none_or(|place| {
                let node = reader.around(place.start, place.end);
                let statement = statement_of(node);
                let is_plain = statement.is_some_and(|statement| {
                    statement.kind() == "function_call"
                        || loaders.iter().any(|symbol| {
                            span(statement)
                                .contains(reader.analysis.symbols[*symbol].definition.start)
                        })
                });

                !is_plain
            })
    });

    if is_loose {
        return Err("another file loads this one in a way that hides its uses".into());
    }

    let mut found = Vec::new();

    for loader in loaders {
        for place in reader.analysis.occurrences(loader).into_iter().skip(1) {
            let node = reader.around(place.start, place.end);

            let Some(index) = node.parent().filter(|_| node.field_name() == Some("table")) else {
                return Err("another file hands the whole table on".into());
            };

            let field = index
                .child_by_field_name("field")
                .or_else(|| index.child_by_field_name("method"));

            if index.kind() == "bracket_index_expression" {
                return Err("another file reads the table by a key".into());
            }

            if field.is_some_and(|field| reader.of_node(field) == name) {
                found.push(span(index));
            }
        }
    }

    Ok(found)
}

fn had(before: &str, name: &str) -> bool {
    Reader::of(before).free_names().contains_key(name)
}

fn check_compiles(
    addon: &Addon,
    compile: Compile,
    edits: &BTreeMap<PathBuf, Vec<Edit>>,
) -> Result<(), String> {
    for (path, edits) in edits {
        let Some(before) = addon.read(path) else {
            continue;
        };

        let after = apply(&before, edits);

        if let Some(problem) = compile(&after) {
            return Err(format!("the result wouldn't compile: {problem}"));
        }

        let known = Reader::of(addon.context.text).free_names();
        let lost = Reader::of(&after)
            .free_names()
            .into_keys()
            .find(|name| name != "require" && !known.contains_key(name) && !had(&before, name));

        if let Some(name) = lost {
            return Err(format!("the new place doesn't know '{name}'"));
        }
    }

    Ok(())
}

fn move_to(
    addon: &Addon,
    moving: &Moving,
    module: &str,
    new_text: Option<&str>,
    compile: Compile,
) -> Result<Change, String> {
    let reader = moving.reader;
    let context = addon.context;
    let here = module_name(addon.root, &context.path);
    let target = addon.path_of(module);

    if let Kind::Local(symbol) | Kind::Exported(symbol) = moving.kind
        && !reader.writes(symbol).is_empty()
    {
        return Err("it gets another value later".into());
    }

    let text = match new_text {
        Some(text) => text.to_owned(),
        None => addon.read(&target).ok_or("that file can't be read")?,
    };

    let other = Reader::of(&text);
    let needs = needs(moving, module)?;
    let part = span(moving.statement);
    let start = reader.above_comments(part.start);
    let comments = &reader.text[start..part.start];
    let mut edits = BTreeMap::new();
    let mut into = received(moving, &other, &needs, comments)?;

    let uses: Vec<Span> = own_uses(moving)
        .into_iter()
        .filter(|place| place.end <= part.start || part.end <= place.start)
        .collect();
    let is_member = moving.kind == Kind::Member;
    let mut from = pointed(reader, &uses, module, moving.name, false)?;
    let removed = reader.whole_lines(Span {
        start,
        end: part.end,
    });
    let gap = reader.text[removed.end..].len()
        - reader.text[removed.end..].trim_start_matches('\n').len();
    from.push(Edit {
        span: Span {
            start: removed.start,
            end: removed.end + gap,
        },
        text: String::new(),
    });
    from.extend(needs.unused.iter().map(|unused| Edit {
        span: *unused,
        text: String::new(),
    }));

    if let Some(here) = &here {
        let is_circle = !uses.is_empty() && addon.loads(module, here)
            || needs.loads.iter().any(|loaded| loaded == here);

        if is_circle {
            return Err("both files would load each other".into());
        }
    }

    if needs.loads.iter().any(|loaded| addon.loads(loaded, module)) {
        return Err("it needs a file that loads the other one".into());
    }

    let is_shared = is_member || matches!(moving.kind, Kind::Exported(_));

    if let Some(here) = here.filter(|_| is_shared) {
        let mut others = context.files.lua_files(addon.root);
        others.extend(context.files.test_files(addon.root));

        for path in others {
            if path == context.path {
                continue;
            }

            let Some(text) = addon.read(&path) else {
                continue;
            };

            let user = Reader::of(&text);
            let uses = uses_elsewhere(&user, &here, moving.name)?;

            if path == target {
                let Some(Giving::Table(table, _)) = giving(&user) else {
                    if uses.is_empty() {
                        continue;
                    }

                    return Err("that file uses it before it would have it".into());
                };

                into.extend(uses.into_iter().map(|place| Edit {
                    span: place,
                    text: format!("{table}.{}", moving.name),
                }));
                continue;
            }

            let is_circle = !uses.is_empty()
                && module_name(addon.root, &path).is_some_and(|user| addon.loads(module, &user));

            if is_circle {
                return Err("both files would load each other".into());
            }

            let pointed = pointed(&user, &uses, module, moving.name, true)?;

            if !pointed.is_empty() {
                edits.insert(path, pointed);
            }
        }
    }

    edits.insert(context.path.clone(), from);

    let created = match new_text {
        Some(text) => Some((target, apply(text, &into))),
        None => {
            edits.insert(target, into);
            None
        }
    };

    check_compiles(addon, compile, &edits)?;

    if let Some((_, text)) = &created
        && let Some(problem) = compile(text)
    {
        return Err(format!("the result wouldn't compile: {problem}"));
    }

    Ok(Change {
        edits,
        created,
        name: None,
    })
}

pub(super) fn proposals(
    context: &Context,
    reader: &Reader,
    compile: Compile,
    selection: Selection,
    can_create: bool,
) -> Vec<Proposal> {
    let Some(root) = context.root.as_deref() else {
        return Vec::new();
    };

    let Some(moving) = moving(reader, selection.start) else {
        return Vec::new();
    };

    let addon = Addon { context, root };
    let name = moving.name;
    let modules: Vec<String> = context
        .files
        .lua_files(root)
        .iter()
        .filter(|path| **path != context.path)
        .filter_map(|path| module_name(root, path))
        .collect();
    let new_module = format!("{NEW_FOLDER}.{name}");
    let is_free = addon.read(&addon.path_of(&new_module)).is_none();
    let created = (can_create && is_free).then(|| Proposal {
        title: format!("Move '{name}' to a new file, {NEW_FOLDER}/{name}.lua"),
        kind: MOVE,
        outcome: move_to(&addon, &moving, &new_module, Some(NEW_FILE), compile),
    });

    modules
        .iter()
        .take(MOST_FILES)
        .map(|module| Proposal {
            title: format!("Move '{name}' to {}", module.replace('.', "/") + ".lua"),
            kind: MOVE,
            outcome: move_to(&addon, &moving, module, None, compile),
        })
        .chain(created)
        .collect()
}
