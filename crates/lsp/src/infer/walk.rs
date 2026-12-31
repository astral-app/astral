use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use astral_lint::flow::text::literal;
use astral_lint::syntax::concrete::{Node, Tree, errors, parse};

use super::bind::Bound;
use super::certain::{Sources, collect_sources, gives_many};
use super::library::{Library, hint};
use super::model::{Function, Given, Part, Records, Type};
use super::modules::{Module, Modules};
use super::uses::{Uses, collect_uses};
use super::{Doubt, Inference, InferredHint, RecordField, Seen};
use crate::analysis::{Analysis, Span, SymbolKind, Value, analyse};
use astral_lint::language::TYPE_NAMES;

const DEEPEST_NAME: usize = 8;
const MOST_ROUNDS: usize = 16;
const PATIENT_ROUNDS: usize = 8;

const ITEM: &str = "[]";
const KEY: &str = "[#]";

/// Stands for the file itself among the functions that give values back.
const WHOLE_FILE: usize = usize::MAX;

const DEEPEST_VALUE: usize = 4;
const INSERT: &str = "table.insert";
const SUBSCRIBE: &str = "astral.events.on";

const EVENTS: [(&str, &str); 7] = [
    ("astral.Event.MessageCreate", "astral.MessageEvent"),
    ("astral.Event.MessageFilter", "astral.MessageEvent"),
    ("astral.Event.Gateway", "astral.GatewayEvent"),
    ("astral.Event.GatewaySend", "astral.GatewayFrame"),
    ("astral.Event.VoiceGatewaySend", "astral.GatewayFrame"),
    ("astral.Event.VoiceGatewayReceive", "astral.GatewayFrame"),
    ("astral.Event.VoiceState", "astral.VoiceState"),
];

const ENDS: [&str; 2] = ["error", "halt"];

const STANDS_ALONE: [&str; 8] = [
    "identifier",
    "dot_index_expression",
    "safe_index_expression",
    "bracket_index_expression",
    "function_call",
    "parenthesized_expression",
    "string",
    "interpolated_string",
];

type Place = (usize, String);
type Env = HashMap<Place, Type>;
type NamedTypes = HashMap<String, Type>;

#[derive(Clone, Default, PartialEq)]
struct Totals {
    places: HashMap<Place, Type>,
    returns: HashMap<usize, Vec<Type>>,
    /// The places that call a function that is only called by its name.
    calls: HashMap<usize, HashSet<usize>>,
}

/// What a call gives to a function.
struct Call {
    offset: usize,
    is_method: bool,
    has_names: bool,
    /// Whether the last argument can stand for more values.
    is_open: bool,
    /// Whether the first argument is the text `#`, which asks `select` for a number.
    counts_values: bool,
    arguments: Vec<Type>,
}

impl Call {
    fn argument(&self, index: usize) -> Type {
        match self.arguments.get(index) {
            _ if self.has_names => Type::unknown(),
            Some(value) => value.clone(),
            None if self.is_open => Type::unknown(),
            None => Type::nil(),
        }
    }
}

/// What stands in the head of a function.
#[derive(Clone, Default)]
struct Written {
    is_method: bool,
    names: Vec<String>,
    parameters: Vec<Type>,
    returns: Option<Vec<Type>>,
}

#[derive(Default)]
pub(super) struct Writes {
    pub(super) symbols: HashSet<usize>,
    pub(super) elsewhere: HashSet<usize>,
}

pub(super) struct Walker<'s, 't> {
    pub(super) source: &'s str,
    pub(super) library: &'s Library,
    pub(super) analysis: &'s Analysis,
    pub(super) symbols: &'s HashMap<usize, usize>,
    pub(super) writes: &'s Writes,
    pub(super) sources: Sources<'t>,
    last: Totals,
    next: Totals,
    env: Env,
    ended: bool,
    owners: Vec<usize>,
    conditions: HashMap<usize, Node<'t>>,
    open_places: HashSet<Place>,
    open_returns: HashSet<usize>,
    uses: Uses,
    pub(super) found: Option<Inference>,
    records: Records,
    types: NamedTypes,
    pub(super) modules: &'s Modules<'s>,
    signatures: HashMap<usize, Written>,
    /// The parameters of each function.
    functions: HashMap<usize, Vec<usize>>,
    probe: Option<usize>,
    probed: Option<(usize, Type)>,
    /// Whether the call at the probe gives exactly one value.
    probed_one: bool,
    /// Whether a `?.` earlier in the chain may skip the rest of it.
    skips: bool,
    /// Whether the last call may give more values like its last one.
    gives_more: bool,
}

pub(super) fn is_function(node: Node) -> bool {
    matches!(node.kind(), "function_definition" | "lambda_expression")
}

/// Whether an assignment to `target` changes what is in a table: `list[1]` or `list[]`.
fn unpacked_parameters<'t>(function: Node<'t>) -> Vec<Node<'t>> {
    let Some(list) = function.child_by_field_name("parameters") else {
        return Vec::new();
    };

    list.children()
        .map(|child| child.child_by_field_name("name").unwrap_or(child))
        .filter(|name| name.kind() == "destructured_parameter")
        .collect()
}

fn is_item(target: Node) -> bool {
    matches!(
        target.kind(),
        "bracket_index_expression" | "append_expression"
    )
}

/// Whether a chain such as `a?.b.c()` goes on after `node`.
fn is_continued(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };

    match parent.kind() {
        "dot_index_expression"
        | "safe_index_expression"
        | "bracket_index_expression"
        | "method_index_expression" => node.field_name() == Some("table"),
        "function_call" => node.field_name() == Some("name"),
        _ => false,
    }
}

pub(super) fn children_named<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    node.named_children()
        .into_iter()
        .find(|child| child.kind() == kind)
}

pub(super) fn kind_of(part: &Part) -> Option<&'static str> {
    Some(match part {
        Part::Nil(_) => "nil",
        Part::True | Part::False => "boolean",
        Part::Integer | Part::Number => "number",
        Part::String => "string",
        Part::Thread => "thread",
        Part::Function(_) | Part::Own(_) => "function",
        Part::Table | Part::List(_) | Part::Map(..) | Part::Shape(_) | Part::Named(_) => "table",
        Part::Namespace(_) | Part::Library(_) => return None,
    })
}

fn of_kind(kind: &str) -> Option<Type> {
    Some(match kind {
        "nil" => Type::nil(),
        "boolean" => Type::boolean(),
        "number" => Part::Number.into(),
        "string" => Part::String.into(),
        "table" => Part::Table.into(),
        "thread" => Part::Thread.into(),
        "function" => Part::Function(Rc::default()).into(),
        _ => return None,
    })
}

fn symbols_by_offset(analysis: &Analysis) -> HashMap<usize, usize> {
    let definitions = analysis
        .symbols
        .iter()
        .enumerate()
        .map(|(id, symbol)| (symbol.definition.start, id));

    analysis
        .references
        .iter()
        .map(|reference| (reference.span.start, reference.symbol))
        .chain(definitions)
        .collect()
}

pub(crate) fn targets(node: Node) -> Vec<Node> {
    match node.kind() {
        "assignment_statement" => children_named(node, "variable_list")
            .map(|list| list.children_by_field_name("name"))
            .unwrap_or_default(),
        "compound_assignment_statement" => node.child_by_field_name("name").into_iter().collect(),
        "increment_expression" => node.child_by_field_name("operand").into_iter().collect(),
        "unary_expression" if node.child(0).is_some_and(|first| first.kind() == "++") => {
            node.child_by_field_name("operand").into_iter().collect()
        }
        "function_declaration" if node.child(0).is_none_or(|first| first.kind() != "local") => {
            node.child_by_field_name("name").into_iter().collect()
        }
        _ => Vec::new(),
    }
}

fn find_writes(
    node: Node,
    symbols: &HashMap<usize, usize>,
    function: usize,
    declared_in: &mut HashMap<usize, usize>,
    writes: &mut Writes,
) {
    if let Some(&symbol) = symbols.get(&node.start_byte())
        && node.kind() == "identifier"
    {
        declared_in.entry(symbol).or_insert(function);
    }

    for target in targets(node) {
        if target.kind() == "identifier"
            && let Some(&symbol) = symbols.get(&target.start_byte())
            && node
                .parent()
                .is_none_or(|parent| parent.kind() != "variable_declaration")
        {
            writes.symbols.insert(symbol);

            if declared_in.get(&symbol) != Some(&function) {
                writes.elsewhere.insert(symbol);
            }
        }
    }

    let starts_function = matches!(
        node.kind(),
        "function_declaration" | "function_definition" | "lambda_expression" | "method_declaration"
    );

    for child in node.named_children() {
        let is_inside = starts_function && child.field_name() != Some("name");

        let function = if is_inside {
            node.start_byte() + 1
        } else {
            function
        };

        find_writes(child, symbols, function, declared_in, writes);
    }
}

/// What the callback of `astral.events.on` gets for the event written as `name`.
/// What `Reply(answer)` gives: the value, or nil and what is wrong with it.
fn read_as(value: &Type) -> Vec<Type> {
    vec![
        value.clone().join(&Type::nil()),
        Type::from(Part::String).join(&Type::nil()),
    ]
}

fn event_type(name: &str) -> Option<Type> {
    EVENTS
        .iter()
        .find(|(event, _)| *event == name)
        .map(|(_, class)| Part::Named((*class).into()).into())
}

fn collect_records(node: Node, source: &str, records: &mut Records) {
    let text = |node: Node| source[node.start_byte()..node.end_byte()].to_owned();

    if node.kind() == "record_declaration"
        && let Some(name) = node.child_by_field_name("name")
    {
        let fields = node
            .children_by_field_name("field")
            .into_iter()
            .filter_map(|field| {
                let name = field.child_by_field_name("name")?;
                let value = field.child_by_field_name("type")?;

                Some((text(name), hint(&text(value))))
            })
            .collect();
        records.insert(text(name), fields);
    }

    for child in node.named_children() {
        collect_records(child, source, records);
    }
}

fn collect_types(node: Node, source: &str, types: &mut NamedTypes) {
    let text = |node: Node| &source[node.start_byte()..node.end_byte()];

    if node.kind() == "type_statement"
        && let (Some(name), Some(written)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("type"),
        )
    {
        types.insert(text(name).to_owned(), hint(text(written)));
    }

    for child in node.named_children() {
        collect_types(child, source, types);
    }
}

fn named_types(source: &str) -> NamedTypes {
    let mut found = NamedTypes::new();

    if source.contains("type") {
        collect_types(parse(source).root_node(), source, &mut found);
    }

    found
}

