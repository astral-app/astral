use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::analysis::{Analysis, Span, SymbolKind, analyse};
use crate::syntax::concrete::{Node, parse};

const SHOWN_TEXT: usize = 40;
const ANY_FIELD: &str = "[…]";
const PASSES_ON: [&str; 2] = ["setmetatable", "table.freeze"];

#[derive(Clone, Debug)]
pub(crate) enum Meaning {
    Symbol(usize),
    Global(String),
    Field(Box<Meaning>, String),
    Function(usize),
    Table(Rc<Vec<(String, Meaning)>>),
    Module(String),
    Returned(Box<Meaning>),
    OneOf(Vec<Meaning>),
    Plain,
    Unknown(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Given {
    pub meaning: Meaning,
    pub text: String,
}

#[derive(Debug)]
pub(crate) struct Call {
    pub callee: Meaning,
    pub method: Option<String>,
    pub arguments: Vec<Given>,
    pub text: String,
    pub line: usize,
    pub is_guarded: bool,
}

impl Call {
    pub fn given(&self) -> impl Iterator<Item = (usize, &Given)> {
        self.arguments
            .iter()
            .enumerate()
            .skip(usize::from(self.method.is_some()))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Body {
    pub name: Option<String>,
    pub line: usize,
    pub parameters: Vec<usize>,
    pub takes_self: bool,
    pub calls: Vec<Call>,
    pub returns: Vec<Meaning>,
}

type Root = Result<usize, String>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Slot {
    root: Root,
    path: String,
}

impl Slot {
    pub fn of(meaning: &Meaning) -> Option<Slot> {
        match meaning {
            Meaning::Symbol(symbol) => Some(Slot {
                root: Ok(*symbol),
                path: String::new(),
            }),
            Meaning::Global(name) => Some(Slot {
                root: Err(name.clone()),
                path: String::new(),
            }),
            Meaning::Field(base, name) => Slot::of(base).map(|slot| slot.field(name)),
            _ => None,
        }
    }

    pub fn field(mut self, name: &str) -> Slot {
        self.path.push('.');
        self.path.push_str(name);
        self
    }

    pub fn any_field(self) -> Slot {
        self.field(ANY_FIELD)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Unit {
    pub functions: Vec<Body>,
    held: HashMap<Root, BTreeMap<String, Vec<Meaning>>>,
    pub names: Vec<String>,
    pub parameters: HashMap<usize, (usize, usize)>,
    pub spots: Vec<(Span, Meaning)>,
    pub modules: Vec<String>,
}

impl Unit {
    pub fn held(&self, slot: &Slot) -> &[Meaning] {
        self.held
            .get(&slot.root)
            .and_then(|paths| paths.get(&slot.path))
            .map_or(&[], Vec::as_slice)
    }

    pub fn held_inside(&self, slot: &Slot) -> impl Iterator<Item = &Meaning> {
        self.held
            .get(&slot.root)
            .into_iter()
            .flatten()
            .filter(|(path, _)| {
                path.strip_prefix(&slot.path)
                    .is_some_and(|rest| rest.starts_with('.'))
            })
            .flat_map(|(_, held)| held)
    }
}

struct Reader<'s> {
    source: &'s str,
    symbols: HashMap<usize, usize>,
    analysis: Analysis,
    unit: Unit,
    selves: Vec<Meaning>,
    known: HashMap<usize, usize>,
    is_guarded: bool,
}

pub(crate) fn line_at(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

pub(crate) fn read(source: &str) -> Unit {
    let tree = parse(source);
    let analysis = analyse(source);
    let symbols = analysis
        .references
        .iter()
        .map(|reference| (reference.span.start, reference.symbol))
        .chain(
            analysis
                .symbols
                .iter()
                .enumerate()
                .map(|(index, symbol)| (symbol.definition.start, index)),
        )
        .collect();

    let mut reader = Reader {
        source,
        symbols,
        unit: Unit {
            names: analysis
                .symbols
                .iter()
                .map(|symbol| symbol.name.clone())
                .collect(),
            functions: vec![Body {
                line: 1,
                ..Body::default()
            }],
            ..Unit::default()
        },
        analysis,
        selves: Vec::new(),
        known: HashMap::new(),
        is_guarded: false,
    };

    reader.children(tree.root_node(), 0);

    reader.unit
}

fn is_choice(node: Node) -> bool {
    node.child_by_field_name("operator")
        .is_some_and(|operator| matches!(operator.kind(), "or" | "and" | "??"))
}

fn has_return(node: Node) -> bool {
    match node.kind() {
        "return_statement" => true,
        "function_declaration" | "function_definition" | "lambda_expression" => false,
        _ => node.named_children().into_iter().any(has_return),
    }
}

fn is_function(node: Node) -> bool {
    matches!(node.kind(), "function_definition" | "lambda_expression")
}

impl<'s> Reader<'s> {
    fn text(&self, node: Node) -> &'s str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn shown(&self, node: Node) -> String {
        let line = self.text(node).lines().next().unwrap_or_default();

        if line.chars().count() <= SHOWN_TEXT {
            return line.to_owned();
        }

        format!("{}…", line.chars().take(SHOWN_TEXT).collect::<String>())
    }

    fn children(&mut self, node: Node, owner: usize) {
        for child in node.named_children() {
            self.walk(child, owner);
        }
    }

    fn walk(&mut self, node: Node, owner: usize) {
        match node.kind() {
            "function_declaration" => self.declaration(node),
            "class_declaration" => self.class(node, owner),
            "function_definition" | "lambda_expression" => {
                self.meaning(node);
            }
            "assignment_statement" => self.assignment(node, owner),
            "compound_assignment_statement" => self.compound_assignment(node, owner),
            "return_statement" => {
                self.returned(node, owner);
                self.is_guarded = true;
            }
            "if_statement" | "elseif_statement" | "ternary_expression" => {
                self.choice(node, "condition", owner);
            }
            "match_statement" | "match_expression" => self.choice(node, "value", owner),
            "list_expression" => self.choice(node, "clause", owner),
            "binary_expression" if is_choice(node) => self.choice(node, "left", owner),
            "function_call" => self.call(node, owner),
            "type" | "string" | "comment" | "record_declaration" | "type_statement" => {}
            _ => self.children(node, owner),
        }
    }

    fn choice(&mut self, node: Node, first: &str, owner: usize) {
        let was_guarded = self.is_guarded;
        let mut returns = false;

        if let Some(first) = node.child_by_field_name(first) {
            self.walk(first, owner);
        }

        for (index, child) in node.named_children().into_iter().enumerate() {
            if index > 0 {
                self.is_guarded = true;
                self.walk(child, owner);
                returns |= has_return(child);
            }
        }

        self.is_guarded = was_guarded || returns;
    }

    fn hold(&mut self, slot: Option<Slot>, meaning: Meaning) {
        if let Some(slot) = slot {
            self.unit
                .held
                .entry(slot.root)
                .or_default()
                .entry(slot.path)
                .or_default()
                .push(meaning);
        }
    }

    fn function(&mut self, node: Node, name: Option<String>, takes_self: bool) -> usize {
        if let Some(&id) = self.known.get(&node.start_byte()) {
            let known = &mut self.unit.functions[id].name;
            *known = known.take().or(name);
            return id;
        }

        let id = self.unit.functions.len();
        self.known.insert(node.start_byte(), id);
        let place = node.child_by_field_name("parameters").map(Span::of);
        let parameters: Vec<usize> = self
            .analysis
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| {
                symbol.kind == SymbolKind::Parameter
                    && place.is_some_and(|place| place.contains(symbol.definition.start))
            })
            .map(|(index, _)| index)
            .collect();

        for (index, symbol) in parameters.iter().enumerate() {
            self.unit
                .parameters
                .insert(*symbol, (id, index + usize::from(takes_self)));
        }

        self.unit.functions.push(Body {
            name,
            line: line_at(self.source, node.start_byte()),
            parameters,
            takes_self,
            ..Body::default()
        });

        if let Some(keyword) = node
            .children()
            .find(|child| matches!(child.kind(), "fn" | "function" | "|"))
        {
            self.spot(keyword, &Meaning::Function(id));
        }

        let was_guarded = std::mem::take(&mut self.is_guarded);

        if let Some(body) = node.child_by_field_name("body") {
            if node.kind() == "lambda_expression" {
                self.walk(body, id);
                let meaning = self.meaning(body);
                self.unit.functions[id].returns.push(meaning);
            } else {
                self.children(body, id);
            }
        }

        self.is_guarded = was_guarded;
        id
    }

    fn spot(&mut self, node: Node, meaning: &Meaning) {
        self.unit.spots.push((Span::of(node), meaning.clone()));
    }

    fn declaration(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };

        let place = self.meaning(name);
        let takes_self = name.kind() == "method_index_expression";

        let table = match &place {
            Meaning::Field(table, _) => Some((**table).clone()),
            _ => None,
        };

        let slot = Slot::of(&place);

        if let Some(table) = table {
            self.selves.push(table);
            let id = self.function(node, Some(self.shown(name)), takes_self);
            self.selves.pop();
            self.hold(slot, Meaning::Function(id));
        } else {
            let id = self.function(node, Some(self.shown(name)), takes_self);
            self.hold(slot, Meaning::Function(id));
        }
    }

    fn class(&mut self, node: Node, owner: usize) {
        let Some(place) = node
            .child_by_field_name("name")
            .map(|name| self.meaning(name))
        else {
            return;
        };

        for member in node.children_by_field_name("member") {
            let Some(name) = member.child_by_field_name("name") else {
                continue;
            };

            let slot = Slot::of(&place).map(|slot| slot.field(self.text(name)));

            if member.kind() == "method_declaration" {
                self.selves.push(place.clone());
                let id = self.function(member, Some(self.shown(name)), true);
                self.selves.pop();
                self.hold(slot, Meaning::Function(id));
            } else if let Some(value) = member.child_by_field_name("value") {
                let meaning = self.value(value, owner);
                self.hold(slot, meaning);
            }
        }
    }

    fn value(&mut self, node: Node, owner: usize) -> Meaning {
        self.walk(node, owner);
        self.meaning(node)
    }

    fn assignment(&mut self, node: Node, owner: usize) {
        let list = |kind: &str| {
            node.named_children()
                .into_iter()
                .find(|child| child.kind() == kind)
        };

        let targets = list("variable_list")
            .map(|list| list.children_by_field_name("name"))
            .unwrap_or_default();
        let values = list("expression_list")
            .map(|list| list.children_by_field_name("value"))
            .unwrap_or_default();
        let mut meanings: Vec<Meaning> = Vec::new();

        for (index, value) in values.iter().enumerate() {
            let named = targets.get(index).map(|target| self.shown(*target));
            meanings.push(self.named_value(*value, owner, named));
        }

        for (index, target) in targets.into_iter().enumerate() {
            let meaning = meanings.get(index).cloned().unwrap_or_else(|| {
                match values.last().map(|value| value.kind()) {
                    Some("function_call") => match meanings.last() {
                        Some(Meaning::Returned(callee)) => Meaning::Returned(callee.clone()),
                        _ => Meaning::Unknown(self.shown(target)),
                    },
                    Some("vararg_expression") => Meaning::Unknown(self.shown(target)),
                    _ => Meaning::Plain,
                }
            });
            self.assign(target, meaning, owner);
        }
    }

    fn named_value(&mut self, value: Node, owner: usize, name: Option<String>) -> Meaning {
        if is_function(value) {
            return Meaning::Function(self.function(value, name, false));
        }

        self.value(value, owner)
    }

    fn assign(&mut self, target: Node, meaning: Meaning, owner: usize) {
        if !matches!(
            target.kind(),
            "bracket_index_expression" | "append_expression"
        ) {
            if let Some(table) = target.child_by_field_name("table") {
                self.walk(table, owner);
            }

            let place = self.meaning(target);
            self.hold(Slot::of(&place), meaning);
            return;
        }

        self.children(target, owner);

        if let Some(table) = target.child_by_field_name("table") {
            let place = self.meaning(table);
            self.hold(Slot::of(&place).map(Slot::any_field), meaning);
        }
    }

    fn compound_assignment(&mut self, node: Node, owner: usize) {
        let (Some(target), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };

        let was_guarded = self.is_guarded;
        let is_default = node.children().any(|child| child.kind() == "??=");
        self.is_guarded |= is_default;
        let meaning = self.value(value, owner);
        self.is_guarded = was_guarded;

        if is_default {
            self.assign(target, meaning, owner);
        } else {
            self.children(target, owner);
        }
    }

    fn returned(&mut self, node: Node, owner: usize) {
        for list in node.named_children() {
            for value in list.named_children() {
                let meaning = self.value(value, owner);
                self.unit.functions[owner].returns.push(meaning);
            }
        }
    }

    fn call(&mut self, node: Node, owner: usize) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };

        if let Some(table) = name.child_by_field_name("table") {
            self.walk(table, owner);
        } else {
            self.walk(name, owner);
        }

        let callee = self.meaning(name);
        let mut arguments: Vec<Given> = Vec::new();

        for argument in node
            .child_by_field_name("arguments")
            .map(|arguments| arguments.named_children())
            .unwrap_or_default()
        {
            if argument.kind() != "comment" {
                arguments.push(Given {
                    meaning: self.value(argument, owner),
                    text: self.shown(argument),
                });
            }
        }

        let method = name
            .child_by_field_name("method")
            .map(|method| self.text(method).to_owned());

        if method.is_some()
            && let Some(table) = name.child_by_field_name("table")
        {
            arguments.insert(
                0,
                Given {
                    meaning: self.meaning(table),
                    text: self.shown(table),
                },
            );
        }

        let call = Call {
            callee,
            method,
            arguments,
            text: self.shown(name),
            line: line_at(self.source, name.start_byte()),
            is_guarded: self.is_guarded,
        };

        self.unit.functions[owner].calls.push(call);
    }

    fn table(&mut self, node: Node) -> Meaning {
        let mut fields = Vec::new();

        for field in node.named_children() {
            let Some(value) = field.child_by_field_name("value") else {
                continue;
            };

            let name = field
                .child_by_field_name("name")
                .filter(|_| field.child(0).is_some_and(|first| first.kind() != "["))
                .map(|name| self.text(name).to_owned());

            let meaning = if is_function(value) {
                Meaning::Function(self.function(value, name.clone(), false))
            } else {
                self.meaning(value)
            };

            fields.push((name.unwrap_or_else(|| ANY_FIELD.to_owned()), meaning));
        }

        Meaning::Table(Rc::new(fields))
    }

    fn name(&mut self, node: Node) -> Meaning {
        let text = self.text(node);

        if text == "self"
            && let Some(table) = self.selves.last()
        {
            return table.clone();
        }

        self.symbols.get(&node.start_byte()).map_or_else(
            || Meaning::Global(text.to_owned()),
            |id| Meaning::Symbol(*id),
        )
    }

    fn call_result(&mut self, node: Node) -> Meaning {
        let Some(name) = node.child_by_field_name("name") else {
            return Meaning::Unknown(self.shown(node));
        };

        let first = node
            .child_by_field_name("arguments")
            .and_then(|arguments| arguments.named_children().first().copied());
        let path = self.text(name);

        if path == "require"
            && let Some(content) = first.and_then(|first| first.child_by_field_name("content"))
        {
            let module = self.text(content).to_owned();
            self.unit.modules.push(module.clone());
            return Meaning::Module(module);
        }

        if PASSES_ON.contains(&path)
            && let Some(first) = first
        {
            return self.meaning(first);
        }

        Meaning::Returned(Box::new(self.meaning(name)))
    }

    fn meaning(&mut self, node: Node) -> Meaning {
        let either = |reader: &mut Self, names: [&str; 2]| {
            Meaning::OneOf(
                names
                    .into_iter()
                    .filter_map(|name| node.child_by_field_name(name))
                    .map(|side| reader.meaning(side))
                    .collect(),
            )
        };

        match node.kind() {
            "identifier" => {
                let meaning = self.name(node);
                self.spot(node, &meaning);
                meaning
            }
            "dot_index_expression" | "safe_index_expression" | "method_index_expression" => {
                let field = node
                    .child_by_field_name("field")
                    .or_else(|| node.child_by_field_name("method"));

                let (Some(table), Some(field)) = (node.child_by_field_name("table"), field) else {
                    return Meaning::Unknown(self.shown(node));
                };

                let meaning =
                    Meaning::Field(Box::new(self.meaning(table)), self.text(field).to_owned());
                self.spot(field, &meaning);
                meaning
            }
            "function_definition" | "lambda_expression" => {
                Meaning::Function(self.function(node, None, false))
            }
            "table_constructor" => self.table(node),
            "parenthesized_expression" => node
                .named_children()
                .first()
                .map_or(Meaning::Plain, |inner| self.meaning(*inner)),
            "function_call" => self.call_result(node),
            "ternary_expression" => either(self, ["consequence", "alternative"]),
            "binary_expression" if is_choice(node) => either(self, ["left", "right"]),
            "bracket_index_expression"
            | "list_expression"
            | "vararg_expression"
            | "try_expression"
            | "new_expression" => Meaning::Unknown(self.shown(node)),
            _ => Meaning::Plain,
        }
    }
}