/// Puts what the file's own names for types stand for in their place.
fn resolved(value: &Type, types: &NamedTypes, depth: usize) -> Type {
    if types.is_empty() || depth == DEEPEST_NAME {
        return value.clone();
    }

    let inner = |value: &Rc<Type>| Rc::new(resolved(value, types, depth + 1));

    let mut found = Type {
        parts: Vec::new(),
        is_open: value.is_open,
        given: value.given.clone(),
    };

    for part in &value.parts {
        match part {
            Part::Named(name) if types.contains_key(&**name) => {
                found = found.join(&resolved(&types[&**name], types, depth + 1));
            }
            Part::List(item) => found.add(Part::List(inner(item))),
            Part::Map(key, value) => found.add(Part::Map(inner(key), inner(value))),
            Part::Shape(fields) => found.add(Part::Shape(Rc::new(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), resolved(value, types, depth + 1)))
                    .collect(),
            ))),
            other => found.add(other.clone()),
        }
    }

    found
}

pub fn records(source: &str) -> Records {
    let mut found = Records::new();

    if source.contains("record") {
        collect_records(parse(source).root_node(), source, &mut found);
    }

    let types = named_types(source);

    for value in found.values_mut().flat_map(BTreeMap::values_mut) {
        *value = resolved(value, &types, 0);
    }

    found
}

pub fn infer(source: &str, library: &Library, modules: &Modules) -> Inference {
    let mut found = walked(source, library, modules, None).0;
    let unreadable = unreadable_lines(source);

    if !unreadable.is_empty() {
        let is_readable = |offset: usize| !unreadable.iter().any(|line| line.contains(&offset));

        found.seen.retain(|seen| is_readable(seen.span.start));
        found.hints.retain(|hint| is_readable(hint.offset));
        found.certain.retain(|doubt| is_readable(doubt.offset));
        found.possible.retain(|doubt| is_readable(doubt.offset));
        found
            .mistakes
            .retain(|mistake| is_readable(mistake.span.start));
    }

    found
}

/// The lines with code that is not finished, about which nothing can be said.
fn unreadable_lines(source: &str) -> Vec<Range<usize>> {
    errors(source)
        .into_iter()
        .map(|[start, end]| {
            let is_gap = start == end;

            let start = if is_gap {
                source[..start].trim_end().len()
            } else {
                start
            };

            let end = if is_gap { start } else { end };
            let first = source[..start].rfind('\n').map_or(0, |at| at + 1);
            let last = source[end..].find('\n').map_or(source.len(), |at| end + at);
            first..last + 1
        })
        .collect()
}

pub fn type_at(source: &str, library: &Library, modules: &Modules, end: usize) -> Option<Type> {
    walked(source, library, modules, Some(end)).1
}

/// Whether the call that ends at `end` gives exactly one value, as far as that is known.
pub fn gives_one_value(source: &str, library: &Library, modules: &Modules, end: usize) -> bool {
    settled(source, library, modules, Some(end), |walker| {
        walker.probed_one
    })
    .unwrap_or_default()
}

/// What the file `name` gives to the files that load it.
pub(super) fn module(source: &str, name: &str, library: &Library, modules: &Modules) -> Module {
    settled(source, library, modules, None, |walker| walker.given(name)).unwrap_or_default()
}

fn walked(
    source: &str,
    library: &Library,
    modules: &Modules,
    probe: Option<usize>,
) -> (Inference, Option<Type>) {
    settled(source, library, modules, probe, |walker| {
        let probed = walker.probed.take().map(|(_, value)| value);
        (walker.found.take().unwrap_or_default(), probed)
    })
    .unwrap_or_default()
}

/// The files that a file loads into its variables, each with the name of the variable.
fn loaded_modules(
    analysis: &Analysis,
    library: &Library,
    modules: &Modules,
) -> Vec<(String, Rc<Module>)> {
    analysis
        .symbols
        .iter()
        .filter_map(|symbol| match &symbol.value {
            Value::Module(module) => Some((symbol.name.clone(), modules.load(module, library)?)),
            _ => None,
        })
        .collect()
}

/// The records of a file and of the files that it loads.
pub fn all_records(source: &str, library: &Library, modules: &Modules) -> Records {
    let mut found = records(source);

    for (_, module) in loaded_modules(&analyse(source), library, modules) {
        found.extend(module.records.clone());
    }

    found
}

/// Gives the types of other files the names that this file has for them.
fn add_modules(walker: &mut Walker) {
    for (alias, module) in loaded_modules(walker.analysis, walker.library, walker.modules) {
        for (name, value) in &module.types {
            let name = format!("{alias}.{name}");

            if *value != Part::Named(name.as_str().into()).into() {
                walker.types.insert(name, value.clone());
            }
        }

        walker.records.extend(module.records.clone());
    }
}

/// Walks through a file until nothing new is found, and then once more for `finish`.
fn settled<R>(
    source: &str,
    library: &Library,
    modules: &Modules,
    probe: Option<usize>,
    finish: impl FnOnce(&mut Walker) -> R,
) -> Option<R> {
    let tree: Tree = parse(source);
    let root = tree.root_node();
    let analysis = analyse(source);
    let symbols = symbols_by_offset(&analysis);
    let mut writes = Writes::default();
    find_writes(root, &symbols, 0, &mut HashMap::new(), &mut writes);

    let mut sources = Sources::new();
    collect_sources(root, &symbols, &mut sources);

    let uses = collect_uses(root, source, &analysis, &symbols, &writes, &sources);

    let mut walker = Walker {
        uses,
        source,
        library,
        analysis: &analysis,
        symbols: &symbols,
        writes: &writes,
        sources,
        last: Totals::default(),
        next: Totals::default(),
        env: Env::new(),
        ended: false,
        owners: vec![WHOLE_FILE],
        conditions: HashMap::new(),
        open_places: HashSet::new(),
        open_returns: HashSet::new(),
        found: None,
        records: records(source),
        types: named_types(source),
        modules,
        signatures: HashMap::new(),
        functions: HashMap::new(),
        probe,
        probed: None,
        probed_one: false,
        skips: false,
        gives_more: false,
    };

    add_modules(&mut walker);

    for round in 0..MOST_ROUNDS {
        walker.round(root);

        if walker.next == walker.last {
            if walker.gives_up_on_calls() {
                continue;
            }

            walker.found = Some(Inference::default());
            walker.round(root);
            return Some(finish(&mut walker));
        }

        if round >= PATIENT_ROUNDS {
            walker.give_up_on_changes();
        }

        walker.last = std::mem::take(&mut walker.next);
    }

    None
}

/// A record as other files call it: `users.User`.
fn outside_name(name: &str, module: &str) -> String {
    format!("{module}.{name}")
}

impl<'s, 't> Walker<'s, 't> {
    fn given(&self, module: &str) -> Module {
        let exports = &self.analysis.exports;
        let returned = self
            .last
            .returns
            .get(&WHOLE_FILE)
            .and_then(|values| values.first());

        let value = if exports.is_empty() {
            let place = self.analysis.exported.map(|symbol| (symbol, String::new()));

            returned.map_or_else(Type::unknown, |value| {
                self.outside(value, place.as_ref(), module, 0)
            })
        } else {
            let fields = exports
                .iter()
                .map(|(name, symbol)| (name.clone(), self.exported(name, *symbol, module)))
                .collect();

            Part::Shape(Rc::new(fields)).into()
        };

        let types = exports
            .keys()
            .filter(|name| self.is_type_name(name))
            .map(|name| {
                (
                    name.clone(),
                    self.outside(&self.meant(name), None, module, 0),
                )
            })
            .collect();

        let records = self
            .records
            .iter()
            .map(|(name, fields)| {
                if name.contains('.') {
                    return (name.clone(), fields.clone());
                }

                let fields = fields
                    .iter()
                    .map(|(name, value)| (name.clone(), self.outside(value, None, module, 1)))
                    .collect();

                (outside_name(name, module), fields)
            })
            .collect();

        Module {
            value,
            types,
            records,
        }
    }

    fn exported(&self, name: &str, symbol: usize, module: &str) -> Type {
        if self.is_type_name(name) {
            let read = self.outside(&self.meant(name), None, module, 1);

            return Part::Function(Rc::new(Function {
                name: outside_name(name, module),
                names: vec!["value".to_owned()],
                parameters: vec![Type::unknown()],
                returns: read_as(&read),
                gives_more: false,
                is_from_file: true,
            }))
            .into();
        }

        let place = (symbol, String::new());
        self.outside(&self.total(&place), Some(&place), module, 0)
    }

    /// The fields that the file puts in the table at `place`.
    fn fields_at(&self, (symbol, path): &Place) -> Vec<(String, &Type)> {
        let prefix = format!("{path}.");

        self.last
            .places
            .iter()
            .filter(|((known, _), _)| known == symbol)
            .filter_map(|((_, place), value)| Some((place.strip_prefix(&prefix)?, value)))
            .filter(|(name, _)| !name.contains(['.', '[']))
            .map(|(name, value)| (name.to_owned(), value))
            .collect()
    }

    /// A value of this file as another file sees it, without anything that only this file knows.
    fn outside(&self, value: &Type, place: Option<&Place>, module: &str, depth: usize) -> Type {
        if depth > DEEPEST_VALUE {
            return Type::unknown();
        }

        let inner = |value: &Type| self.outside(value, None, module, depth + 1);

        let mut found = Type {
            parts: Vec::new(),
            is_open: value.is_open,
            given: value
                .given
                .clone()
                .filter(|given| matches!(given, Given::Named(_))),
        };

        for part in &value.parts {
            found.add(match part {
                Part::Nil(_) => Part::Nil(None),
                Part::Named(name) if !name.contains('.') && self.records.contains_key(&**name) => {
                    Part::Named(outside_name(name, module).into())
                }
                Part::List(item) => Part::List(Rc::new(inner(item))),
                Part::Map(key, value) => Part::Map(Rc::new(inner(key)), Rc::new(inner(value))),
                Part::Own(id) => self.outside_function(*id, place, module, depth),
                Part::Shape(_) | Part::Table => self.outside_table(part, place, module, depth),
                other => other.clone(),
            });
        }

        found
    }

    fn outside_table(
        &self,
        table: &Part,
        place: Option<&Place>,
        module: &str,
        depth: usize,
    ) -> Part {
        let mut fields = match table {
            Part::Shape(fields) => (**fields).clone(),
            _ => BTreeMap::new(),
        };

        for (name, value) in place.map(|place| self.fields_at(place)).unwrap_or_default() {
            let known = fields.entry(name).or_default();
            *known = std::mem::take(known).join(value);
        }

        if fields.is_empty() {
            return table.clone();
        }

        for (name, value) in &mut fields {
            let place = place.map(|(symbol, path)| (*symbol, format!("{path}.{name}")));
            *value = self.outside(value, place.as_ref(), module, depth + 1);
        }

        Part::Shape(Rc::new(fields))
    }

    fn outside_function(
        &self,
        id: usize,
        place: Option<&Place>,
        module: &str,
        depth: usize,
    ) -> Part {
        let inner = |values: &[Type]| -> Vec<Type> {
            values
                .iter()
                .map(|value| self.outside(value, None, module, depth + 1))
                .collect()
        };

        let written = self.signatures.get(&id).cloned().unwrap_or_default();
        let returns = written
            .returns
            .or_else(|| self.last.returns.get(&id).cloned())
            .unwrap_or_else(|| vec![Type::unknown()]);

        let named =
            |index: usize| Type::unknown().standing_for(Given::Named(index.to_string().into()));

        let returns: Vec<Type> = returns
            .iter()
            .map(|value| {
                value.filled(&|given| match given {
                    Given::Parameter(owner, index) if *owner == id => Some(named(*index)),
                    _ => None,
                })
            })
            .collect();
        let parameters: Vec<Type> = written
            .parameters
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if value.is_known() {
                    value.clone()
                } else {
                    named(index)
                }
            })
            .collect();
        let name = place.map_or(module, |(symbol, path)| match path.strip_prefix('.') {
            Some(path) => path,
            None => &self.analysis.symbols[*symbol].name,
        });

        Part::Function(Rc::new(Function {
            name: outside_name(name, module),
            names: written.names,
            parameters: inner(&parameters),
            returns: inner(&returns),
            gives_more: false,
            is_from_file: true,
        }))
    }

    fn round(&mut self, root: Node<'t>) {
        self.next = Totals::default();
        self.env = Env::new();
        self.ended = false;
        self.block(root);
    }

    /// Forgets the calls of functions that have more calls than the ones that were read.
    fn gives_up_on_calls(&mut self) -> bool {
        let known = self.uses.called.len();
        let calls = &self.last.calls;
        self.uses.called.retain(|function, count| {
            calls
                .get(function)
                .is_some_and(|calls| calls.len() == *count)
        });

        self.uses.called.len() < known
    }

    fn give_up_on_changes(&mut self) {
        for (place, value) in &mut self.next.places {
            if self.last.places.get(place) != Some(value) {
                self.open_places.insert(place.clone());
                *value = Type::unknown();
            }
        }

        for (function, returns) in &mut self.next.returns {
            if self.last.returns.get(function) != Some(returns) {
                self.open_returns.insert(*function);
                *returns = vec![Type::unknown()];
            }
        }
    }

    pub(super) fn text(&self, node: Node) -> &'s str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn total(&self, place: &Place) -> Type {
        self.last.places.get(place).cloned().unwrap_or_default()
    }

    fn record(&mut self, place: &Place, value: &Type) {
        if self.open_places.contains(place) {
            self.next.places.insert(place.clone(), Type::unknown());
            return;
        }

        let known = self.next.places.entry(place.clone()).or_default();
        *known = std::mem::take(known).join(&value.settled());
    }

    fn see(&mut self, node: Node, value: &Type) {
        if let Some(found) = &mut self.found
            && (value.is_known())
        {
            found.seen.push(Seen {
                span: Span {
                    start: node.start_byte(),
                    end: node.end_byte(),
                },
                name: self.source[node.start_byte()..node.end_byte()].to_owned(),
                value: value.clone(),
            });
        }
    }

    fn place(&self, node: Node) -> Option<Place> {
        match node.kind() {
            "identifier" => self
                .symbols
                .get(&node.start_byte())
                .map(|symbol| (*symbol, String::new())),
            "dot_index_expression" | "safe_index_expression" => {
                let (symbol, path) = self.place(node.child_by_field_name("table")?)?;
                let field = self.text(node.child_by_field_name("field")?);
                Some((symbol, format!("{path}.{field}")))
            }
            "parenthesized_expression" => self.place(*node.named_children().first()?),
            _ => None,
        }
    }

    fn forget_fields(&mut self, (symbol, path): &Place) {
        let prefix = format!("{path}.");
        self.env
            .retain(|(known, field), _| known != symbol || !field.starts_with(&prefix));
    }

    fn set(&mut self, place: &Place, value: Type) {
        self.forget_fields(place);
        self.record(place, &value);
        self.env.insert(place.clone(), value);
    }

    fn declare(&mut self, name: Node, value: Type, shows: bool) {
        let Some(&symbol) = self.symbols.get(&name.start_byte()) else {
            return;
        };

        let hinted = self.analysis.symbols[symbol]
            .hint
            .as_deref()
            .map(|written| self.meant(written))
            .filter(Type::is_known);
        let is_hinted = hinted.is_some();
        let value = hinted.unwrap_or(value);
        let place = (symbol, String::new());
        self.see(name, &value);
        self.set(&place, value.clone());

        if !shows || is_hinted {
            return;
        }

        let shown = if value.parts == [Part::Nil(None)] {
            self.total(&place)
        } else {
            value
        };

        self.hint(name.end_byte(), &shown);
    }

    fn hint(&mut self, offset: usize, value: &Type) {
        let is_plain = value
            .parts
            .iter()
            .all(|part| matches!(part, Part::Nil(_) | Part::Table | Part::Own(_)));

        if is_plain {
            return;
        }

        if let (Some(found), Some(label)) = (&mut self.found, value.label())
            && !matches!(label.as_str(), "table" | "function")
        {
            found.hints.push(InferredHint {
                offset,
                label: format!(": {label}"),
            });
        }
    }

    fn assign(&mut self, target: Node<'t>, value: Type) {
        if let Some(place) = self.place(target) {
            let is_hinted = place.1.is_empty() && self.analysis.symbols[place.0].hint.is_some();
            let value = if is_hinted { self.total(&place) } else { value };

            let shown = target.child_by_field_name("field").unwrap_or(target);

            if let Some(table) = target.child_by_field_name("table") {
                let base = self.expression(table);
                self.note_field(shown, &base);
            }

            self.see(shown, &value);
            self.set(&place, value);
            return;
        }

        for child in target.named_children() {
            if child.field_name() != Some("field") || is_item(target) {
                self.expression(child);
            }
        }

        if is_item(target)
            && let Some(place) = target
                .child_by_field_name("table")
                .and_then(|table| self.place(table))
        {
            if place.1.is_empty() && self.uses.filled.contains(&place.0) {
                let key = target
                    .child_by_field_name("field")
                    .map_or_else(|| Part::Integer.into(), |key| self.peek(key));
                self.fill(place.0, &key, &value);
                return;
            }

            self.forget_fields(&place);
            self.record(&(place.0, format!("{}[]", place.1)), &Type::unknown());
            self.env.insert(place, Part::Table.into());
        }
    }

    /// Notes a value that a table gets under a key.
    fn fill(&mut self, table: usize, key: &Type, value: &Type) {
        let value = value.without_nil().without_origin();

        if value != Type::default() {
            self.record(&(table, ITEM.to_owned()), &value);
            self.record(&(table, KEY.to_owned()), key);
        }
    }

    /// The table that `symbol` always is, with everything that the code puts into it.
    fn filled_table(&self, symbol: usize) -> Type {
        let start = self.total(&(symbol, String::new()));
        let (key, value) = (
            self.total(&(symbol, KEY.to_owned())),
            self.total(&(symbol, ITEM.to_owned())),
        );

        if value == Type::default() || !self.fields_at(&(symbol, String::new())).is_empty() {
            return start;
        }

        let is_index = !key.is_open
            && key
                .parts
                .iter()
                .all(|part| matches!(part, Part::Integer | Part::Number));

        match start.parts.as_slice() {
            [Part::List(item)] if is_index => {
                Part::List(Rc::new((**item).clone().join(&value))).into()
            }
            [Part::Table] if is_index => Part::List(Rc::new(value)).into(),
            [Part::Table] => Part::Map(Rc::new(key), Rc::new(value)).into(),
            [Part::List(_)] => Part::Table.into(),
            _ => start,
        }
    }

    fn block(&mut self, node: Node<'t>) {
        for child in node.named_children() {
            self.statement(child);
        }
    }

    fn body(&mut self, node: Node<'t>, skipped: &[&str]) {
        for child in node.named_children() {
            if child
                .field_name()
                .is_none_or(|field| !skipped.contains(&field))
            {
                self.statement(child);
            }
        }
    }

    fn statement(&mut self, node: Node<'t>) {
        self.skips = false;

        match node.kind() {
            "block" | "do_statement" | "chunk" | "export_statement" | "defer_statement" => {
                self.block(node);
            }
            "variable_declaration" => self.local(node),
            "destructuring_declaration" => self.destructured(node),
            "assignment_statement" => self.assignment(node),
            "compound_assignment_statement" => self.compound(node),
            "function_declaration" => self.declaration(node),
            "class_declaration" => self.class(node),
            "define_statement" => self.definition(node),
            "if_statement" => self.choice(node),
            "match_statement" => {
                self.matched(node);
            }
            "compile_time_if_statement" | "switch_statement" => self.loose(node, &[]),
            "while_statement" | "repeat_statement" => self.repeated(node),
            "for_statement" => self.counted(node),
            "return_statement" => self.returned(node),
            "break_statement" | "continue_statement" | "goto_statement" => self.ended = true,
            "function_call" => {
                self.expression(node);
                self.after_call(node);
            }
            "case_clause"
            | "default_clause"
            | "compile_time_elseif_clause"
            | "compile_time_else_clause" => self.block(node),
            "label_statement"
            | "comment"
            | "enum_declaration"
            | "record_declaration"
            | "empty_statement"
            | "use_statement"
            | "preprocessor_statement"
            | "type_statement"
            | "declare_statement" => {}
            _ => {
                self.expression(node);
            }
        }
    }

    fn after_call(&mut self, node: Node<'t>) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };

        let name = self.text(name);

        if ENDS.contains(&name) {
            self.ended = true;
        } else if name == "assert"
            && let Some(first) = node
                .child_by_field_name("arguments")
                .and_then(|arguments| arguments.named_children().first().copied())
        {
            self.narrow(first, true);
        }
    }

    fn values(&mut self, values: &[Node<'t>], wanted: usize) -> Vec<Type> {
        let mut found = Vec::new();
        self.gives_more = false;

        for (index, value) in values.iter().enumerate() {
            let is_last = index + 1 == values.len();

            if is_last && value.kind() == "function_call" {
                let results = self.call(*value);
                self.answer(*value, results.first().unwrap_or(&Type::nil()));
                found.extend(results);
            } else if is_last && matches!(value.kind(), "vararg_expression" | "try_expression") {
                self.expression(*value);
                found.resize(wanted.max(index + 1), Type::unknown());
            } else {
                found.push(self.expression(*value));
                self.gives_more = false;
            }
        }

        let more = found.last().filter(|_| self.gives_more).cloned();
        let is_open = values
            .last()
            .is_some_and(|value| value.kind() == "function_call")
            && found.last().is_some_and(|value| value.is_open);

        while found.len() < wanted {
            found.push(if let Some(value) = &more {
                value.clone()
            } else if is_open {
                Type::unknown()
            } else {
                Type::nil()
            });
        }

        found
    }

    fn local(&mut self, node: Node<'t>) {
        let assignment = children_named(node, "assignment_statement");
        let holder = assignment.unwrap_or(node);
        let names = children_named(holder, "variable_list")
            .map(|list| list.children_by_field_name("name"))
            .unwrap_or_default();
        let given = children_named(holder, "expression_list")
            .map(|list| list.children_by_field_name("value"))
            .unwrap_or_default();
        let values = self.values(&given, names.len());
        let first = names.first().copied();

        for (index, (name, value)) in names.into_iter().zip(values).enumerate() {
            let is_obvious = given.get(index).is_some_and(|value| {
                is_function(*value)
                    || matches!(
                        value.kind(),
                        "number" | "string" | "true" | "false" | "table_constructor"
                    )
            });
            self.declare(name, value, !is_obvious);

            if let (Some(condition), Some(&symbol)) = (
                given.get(index).filter(|given| {
                    matches!(given.kind(), "binary_expression" | "unary_expression")
                }),
                self.symbols.get(&name.start_byte()),
            ) && self.is_steady(name)
                && self.is_steady(*condition)
            {
                self.conditions.insert(symbol, *condition);
            }

            self.note_hinted(name, given.get(index).copied());
        }

        if let Some(guard) = node.child_by_field_name("guard") {
            self.guard(first, guard);
        }
    }

    /// The `else` of a local runs without a value, and what follows has one.
    fn guard(&mut self, name: Option<Node<'t>>, guard: Node<'t>) {
        let place = name.and_then(|name| self.place(name));
        let around = self.env.clone();
        let found = place
            .as_ref()
            .and_then(|place| self.env.get(place).cloned());

        if let Some(place) = &place {
            self.env.insert(place.clone(), Type::nil());
        }

        if let Some(body) = guard.child_by_field_name("body") {
            self.block(body);
        }

        self.env = around;
        self.ended = false;

        if let (Some(place), Some(found)) = (place, found) {
            self.env.insert(place, found.without_nil());
        }
    }

    fn destructured(&mut self, node: Node<'t>) {
        let Some(value) = node.child_by_field_name("value") else {
            return;
        };

        let base = self.expression(value);
        self.destructured_fields(node, &base);
    }

    fn destructured_fields(&mut self, node: Node<'t>, base: &Type) {
        for field in node.children_by_field_name("field") {
            let Some(name) = field.child_by_field_name("name") else {
                continue;
            };

            let found = match field.child_by_field_name("key") {
                Some(key) if key.kind() == "identifier" => {
                    self.note_field(key, base);
                    self.field(key, &base.without_nil(), self.text(key))
                }
                _ => Type::unknown(),
            };

            self.declare(name, found, true);
        }
    }

    /// Notes that `name` is a field of the record that `base` is.
    fn note_field(&mut self, name: Node, base: &Type) {
        for part in &base.parts {
            if let Part::Named(record) = part
                && self.records.contains_key(&**record)
            {
                self.note(name, record.to_string());
            }
        }
    }

    fn note(&mut self, name: Node, record: String) {
        let is_of_file = !record.contains('.');

        if let Some(found) = self.found.as_mut().filter(|_| is_of_file) {
            let field = RecordField {
                span: Span {
                    start: name.start_byte(),
                    end: name.end_byte(),
                },
                record,
            };

            if !found.record_fields.contains(&field) {
                found.record_fields.push(field);
            }
        }
    }

    /// Notes the fields of a table that is written for a record.
    fn note_table(&mut self, table: Node<'t>, record: &str) {
        for field in table.named_children() {
            if field.kind() == "field"
                && let Some(name) = field
                    .child_by_field_name("name")
                    .filter(|_| field.child(0).is_some_and(|first| first.kind() != "["))
            {
                self.note(name, record.to_owned());
            }
        }
    }

    fn note_hinted(&mut self, name: Node, value: Option<Node<'t>>) {
        let hinted = self
            .symbols
            .get(&name.start_byte())
            .and_then(|symbol| self.analysis.symbols[*symbol].hint.as_deref())
            .map(|hint| hint.trim_start_matches('?').to_owned())
            .filter(|hint| self.records.contains_key(hint));

        if let (Some(record), Some(table)) = (
            hinted,
            value.filter(|value| value.kind() == "table_constructor"),
        ) {
            self.note_table(table, &record);
        }
    }

    fn assignment(&mut self, node: Node<'t>) {
        let names = targets(node);
        let given = children_named(node, "expression_list")
            .map(|list| list.children_by_field_name("value"))
            .unwrap_or_default();
        let values = self.values(&given, names.len());

        for (name, value) in names.into_iter().zip(values) {
            self.assign(name, value);
        }
    }

    fn definition(&mut self, node: Node<'t>) {
        let value = node
            .child_by_field_name("value")
            .map_or_else(Type::unknown, |value| self.expression(value));

        if let Some(name) = node.child_by_field_name("name") {
            self.declare(name, value, true);
        }
    }

    /// `line := read()` as a condition.
    fn named_condition(&mut self, node: Node<'t>) -> Type {
        let value = node
            .child_by_field_name("value")
            .map_or_else(Type::unknown, |value| self.expression(value));
        let names = node
            .child_by_field_name("names")
            .map(|names| names.children_by_field_name("name"))
            .unwrap_or_default();

        for (index, name) in names.into_iter().enumerate() {
            let value = if index == 0 {
                value.clone()
            } else {
                Type::unknown()
            };

            self.declare(name, value, true);
        }

        value
    }

    fn increment(&mut self, node: Node<'t>) -> Type {
        let Some(target) = node.child_by_field_name("operand") else {
            return Type::unknown();
        };

        let before = self.expression(target);
        let after = arithmetic(&before, &Part::Integer.into(), "+");
        self.assign(target, after.clone());

        if node.kind() == "increment_expression" {
            before
        } else {
            after
        }
    }

    fn switched(&mut self, node: Node<'t>) -> Type {
        if let Some(value) = node.child_by_field_name("value") {
            self.expression(value);
        }

        let before = self.env.clone();
        let mut given = Type::default();

        for field in ["case", "default"] {
            for arm in node.children_by_field_name(field) {
                for value in arm.children_by_field_name("value") {
                    self.expression(value);
                }

                if let Some(body) = arm.child_by_field_name("body") {
                    given = given.join(&self.expression(body));
                }

                self.env.clone_from(&before);
            }
        }

        if node.child_by_field_name("default").is_none() {
            given.add(Part::Nil(None));
        }

        given
    }

    fn piped(&mut self, node: Node<'t>) -> Type {
        let mut given = Vec::new();

        if let Some(value) = node.child_by_field_name("value") {
            given.push(self.expression(value));
        }

        let callee = match node.child_by_field_name("function") {
            Some(function) if function.kind() != "method_index_expression" => {
                self.expression(function).without_nil()
            }
            _ => Type::unknown(),
        };

        if let Some(arguments) = node.child_by_field_name("arguments") {
            for argument in arguments.named_children() {
                given.push(self.expression(argument));
            }
        }

        let call = Call {
            offset: node.start_byte(),
            is_method: false,
            has_names: false,
            is_open: false,
            counts_values: false,
            arguments: given,
        };

        self.results(&callee, &call, &Bound::default())
            .into_iter()
            .next()
            .unwrap_or_else(Type::nil)
    }

    fn compound(&mut self, node: Node<'t>) {
        let (Some(name), Some(given)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };

        let before = self.expression(name);
        let value = self.expression(given);
        let operator = node
            .child_by_field_name("operator")
            .map(|operator| self.text(operator))
            .unwrap_or_default();

        let after = match operator {
            "??=" => before.without_nil().join(&value),
            "..=" => Part::String.into(),
            _ => arithmetic(&before, &value, operator),
        };

        self.assign(name, after);
    }

    fn joined(&self, sides: Vec<(Env, bool)>) -> (Env, bool) {
        let mut living = sides.iter().filter(|(_, ended)| !ended).map(|(env, _)| env);

        let Some(first) = living.next() else {
            return sides
                .into_iter()
                .next()
                .map_or_else(|| (Env::new(), true), |(env, _)| (env, true));
        };

        let mut joined = first.clone();

        for other in living {
            joined.retain(|place, value| {
                if let Some(also) = other.get(place) {
                    *value = std::mem::take(value).join(also);
                    true
                } else {
                    place.1.is_empty()
                }
            });
        }

        (joined, false)
    }

    fn choice(&mut self, node: Node<'t>) {
        let mut sides = Vec::new();
        let mut branch = Some(node);
        let mut alternatives = node.children_by_field_name("alternative").into_iter();
        let mut has_else = false;

        while let Some(part) = branch {
            if part.kind() == "else_statement" {
                has_else = true;
                self.block(part);
                sides.push((std::mem::take(&mut self.env), self.ended));
                break;
            }

            if let Some(condition) = part.child_by_field_name("condition") {
                self.expression(condition);
                self.check_condition(condition);
                let otherwise = self.env.clone();
                self.narrow(condition, true);

                if let Some(block) = part.child_by_field_name("consequence") {
                    self.block(block);
                }

                sides.push((std::mem::replace(&mut self.env, otherwise), self.ended));
                self.ended = false;
                self.narrow(condition, false);
            }

            branch = alternatives.next();
        }

        if !has_else {
            sides.push((std::mem::take(&mut self.env), false));
        }

        (self.env, self.ended) = self.joined(sides);
    }

    fn matched(&mut self, node: Node<'t>) -> Type {
        let value = node
            .child_by_field_name("value")
            .map_or_else(Type::unknown, |value| self.expression(value));
        let before = self.env.clone();
        let mut sides = Vec::new();
        let mut fits_anything = false;
        let mut given = Type::default();

        for arm in node.children_by_field_name("arm") {
            let patterns = arm.children_by_field_name("pattern");
            let condition = arm.child_by_field_name("condition");
            self.bind(&patterns, &value);

            if let ([pattern], Some(matched)) =
                (patterns.as_slice(), node.child_by_field_name("value"))
                && let Some(tested) = pattern.child_by_field_name("record")
            {
                self.tested(matched, tested, true);
            }

            if let Some(condition) = condition {
                self.expression(condition);
                self.check_condition(condition);
                self.narrow(condition, true);
            }

            match arm.child_by_field_name("body") {
                Some(body) if body.kind() == "block" => self.block(body),
                Some(body) => given = given.join(&self.expression(body)),
                None => {}
            }

            fits_anything |=
                condition.is_none() && patterns.iter().any(|pattern| pattern.kind() == "wildcard");
            sides.push((std::mem::replace(&mut self.env, before.clone()), self.ended));
            self.ended = false;
        }

        if !fits_anything {
            sides.push((before, false));
            given.add(Part::Nil(None));
        }

        (self.env, self.ended) = self.joined(sides);
        given
    }

    fn bind(&mut self, patterns: &[Node<'t>], value: &Type) {
        let mut bound = Vec::new();

        for pattern in patterns {
            self.pattern(*pattern, value, &mut bound);
        }

        let mut declared = HashSet::new();

        for (name, _) in &bound {
            let text = self.text(*name);

            if !declared.insert(text) {
                continue;
            }

            let mut found = bound
                .iter()
                .filter(|(other, _)| self.text(*other) == text)
                .fold(Type::default(), |found, (_, value)| found.join(value));
            let times = bound
                .iter()
                .filter(|(other, _)| self.text(*other) == text)
                .count();

            if times < patterns.len() {
                found.add(Part::Nil(None));
            }

            self.declare(*name, found, true);
        }
    }

    fn pattern(&mut self, node: Node<'t>, value: &Type, bound: &mut Vec<(Node<'t>, Type)>) {
        if node.kind() != "table_pattern" {
            if !matches!(node.kind(), "wildcard" | "type_pattern") {
                self.expression(node);
            }

            return;
        }

        for field in node.children_by_field_name("field") {
            let Some(name) = field.child_by_field_name("name") else {
                continue;
            };

            self.note_field(name, value);

            let found = self
                .field(name, &value.without_nil(), self.text(name))
                .without_nil();

            if let Some(inner) = field.child_by_field_name("value") {
                self.pattern(inner, &found, bound);
            } else if let Some(tested) = field.child_by_field_name("record") {
                bound.push((name, self.tested_type(tested)));
            } else {
                bound.push((name, found));
            }
        }
    }

    fn widen(&mut self, node: Node<'t>) {
        for target in targets(node) {
            let target = if is_item(target) {
                target.child_by_field_name("table").unwrap_or(target)
            } else {
                target
            };

            if let Some(place) = self.place(target) {
                self.forget_fields(&place);

                if place.1.is_empty() {
                    let total = self.total(&place).without_origin();
                    self.env.insert(place, total);
                } else {
                    self.env.remove(&place);
                }
            }
        }

        for child in node.named_children() {
            self.widen(child);
        }
    }

    fn loose(&mut self, node: Node<'t>, skipped: &[&str]) {
        self.widen(node);
        let before = self.env.clone();

        for child in node.named_children() {
            if child
                .field_name()
                .is_none_or(|field| !skipped.contains(&field))
            {
                self.statement(child);
                self.env.clone_from(&before);
                self.ended = false;
            }
        }
    }

    fn repeated(&mut self, node: Node<'t>) {
        self.widen(node);
        let before = self.env.clone();
        let condition = node.child_by_field_name("condition");

        if let Some(condition) = condition.filter(|_| node.kind() == "while_statement") {
            self.expression(condition);
            self.check_condition(condition);
            self.narrow(condition, true);
        }

        self.body(node, &["condition"]);

        if let Some(condition) = condition.filter(|_| node.kind() == "repeat_statement") {
            self.expression(condition);
            self.check_condition(condition);
        }

        self.env = before;
        self.ended = false;
    }

    fn counted(&mut self, node: Node<'t>) {
        let clause = node.child_by_field_name("clause");
        let (names, values) = clause.map_or_else(Default::default, |clause| self.clause(clause));
        self.widen(node);
        let before = self.env.clone();

        for (name, value) in names.into_iter().zip(values) {
            self.declare(name, value, true);
        }

        self.body(node, &["clause"]);
        self.env = before;
        self.ended = false;
    }

    /// `[for user in users if user.bot -> user.name]`.
    fn list(&mut self, node: Node<'t>) -> Type {
        let clause = node.child_by_field_name("clause");
        let (names, values) = clause.map_or_else(Default::default, |clause| self.clause(clause));
        self.widen(node);
        let before = self.env.clone();

        for (name, value) in names.into_iter().zip(values) {
            self.declare(name, value, true);
        }

        if let Some(condition) = node.child_by_field_name("condition") {
            self.expression(condition);
            self.narrow(condition, true);
        }

        let item = node
            .child_by_field_name("value")
            .map_or_else(Type::unknown, |value| self.expression(value));

        self.env = before;
        Part::List(Rc::new(item.without_nil())).into()
    }

    fn clause(&mut self, clause: Node<'t>) -> (Vec<Node<'t>>, Vec<Type>) {
        if clause.kind() == "for_numeric_clause" {
            let mut value = Type::default();

            for field in ["start", "end", "step"] {
                if let Some(node) = clause.child_by_field_name(field) {
                    let given = self.expression(node);

                    if field != "end" {
                        value = value.join(&given);
                    }
                }
            }

            let is_whole = value.parts == [Part::Integer] && !value.is_open;

            let part = if is_whole {
                Part::Integer
            } else {
                Part::Number
            };

            let names = clause.child_by_field_name("name").into_iter().collect();
            return (names, vec![part.into()]);
        }

        let names = children_named(clause, "variable_list")
            .map(|list| list.children_by_field_name("name"))
            .unwrap_or_default();
        let picks_items = names.len() == 1
            && clause.kind() == "for_generic_clause"
            && clause
                .parent()
                .is_some_and(|parent| parent.kind() == "list_expression");
        let given = clause.child_by_field_name("table").or_else(|| {
            children_named(clause, "expression_list")
                .and_then(|list| list.named_children().first().copied())
        });
        let mut values = given.map_or_else(Vec::new, |given| self.items(given));

        if picks_items {
            let is_table = given.is_some_and(|given| given.kind() != "function_call");
            values = values.into_iter().skip(1).filter(|_| is_table).collect();
        }

        if clause.kind() == "for_as_clause" {
            values = values.into_iter().skip(1).collect();
        }

        values.resize(names.len(), Type::unknown());
        (names, values)
    }

    fn items(&mut self, node: Node<'t>) -> Vec<Type> {
        let walked = (node.kind() == "function_call")
            .then(|| node.child_by_field_name("name"))
            .flatten()
            .filter(|name| matches!(self.text(*name), "pairs" | "ipairs"))
            .and_then(|_| node.child_by_field_name("arguments"))
            .and_then(|arguments| arguments.named_children().first().copied());

        let is_list = node
            .child_by_field_name("name")
            .is_some_and(|name| walked.is_some() && self.text(name) == "ipairs");
        let given = self.expression(walked.unwrap_or(node));
        let given = self.library.opened(&given.without_nil());

        match given.parts.as_slice() {
            [Part::List(item)] if !given.is_open => {
                vec![Part::Integer.into(), item.without_nil()]
            }
            [Part::Map(key, value)] if !given.is_open => {
                vec![(**key).clone(), value.without_nil()]
            }
            _ if is_list => vec![Part::Integer.into()],
            [Part::Function(_) | Part::Own(_)] => {
                let mut values = self.returns_of(&given);

                if let Some(first) = values.first_mut() {
                    *first = first.without_nil();
                }

                if self.text(node).contains("()") && self.text(node).contains("gmatch") {
                    values.clear();
                }

                values
            }
            _ => Vec::new(),
        }
    }

    fn returned(&mut self, node: Node<'t>) {
        let given: Vec<Node> = node
            .named_children()
            .into_iter()
            .flat_map(|child| {
                if child.kind() == "expression_list" {
                    child.named_children()
                } else {
                    vec![child]
                }
            })
            .collect();
        let values = self.values(&given, 0);
        self.give_back(values);
        self.ended = true;
    }

    fn give_back(&mut self, mut values: Vec<Type>) {
        let owner = self.owners.last().copied().unwrap_or_default();

        if self.open_returns.contains(&owner) {
            self.next.returns.insert(owner, vec![Type::unknown()]);
            return;
        }

        match self.next.returns.get_mut(&owner) {
            Some(known) => {
                let length = known.len().max(values.len());
                known.resize(length, Type::nil());
                values.resize(length, Type::nil());

                for (known, value) in known.iter_mut().zip(&values) {
                    *known = std::mem::take(known).join(value);
                }
            }
            None => {
                self.next.returns.insert(owner, values);
            }
        }
    }

    fn declaration(&mut self, node: Node<'t>) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };

        let value = Type::from(Part::Own(node.start_byte()));

        if name.kind() == "method_index_expression" {
            if let Some(table) = name.child_by_field_name("table") {
                self.expression(table);
            }
        } else if self.symbols.contains_key(&name.start_byte()) && name.kind() == "identifier" {
            let is_local = node.child(0).is_some_and(|first| first.kind() == "local");

            if is_local {
                self.declare(name, value, false);
            } else {
                self.assign(name, value);
            }
        } else {
            self.assign(name, value);
        }

        self.function(node, &[]);
    }

    fn class(&mut self, node: Node<'t>) {
        if let Some(name) = node.child_by_field_name("name") {
            self.declare(name, Type::unknown(), false);
        }

        for member in node.children_by_field_name("member") {
            if member.kind() == "method_declaration" {
                self.function(member, &[]);
            } else if let Some(value) = member.child_by_field_name("value") {
                self.expression(value);
            }
        }
    }

    fn function(&mut self, node: Node<'t>, expected: &[Type]) -> Type {
        let id = node.start_byte();
        let around = self.env.clone();
        let ended = std::mem::take(&mut self.ended);
        let changing: Vec<usize> = self.writes.symbols.iter().copied().collect();

        for symbol in changing {
            let place = (symbol, String::new());

            if self.env.contains_key(&place) {
                self.forget_fields(&place);
                let total = self.total(&place).without_origin();
                self.env.insert(place, total);
            }
        }

        self.owners.push(id);
        let places = node.child_by_field_name("parameters").map(|place| Span {
            start: place.start_byte(),
            end: place.end_byte(),
        });
        let parameters: Vec<(usize, Span)> = self
            .analysis
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| {
                symbol.kind == SymbolKind::Parameter
                    && places.is_some_and(|place| place.contains(symbol.definition.start))
            })
            .map(|(id, symbol)| (id, symbol.definition))
            .collect();

        let unpacked = unpacked_parameters(node);

        let mut written = Written {
            is_method: node
                .child_by_field_name("name")
                .is_some_and(|name| name.kind() == "method_index_expression"),
            returns: node
                .child_by_field_name("return_type")
                .and_then(|written| self.written_returns(written)),
            ..Written::default()
        };

        for (index, (symbol, span)) in parameters.iter().enumerate() {
            let hinted = self.analysis.symbols[*symbol]
                .hint
                .as_deref()
                .map(|written| self.meant(written));
            let is_hinted = hinted.is_some();
            let place = (*symbol, String::new());
            written
                .names
                .push(self.analysis.symbols[*symbol].name.clone());
            written
                .parameters
                .push(hinted.clone().unwrap_or_else(Type::unknown));
            let value = hinted.unwrap_or_else(|| {
                let known = if self.uses.called.contains_key(&id) {
                    self.total(&place)
                } else {
                    expected.get(index).cloned().unwrap_or_else(Type::unknown)
                };

                known.standing_for(Given::Parameter(id, index))
            });
            self.set(&place, value.clone());

            if let Some(names) = unpacked
                .iter()
                .find(|names| names.start_byte() == span.start)
            {
                self.destructured_fields(*names, &value);
            }

            if value.is_known()
                && let Some(found) = &mut self.found
            {
                found.seen.push(Seen {
                    span: *span,
                    name: self.analysis.symbols[*symbol].name.clone(),
                    value: value.clone(),
                });
            }

            if !is_hinted {
                self.hint(span.end, &value);
            }
        }

        self.signatures.insert(id, written);

        self.functions
            .insert(id, parameters.iter().map(|(symbol, _)| *symbol).collect());

        if let Some(body) = node.child_by_field_name("body") {
            if node.kind() == "lambda_expression" && body.kind() != "block" {
                let value = self.expression(body);
                self.give_back(vec![value]);
            } else {
                self.block(body);

                if !self.ended {
                    self.give_back(Vec::new());
                }

                if let (Some(place), Some(returns)) = (places, self.last.returns.get(&id)) {
                    let shown = match returns.as_slice() {
                        [only] => only.clone(),
                        _ => Type::unknown(),
                    };

                    self.hint(place.end, &shown);
                }
            }
        }

        self.owners.pop();
        self.env = around;
        self.ended = ended;
        Part::Own(id).into()
    }

    fn expression(&mut self, node: Node<'t>) -> Type {
        let value = self.evaluated(node);

        if STANDS_ALONE.contains(&node.kind()) {
            self.answer(node, &value);
        }

        value
    }

    /// Keeps the type of the longest expression that ends where the question is.
    fn answer(&mut self, node: Node, value: &Type) {
        if self.found.is_none() || self.probe != Some(node.end_byte()) {
            return;
        }

        let start = node.start_byte();

        self.probed = Some(match self.probed.take() {
            Some((known, found)) if known < start => (known, found),
            Some((known, found)) if known == start => (known, found.join(value)),
            _ => (start, value.clone()),
        });
    }

    fn evaluated(&mut self, node: Node<'t>) -> Type {
        match node.kind() {
            "nil" => Type::nil(),
            "true" => Part::True.into(),
            "false" => Part::False.into(),
            "number" => {
                let text = self.text(node);
                let is_whole = text.starts_with("0x") || !text.contains(['.', 'e', 'E']);

                if is_whole {
                    Part::Integer.into()
                } else {
                    Part::Number.into()
                }
            }
            "choice_expression" => node
                .child_by_field_name("field")
                .map_or_else(Type::unknown, |name| self.library.choice(self.text(name))),
            "string" => Part::String.into(),
            "interpolated_string" => {
                self.parts(node);
                Part::String.into()
            }
            "function_definition" | "lambda_expression" => self.function(node, &[]),
            "table_constructor" => self.table(node),
            "identifier" => {
                let value = self.name(node);
                self.see(node, &value);
                value
            }
            "dot_index_expression" | "safe_index_expression" => self.index(node),
            "bracket_index_expression" => self.bracket(node),
            "function_call" => self.call(node).into_iter().next().unwrap_or_else(Type::nil),
            "parenthesized_expression" => node
                .named_children()
                .first()
                .map_or_else(Type::unknown, |inner| self.expression(*inner)),
            "binary_expression" => self.binary(node),
            "increment_expression" => self.increment(node),
            "unary_expression" if !targets(node).is_empty() => self.increment(node),
            "unary_expression" => self.unary(node),
            "ternary_expression" | "if_expression" => self.ternary(node),
            "switch_expression" => self.switched(node),
            "pipe_expression" => self.piped(node),
            "named_condition" => self.named_condition(node),
            "class_expression" => {
                self.class(node);
                Type::unknown()
            }
            "membership_expression" => {
                self.parts(node);
                Type::boolean()
            }
            "match_expression" => self.matched(node),
            "list_expression" => self.list(node),
            "record_test" => {
                if let Some(value) = node.child_by_field_name("value") {
                    self.expression(value);
                }

                Type::boolean()
            }
            "type" | "comment" => Type::unknown(),
            _ => {
                self.parts(node);
                Type::unknown()
            }
        }
    }

    fn parts(&mut self, node: Node<'t>) {
        for child in node.named_children() {
            self.expression(child);
        }
    }

    fn name(&self, node: Node) -> Type {
        let text = self.text(node);

        match self.symbols.get(&node.start_byte()) {
            Some(symbol) if self.uses.filled.contains(symbol) => self.filled_table(*symbol),
            Some(symbol) => {
                let place = (*symbol, String::new());
                self.env
                    .get(&place)
                    .cloned()
                    .unwrap_or_else(|| self.total(&place))
            }
            None if text == "astral" => Part::Namespace("astral".into()).into(),
            None if matches!(text, "self" | "_G") => Type::unknown(),
            None => Part::Library(text.into()).into(),
        }
    }

    fn table(&mut self, node: Node<'t>) -> Type {
        self.check_keys(node);
        let mut named = BTreeMap::new();
        let mut items = Type::default();
        let mut is_plain = true;

        for field in node.named_children() {
            let Some(value) = field.child_by_field_name("value") else {
                self.expression(field);
                is_plain = false;
                continue;
            };

            let found = self.expression(value);

            if field.kind() == "record_copy" {
                match found.parts.as_slice() {
                    [Part::Shape(fields)] => named.extend((**fields).clone()),
                    _ => is_plain = false,
                }

                continue;
            }

            match field.child_by_field_name("name") {
                Some(name) if field.child(0).is_some_and(|first| first.kind() != "[") => {
                    self.see(name, &found);
                    named.insert(self.text(name).to_owned(), found);
                }
                Some(name) => {
                    self.expression(name);
                    is_plain = false;
                }
                None if value.kind() == "vararg_expression" => is_plain = false,
                None => items = items.join(&found),
            }
        }

        let has_items = items != Type::default();

        match (is_plain, named.is_empty(), has_items) {
            (true, false, false) => Part::Shape(Rc::new(named)).into(),
            (true, true, true) => Part::List(Rc::new(items)).into(),
            _ => Part::Table.into(),
        }
    }

    /// Whether a chain starts with a parameter whose type only its calls tell. They may have checked
    /// the value in ways that can't be seen here.
    fn is_from_calls(&self, chain: Node) -> bool {
        self.symbols.get(&chain.start_byte()).is_some_and(|symbol| {
            self.analysis.symbols[*symbol].hint.is_none()
                && self
                    .uses
                    .called
                    .keys()
                    .filter_map(|function| self.functions.get(function))
                    .any(|parameters| parameters.contains(symbol))
        })
    }

    fn doubt(&mut self, table: Node, value: &Type, field: &str) {
        let is_plain_name =
            table.kind() == "identifier" && self.symbols.contains_key(&table.start_byte());
        let is_changed_elsewhere = self
            .symbols
            .get(&table.start_byte())
            .is_some_and(|symbol| self.writes.elsewhere.contains(symbol));
        let text = self.text(table);
        let opened = self.library.opened(value);
        let is_certain = is_plain_name
            && !is_changed_elsewhere
            && opened.is_known()
            && opened.parts.iter().all(|part| {
                matches!(
                    part,
                    Part::Nil(_) | Part::True | Part::False | Part::Integer | Part::Number
                )
            });

        if self.is_from_calls(table) {
            return;
        }

        let Some(found) = &mut self.found else {
            return;
        };

        if is_certain {
            found.certain.push(Doubt {
                offset: table.start_byte(),
                message: format!(
                    "'{text}' is always {} here, so {field} fails",
                    value.label().unwrap_or_default()
                ),
            });
        } else if let Some(origin) = value.missing_from() {
            found.possible.push(Doubt {
                offset: table.start_byte(),
                message: format!(
                    "'{text}' may be nil, as {origin} can be; check it first, or use ?."
                ),
            });
        }
    }

    fn after_use(&mut self, table: Node, value: &Type) {
        if value.has_nil()
            && let Some(place) = self.place(table)
        {
            self.env.insert(place, value.without_nil());
        }
    }

    fn index(&mut self, node: Node<'t>) -> Type {
        let (Some(table), Some(field)) = (
            node.child_by_field_name("table"),
            node.child_by_field_name("field"),
        ) else {
            return Type::unknown();
        };

        let base = self.expression(table);
        let is_safe = node.kind() == "safe_index_expression";
        let name = self.text(field);
        self.link(table, &base, is_safe, &format!("reading .{name}"));
        self.check_member(table, field, &base);

        let value = self
            .place(node)
            .and_then(|place| self.env.get(&place).cloned())
            .unwrap_or_else(|| self.field(node, &base.without_nil(), name));
        let value = self.end_of_chain(node, value);

        self.note_field(field, &base);
        self.see(field, &value);
        value
    }

    /// Goes on with a chain behind `table`. A missing value before `?.` skips the rest of it, so
    /// what follows only counts on the values after that.
    fn link(&mut self, table: Node, base: &Type, is_safe: bool, use_of_it: &str) {
        if is_safe {
            self.skips |= base.has_nil();
            return;
        }

        self.doubt(table, base, use_of_it);

        if !self.skips {
            self.after_use(table, base);
        }
    }

    /// The type of a chain that may have been skipped, once nothing more follows `node`.
    fn end_of_chain(&mut self, node: Node, mut value: Type) -> Type {
        if !is_continued(node) && std::mem::take(&mut self.skips) {
            value.add(Part::Nil(None));
        }

        value
    }

    fn field(&self, node: Node, base: &Type, name: &str) -> Type {
        let record = base.parts.iter().find_map(|part| match part {
            Part::Named(record) => self.records.get(&**record),
            _ => None,
        });

        if let Some(fields) = record {
            return fields.get(name).cloned().unwrap_or_else(Type::unknown);
        }

        let base = self.library.opened(base);

        let mut found = Type {
            parts: Vec::new(),
            is_open: base.is_open || self.found.is_some() && base.parts.is_empty(),
            given: None,
        };

        for part in &base.parts {
            let value = match part {
                Part::Named(class) => self
                    .library
                    .class_field(class, name)
                    .cloned()
                    .unwrap_or_else(Type::unknown),
                Part::Namespace(path) => self.library.value(&format!("{path}.{name}")),
                Part::Library(path) => self.library.builtin_value(&format!("{path}.{name}")),
                Part::Shape(fields) => fields.get(name).cloned().unwrap_or_else(Type::unknown),
                Part::Map(_, value) => value.without_nil().join(&Type::nil()),
                _ => Type::unknown(),
            };

            found = found.join(&value);
        }

        let Some(place) = self.place(node) else {
            return found;
        };

        let given = self.total(&place);
        let is_own = base
            .parts
            .iter()
            .any(|part| matches!(part, Part::Shape(_) | Part::Table | Part::List(_)));

        if is_own && given != Type::default() {
            found.join(&given)
        } else {
            found
        }
    }

    fn bracket(&mut self, node: Node<'t>) -> Type {
        let (Some(table), Some(key)) = (
            node.child_by_field_name("table"),
            node.child_by_field_name("field"),
        ) else {
            self.parts(node);
            return Type::unknown();
        };

        let base = self.expression(table);
        let is_safe = node.child(1).is_some_and(|symbol| symbol.kind() == "?");
        self.link(table, &base, is_safe, "reading a field");
        self.argument(|walk| walk.expression(key));
        let base = self.library.opened(&base.without_nil());

        let value = match base.parts.as_slice() {
            [Part::List(value) | Part::Map(_, value)] if !base.is_open => {
                value.without_nil().join(&Type::nil())
            }
            _ => Type::unknown(),
        };

        self.end_of_chain(node, value)
    }

    /// Reads a value inside a chain, which has a chain of its own.
    fn argument(&mut self, read: impl FnOnce(&mut Self) -> Type) -> Type {
        let skips = std::mem::take(&mut self.skips);
        let value = read(self);
        self.skips = skips;
        value
    }

    fn call(&mut self, node: Node<'t>) -> Vec<Type> {
        let Some(name) = node.child_by_field_name("name") else {
            self.parts(node);
            return vec![Type::unknown()];
        };

        let given = node
            .child_by_field_name("arguments")
            .map(|arguments| {
                if arguments.kind() == "arguments" {
                    arguments.named_children()
                } else {
                    vec![arguments]
                }
            })
            .unwrap_or_default();

        let mut receiver = None;

        let callee = if name.kind() == "method_index_expression" {
            let (callee, base) = self.method(name);
            receiver = matches!(callee.parts.as_slice(), [Part::Library(_)]).then_some(base);
            callee
        } else {
            let callee = self.expression(name);

            if self.is_type(name) && !given.iter().any(|one| one.kind() == "table_constructor") {
                for argument in given {
                    self.expression(argument);
                }

                return self.reading(name);
            }

            if self.is_record(name) {
                for argument in given {
                    self.expression(argument);
                    self.note_table(argument, self.text(name));
                }

                return vec![Part::Named(self.text(name).into()).into()];
            }

            if name.kind() == "identifier" {
                self.doubt(name, &callee, "calling it");
                self.after_use(name, &callee);
            }

            callee.without_nil()
        };

        if let Some(module) = self.loaded(&callee, &given) {
            return vec![module];
        }

        self.answer(name, &callee);
        self.check_call(name, &callee, &given);
        self.note_pattern(name, &callee, &given);

        let signature = match callee.parts.as_slice() {
            [Part::Function(signature)] if !callee.is_open => Some(signature.clone()),
            [Part::Library(path)] if !callee.is_open => self.library.builtin(path).cloned(),
            _ => None,
        };

        let shift = usize::from(receiver.is_some());
        let mut bound = Bound::default();
        let mut arguments = Vec::new();

        if let (Some(signature), Some(receiver)) = (&signature, &receiver)
            && let Some(wanted) = signature.parameters.first()
        {
            bound.bind(wanted, receiver, self);
        }

        for (index, argument) in given.iter().enumerate() {
            if argument.kind() == "named_argument" {
                self.argument(|walk| {
                    argument
                        .child_by_field_name("value")
                        .map_or_else(Type::unknown, |value| walk.expression(value))
                });
                continue;
            }

            let expected = signature
                .as_ref()
                .and_then(|signature| signature.parameters.get(index + shift))
                .map(|expected| self.library.opened(expected))
                .and_then(|expected| {
                    expected.parts.iter().find_map(|part| match part {
                        Part::Function(callback) => Some(
                            callback
                                .parameters
                                .iter()
                                .map(|value| bound.apply(value))
                                .collect::<Vec<_>>(),
                        ),
                        _ => None,
                    })
                });
            let event = signature
                .as_ref()
                .filter(|signature| signature.name == SUBSCRIBE)
                .and_then(|_| event_type(self.text(given[0])));

            let expected = match event {
                Some(event) if index > 0 => Some(vec![event]),
                _ => expected,
            };

            let value = self.argument(|walk| match expected {
                Some(expected) if is_function(*argument) => walk.function(*argument, &expected),
                _ => walk.expression(*argument),
            });

            if let Some(wanted) = signature
                .as_ref()
                .and_then(|signature| signature.parameters.get(index + shift))
            {
                bound.bind(wanted, &value, self);
            }

            arguments.push(value);
        }

        if let Some(signature) = signature
            .as_ref()
            .filter(|signature| signature.is_from_file)
        {
            self.check_arguments(signature, &given, &arguments);
        }

        if let Some(signature) = &signature {
            self.check_ids(signature, shift, &given, &arguments);
        }

        self.note_insert(name, &callee, &given, &arguments);

        let call = Call {
            offset: node.start_byte(),
            is_method: name.kind() == "method_index_expression",
            has_names: arguments.len() < given.len(),
            is_open: given.last().is_some_and(|last| gives_many(*last)),
            counts_values: given
                .first()
                .is_some_and(|first| literal(self.text(*first)).as_deref() == Some("#")),
            arguments,
        };

        self.note_arguments(&callee, &call);
        self.gives_more = signature
            .as_ref()
            .is_some_and(|signature| signature.gives_more);
        let mut results = self.results(&callee, &call, &bound);

        if self.probe == Some(node.end_byte()) {
            self.probed_one =
                !callee.is_open && !self.gives_more && results.len() == 1 && results[0].is_known();
        }

        if let Some(first) = results.first_mut() {
            *first = self.end_of_chain(node, std::mem::take(first));
        } else {
            self.end_of_chain(node, Type::nil());
        }

        results
    }

    /// Notes what `table.insert` adds to a table.
    fn note_insert(
        &mut self,
        name: Node<'t>,
        callee: &Type,
        given: &[Node<'t>],
        arguments: &[Type],
    ) {
        let [Part::Library(path)] = callee.parts.as_slice() else {
            return;
        };

        let is_method = name.kind() == "method_index_expression";

        let table = if is_method {
            name.child_by_field_name("table")
        } else {
            given.first().copied()
        };

        if let (true, Some(table)) = (&**path == INSERT, table)
            && let Some(symbol) = self.symbols.get(&table.start_byte())
            && self.uses.filled.contains(symbol)
            && let Some(value) = arguments.last()
        {
            self.fill(*symbol, &Part::Integer.into(), value);
        }
    }

    /// Notes what a function that is only called by its name gets.
    fn note_arguments(&mut self, callee: &Type, call: &Call) {
        for part in &callee.parts {
            let Part::Own(function) = part else {
                continue;
            };

            if !self.uses.called.contains_key(function) {
                continue;
            }

            let parameters = self.functions.get(function).cloned().unwrap_or_default();

            for (index, symbol) in parameters.into_iter().enumerate() {
                let value = call.argument(index).without_origin().with_both_truths();
                self.record(&(symbol, String::new()), &value);
            }

            self.next
                .calls
                .entry(*function)
                .or_default()
                .insert(call.offset);
        }
    }

    /// What a value gives back when it is called.
    pub(super) fn returns_of(&self, value: &Type) -> Vec<Type> {
        match value.parts.as_slice() {
            _ if value.is_open => Vec::new(),
            [Part::Function(function)] => function.returns.clone(),
            [Part::Own(function)] => self
                .last
                .returns
                .get(function)
                .map_or_else(Vec::new, |found| found.iter().map(Type::settled).collect()),
            _ => Vec::new(),
        }
    }

    /// The file that `require` gives.
    fn loaded(&mut self, callee: &Type, given: &[Node<'t>]) -> Option<Type> {
        let ([Part::Library(path)], [name]) = (callee.parts.as_slice(), given) else {
            return None;
        };

        let name = (&**path == "require").then(|| literal(self.text(*name)))??;
        let module = self.modules.load(&name, self.library)?;

        Some(module.value.clone())
    }

    /// Whether `name` is a record or a type with a name.
    fn is_type(&self, name: Node) -> bool {
        self.is_record(name)
            || name.kind() == "identifier" && self.types.contains_key(self.text(name))
    }

    /// What `Reply(answer)` gives: the value, or nil and what is wrong with it.
    fn reading(&self, name: Node) -> Vec<Type> {
        read_as(&self.meant(self.text(name)))
    }

    /// What a type that stands in the file means.
    fn meant(&self, text: &str) -> Type {
        resolved(&hint(text), &self.types, 0)
    }

    /// What a function says it gives back; nothing for one that lists several types.
    fn written_returns(&self, node: Node) -> Option<Vec<Type>> {
        let value = (node.kind() == "type").then(|| self.meant(self.text(node)))?;

        Some(vec![value]).filter(|values| values[0].is_known())
    }

    fn is_type_name(&self, name: &str) -> bool {
        self.records.contains_key(name) || self.types.contains_key(name)
    }

    fn is_record(&self, name: Node) -> bool {
        name.kind() == "identifier" && self.records.contains_key(self.text(name))
    }

    /// The method that a call names, and the value that it is called on.
    fn method(&mut self, name: Node<'t>) -> (Type, Type) {
        let (Some(table), Some(method)) = (
            name.child_by_field_name("table"),
            name.child_by_field_name("method"),
        ) else {
            return (Type::unknown(), Type::unknown());
        };

        let base = self.expression(table);
        let text = self.text(method);
        let is_safe = name.child(1).is_some_and(|symbol| symbol.kind() == "?:");
        self.note_field(method, &base);
        self.link(table, &base, is_safe, &format!("calling :{text}()"));
        self.check_member(table, method, &base);
        let base = self.library.opened(&base.without_nil());

        let found = match base.parts.as_slice() {
            [Part::List(_) | Part::Map(..)]
                if !base.is_open && self.library.builtin(&format!("table.{text}")).is_some() =>
            {
                Part::Library(format!("table.{text}").into()).into()
            }
            [Part::String] if !base.is_open => {
                Part::Library(format!("string.{text}").into()).into()
            }
            [Part::Named(class)] if !base.is_open => self
                .library
                .class_field(class, text)
                .cloned()
                .unwrap_or_else(Type::unknown),
            [] if !base.is_open => Type::default(),
            _ => Type::unknown(),
        };

        (found, base)
    }

    fn results(&self, callee: &Type, call: &Call, bound: &Bound) -> Vec<Type> {
        let arguments = &call.arguments;

        if callee.is_open {
            return vec![Type::unknown()];
        }

        match callee.parts.as_slice() {
            [] => vec![Type::default()],
            [Part::Function(signature)] if signature.name == "astral.settings.get" => {
                let fallback = arguments
                    .get(1)
                    .map_or_else(Type::unknown, Type::without_nil);
                let is_given = fallback.is_known();
                vec![if is_given { fallback } else { Type::unknown() }]
            }
            [Part::Function(signature)] if signature.name.is_empty() => vec![Type::unknown()],
            [Part::Function(signature)] => bound.returns(signature),
            [Part::Own(function)] => {
                let is_method = self
                    .signatures
                    .get(function)
                    .is_some_and(|written| written.is_method);

                let given = |given: &Given| match given {
                    Given::Parameter(owner, index) if owner == function => {
                        Some(if is_method == call.is_method {
                            call.argument(*index)
                        } else {
                            Type::unknown()
                        })
                    }
                    _ => None,
                };

                self.last.returns.get(function).map_or_else(
                    || vec![Type::default()],
                    |found| found.iter().map(|value| value.filled(&given)).collect(),
                )
            }
            [Part::Library(path)] if &**path == "select" && call.counts_values => {
                vec![Part::Integer.into()]
            }
            [Part::Library(path)] if &**path == "assert" => {
                arguments.iter().map(Type::without_nil).collect()
            }
            [Part::Library(path)] => self.library.builtin(path).map_or_else(
                || vec![Type::unknown()],
                |function| {
                    bound
                        .returns(function)
                        .iter()
                        .map(Type::without_origin)
                        .collect()
                },
            ),
            _ => vec![Type::unknown()],
        }
    }

    fn falsy(&self, value: &Type) -> Type {
        self.library
            .opened(value)
            .keep(|part| matches!(part, Part::Nil(_) | Part::False))
    }

    fn binary(&mut self, node: Node<'t>) -> Type {
        let (Some(left), Some(right), Some(operator)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
            node.child_by_field_name("operator"),
        ) else {
            self.parts(node);
            return Type::unknown();
        };

        let first = self.expression(left);
        let operator = self.text(operator);

        if matches!(operator, "and" | "or" | "??") {
            let before = self.env.clone();

            if operator != "??" {
                self.narrow(left, operator == "and");
            }

            let second = self.expression(right);
            self.env = before;

            return match operator {
                "and" => self.falsy(&first).join(&second),
                "or" => first.truthy().join(&second),
                _ => first.without_nil().join(&second),
            };
        }

        let second = self.expression(right);
        self.check_comparison(node, [(left, &first), (right, &second)], operator);

        match operator {
            "==" | "~=" | "!=" | "<" | ">" | "<=" | ">=" | "instanceof" => Type::boolean(),
            ".." => {
                let is_text = |value: &Type| {
                    value
                        .parts
                        .iter()
                        .all(|part| matches!(part, Part::String | Part::Integer | Part::Number))
                };

                if is_text(&first) && is_text(&second) {
                    Part::String.into()
                } else {
                    Type::unknown()
                }
            }
            _ => arithmetic(&first, &second, operator),
        }
    }

    fn unary(&mut self, node: Node<'t>) -> Type {
        let operand = node
            .child_by_field_name("operand")
            .map_or_else(Type::unknown, |operand| self.expression(operand));
        let operator = node
            .child_by_field_name("operator")
            .map(|operator| self.text(operator))
            .unwrap_or_default();

        match operator {
            "not" | "!" => Type::boolean(),
            "#" => Part::Integer.into(),
            _ => arithmetic(&operand, &operand, operator),
        }
    }

    fn ternary(&mut self, node: Node<'t>) -> Type {
        let (Some(condition), Some(yes), Some(no)) = (
            node.child_by_field_name("condition"),
            node.child_by_field_name("consequence"),
            node.child_by_field_name("alternative"),
        ) else {
            self.parts(node);
            return Type::unknown();
        };

        self.expression(condition);
        self.check_condition(condition);
        let before = self.env.clone();
        self.narrow(condition, true);
        let first = self.expression(yes);
        self.env.clone_from(&before);
        self.narrow(condition, false);
        let second = self.expression(no);
        self.env = before;
        first.join(&second)
    }

    fn peek(&mut self, node: Node<'t>) -> Type {
        let found = self.found.take();

        let value = match node.kind() {
            "identifier" => self.name(node),
            _ => self.argument(|walk| walk.expression(node)),
        };

        self.found = found;
        value
    }

    fn tested(&mut self, value: Node<'t>, tested: Node<'t>, is_true: bool) {
        let kind = self.tested_text(tested);

        if of_kind(kind).is_some() {
            self.narrow_kind(value, kind, is_true);
        } else if is_true && let Some(place) = self.place(value) {
            let tested = self.tested_type(tested);
            self.env.insert(place, tested);
        }
    }

    /// The type after `is`, with the `[]` that follow its name.
    fn tested_text(&self, name: Node<'t>) -> &'s str {
        let end = name
            .parent()
            .map_or(name.end_byte(), |test| test.end_byte());

        &self.source[name.start_byte()..end]
    }

    fn tested_type(&self, name: Node<'t>) -> Type {
        let is_known = self.is_type(name) || TYPE_NAMES.contains(&self.text(name));

        if is_known {
            self.meant(self.tested_text(name))
        } else {
            Type::unknown()
        }
    }

    fn narrow(&mut self, node: Node<'t>, is_true: bool) {
        match node.kind() {
            "parenthesized_expression" => {
                if let Some(inner) = node.named_children().first() {
                    self.narrow(*inner, is_true);
                }
            }
            "unary_expression" => {
                if let (Some(operator), Some(operand)) = (
                    node.child_by_field_name("operator"),
                    node.child_by_field_name("operand"),
                ) && matches!(self.text(operator), "not" | "!")
                {
                    self.narrow(operand, !is_true);
                }
            }
            "binary_expression" => self.narrow_binary(node, is_true),
            "named_condition" => {
                if let Some(name) = node
                    .child_by_field_name("names")
                    .and_then(|names| names.child_by_field_name("name"))
                {
                    self.narrow(name, is_true);
                }
            }
            "record_test" => {
                if let (Some(value), Some(tested)) = (
                    node.child_by_field_name("value"),
                    node.child_by_field_name("record"),
                ) {
                    self.tested(value, tested, is_true);
                }
            }
            "identifier" | "dot_index_expression" | "safe_index_expression" => {
                let value = self.peek(node);

                let value = if is_true {
                    value.truthy()
                } else {
                    self.falsy(&value)
                };

                self.keep(node, value);

                if is_true {
                    self.holds(node);
                }

                self.narrow_origin(node, is_true);
            }
            _ => {}
        }
    }

    fn narrow_origin(&mut self, node: Node<'t>, is_true: bool) {
        let made_from = self
            .symbols
            .get(&node.start_byte())
            .filter(|_| node.kind() == "identifier")
            .and_then(|symbol| self.conditions.get(symbol).copied());

        if let Some(condition) = made_from {
            self.narrow(condition, is_true);
        }
    }

    fn is_steady(&self, node: Node) -> bool {
        self.symbols
            .get(&node.start_byte())
            .is_none_or(|symbol| !self.writes.symbols.contains(symbol))
            && node
                .named_children()
                .into_iter()
                .all(|child| self.is_steady(child))
    }

    fn keep(&mut self, node: Node, value: Type) {
        if let Some(place) = self.place(node) {
            self.env.insert(place, value);
        }
    }

    fn holds(&mut self, node: Node<'t>) {
        let mut table = node.child_by_field_name("table");

        while let Some(inner) = table {
            if self.place(inner).is_some() {
                let value = self.peek(inner).without_nil();
                self.keep(inner, value);
                self.narrow_origin(inner, true);
            }

            table = inner.child_by_field_name("table");
        }
    }

    fn narrow_binary(&mut self, node: Node<'t>, is_true: bool) {
        let (Some(left), Some(right), Some(operator)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
            node.child_by_field_name("operator"),
        ) else {
            return;
        };

        match (self.text(operator), is_true) {
            ("and", true) | ("or", false) => {
                self.narrow(left, is_true);
                self.narrow(right, is_true);
            }
            ("or", true) if matches!(right.kind(), "nil" | "false") => self.narrow(left, true),
            ("and", false) | ("or", true) => {
                let before = self.env.clone();
                self.narrow(left, is_true);
                let first = std::mem::replace(&mut self.env, before);
                self.narrow(left, !is_true);
                self.narrow(right, is_true);
                let second = std::mem::take(&mut self.env);
                (self.env, _) = self.joined(vec![(first, false), (second, false)]);
            }
            ("==", _) => {
                self.narrow_equal(left, right, is_true);
                self.narrow_equal(right, left, is_true);
            }
            ("~=" | "!=", _) => {
                self.narrow_equal(left, right, !is_true);
                self.narrow_equal(right, left, !is_true);
            }
            _ => {}
        }
    }

    fn narrow_equal(&mut self, node: Node<'t>, other: Node<'t>, is_equal: bool) {
        if other.kind() == "nil" {
            let value = self.peek(node);

            let value = if is_equal {
                self.library
                    .opened(&value)
                    .keep(|part| matches!(part, Part::Nil(_)))
            } else {
                value.without_nil()
            };

            self.keep(node, value);

            if !is_equal {
                self.holds(node);
            }
        } else if let Some(tested) = self.tested_kind(node) {
            if let Some(kind) = other
                .child_by_field_name("content")
                .map(|content| self.text(content))
            {
                self.narrow_kind(tested, kind, is_equal);
            }
        } else if is_equal && matches!(other.kind(), "string" | "number" | "true" | "false") {
            let value = self.peek(node).without_nil();
            self.keep(node, value);
            self.holds(node);
        }
    }

    fn tested_kind(&self, node: Node<'t>) -> Option<Node<'t>> {
        let name = (node.kind() == "function_call")
            .then(|| node.child_by_field_name("name"))
            .flatten()?;

        (self.text(name) == "type")
            .then(|| node.child_by_field_name("arguments"))
            .flatten()?
            .named_children()
            .first()
            .copied()
    }

    fn narrow_kind(&mut self, node: Node<'t>, kind: &str, is_equal: bool) {
        let value = self.peek(node);
        let mut kept = self
            .library
            .opened(&value)
            .keep(|part| kind_of(part).is_none_or(|known| (known == kind) == is_equal));

        if is_equal {
            if kept.is_open
                && let Some(wanted) = of_kind(kind)
            {
                kept.is_open = false;

                if kept.parts.is_empty() {
                    kept = wanted;
                }
            }

            self.keep(node, kept);

            if kind != "nil" {
                self.holds(node);
            }
        } else {
            self.keep(node, kept);
        }
    }
}

fn arithmetic(left: &Type, right: &Type, operator: &str) -> Type {
    let is_number = |value: &Type| {
        value
            .parts
            .iter()
            .all(|part| matches!(part, Part::Integer | Part::Number))
    };

    let is_whole = |value: &Type| value.parts.iter().all(|part| *part == Part::Integer);

    if left.is_open || right.is_open || !is_number(left) || !is_number(right) {
        return Type::unknown();
    }

    if left.parts.is_empty() && right.parts.is_empty() {
        return Type::default();
    }

    if is_whole(left) && is_whole(right) && !operator.starts_with(['/', '^']) && operator != "**" {
        Part::Integer.into()
    } else {
        Part::Number.into()
    }
}
