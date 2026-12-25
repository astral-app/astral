use std::collections::BTreeMap;

use crate::language::TYPE_NAMES;
use crate::syntax::concrete::Node;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub(crate) fn of(node: Node) -> Self {
        Self {
            start: node.start_byte(),
            end: node.end_byte(),
        }
    }

    pub fn contains(self, offset: usize) -> bool {
        self.start <= offset && offset <= self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolKind {
    Local,
    Parameter,
    Function,
    /// A name that a `case` takes from the field of the same name.
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Unknown,
    Literal(&'static str),
    Function(Vec<String>),
    Module(String),
    Call(String),
    Symbol(usize),
}

#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub definition: Span,
    pub value: Value,
    pub hint: Option<String>,
    pub parameter_hints: Vec<Option<String>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reference {
    pub symbol: usize,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FieldUse {
    pub table: Option<usize>,
    pub field: String,
    pub span: Span,
    pub assigns: bool,
}

#[derive(Clone, Debug)]
pub struct Argument {
    pub span: Span,
    pub text: String,
    pub string: Option<(String, Span)>,
    pub value: Value,
    /// The parameter that `name = value` is for.
    pub name: Option<(Span, String)>,
}

/// A name written once that stands for a field and for a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shorthand {
    /// `{ title= }`, with everything up to its `=`.
    Field(Span),
    /// `local { title } = message`.
    Binding,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub path: String,
    /// The last name of the path.
    pub name: Option<Span>,
    pub symbol: Option<usize>,
    pub table: Option<usize>,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineKind {
    Function,
    Method,
    Variable,
}

#[derive(Clone, Debug)]
pub struct OutlineItem {
    pub name: String,
    pub kind: OutlineKind,
    pub span: Span,
    pub selection: Span,
    pub children: Vec<OutlineItem>,
}

#[derive(Default, Debug)]
pub struct Analysis {
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,
    pub fields: Vec<FieldUse>,
    pub calls: Vec<Call>,
    pub shorthands: Vec<(Span, Shorthand)>,
    /// Where the parameters of a function stand, and the symbol the function has.
    pub parameter_lists: Vec<(Span, usize)>,
    pub exported: Option<usize>,
    /// What the file gives to others with `export`, by its name.
    pub exports: BTreeMap<String, usize>,
    pub outline: Vec<OutlineItem>,
}

impl Analysis {
    pub fn symbol_at(&self, offset: usize) -> Option<usize> {
        self.symbols
            .iter()
            .position(|symbol| symbol.definition.contains(offset))
            .or_else(|| {
                self.references
                    .iter()
                    .find(|reference| reference.span.contains(offset))
                    .map(|reference| reference.symbol)
            })
    }

    /// The names of `f(name = 1)` in the calls of a function, each with the parameter it is for.
    pub fn named_arguments(&self) -> impl Iterator<Item = (Span, usize)> + '_ {
        self.calls.iter().flat_map(move |call| {
            call.arguments.iter().filter_map(move |argument| {
                let (list, _) = self
                    .parameter_lists
                    .iter()
                    .find(|(_, function)| Some(*function) == call.symbol)?;
                let (name, text) = argument.name.as_ref()?;
                let parameter = self.symbols.iter().position(|symbol| {
                    symbol.kind == SymbolKind::Parameter
                        && symbol.name == *text
                        && list.contains(symbol.definition.start)
                })?;

                Some((*name, parameter))
            })
        })
    }

    pub fn shorthand_at(&self, span: Span) -> Option<Shorthand> {
        self.shorthands
            .iter()
            .find(|(name, _)| *name == span)
            .map(|(_, shorthand)| *shorthand)
    }

    pub fn field_at(&self, offset: usize) -> Option<&FieldUse> {
        self.fields.iter().find(|field| field.span.contains(offset))
    }

    pub fn occurrences(&self, symbol: usize) -> Vec<Span> {
        std::iter::once(self.symbols[symbol].definition)
            .chain(
                self.references
                    .iter()
                    .filter(|reference| reference.symbol == symbol)
                    .map(|reference| reference.span),
            )
            .collect()
    }

    pub fn module_of(&self, symbol: usize) -> Option<&str> {
        match &self.resolved(symbol)?.value {
            Value::Module(module) => Some(module),
            _ => None,
        }
    }

    pub fn call_path_of(&self, symbol: usize) -> Option<&str> {
        match &self.resolved(symbol)?.value {
            Value::Call(path) => Some(path),
            _ => None,
        }
    }

    pub fn alias_of(&self, symbol: usize) -> Option<&str> {
        match &self.symbols.get(symbol)?.value {
            Value::Call(path) if path.starts_with("astral.") && !path.ends_with(')') => Some(path),
            _ => None,
        }
    }

    fn resolved(&self, mut symbol: usize) -> Option<&Symbol> {
        for _ in 0..self.symbols.len() {
            match &self.symbols.get(symbol)?.value {
                Value::Symbol(next) => symbol = *next,
                _ => return self.symbols.get(symbol),
            }
        }

        None
    }

    pub fn call_target(&self, call: &Call) -> String {
        call.symbol
            .and_then(|symbol| self.alias_of(symbol))
            .map_or_else(|| call.path.clone(), str::to_owned)
    }
}

struct Walker<'s> {
    source: &'s str,
    scopes: Vec<Vec<(String, usize)>>,
    analysis: Analysis,
    assigning: bool,
}

pub fn analyse(source: &str) -> Analysis {
    let tree = crate::syntax::concrete::parse(source);

    let mut walker = Walker {
        source,
        scopes: Vec::new(),
        analysis: Analysis::default(),
        assigning: false,
    };

    let root = tree.root_node();

    walker.scopes.push(Vec::new());
    walker.children(root);
    walker.analysis.outline = outline_of(source, root, &walker.analysis);
    walker.analysis
}

fn named_children(node: Node) -> Vec<Node> {
    node.named_children()
}

fn field_children<'t>(node: Node<'t>, field: &str) -> Vec<Node<'t>> {
    node.children_by_field_name(field)
}

fn is_local(node: Node) -> bool {
    node.child(0).is_some_and(|first| first.kind() == "local")
        || node
            .parent()
            .is_some_and(|outer| outer.kind() == "export_statement")
}

/// The names that a statement behind `export` declares.
fn exported_names(statement: Node) -> Vec<Node> {
    let Some(declaration) = named_children(statement).into_iter().next() else {
        return Vec::new();
    };

    if let Some(name) = declaration.child_by_field_name("name") {
        return vec![name];
    }

    let lists = |node: Node<'_>| node.kind() == "variable_list";

    named_children(declaration)
        .into_iter()
        .flat_map(|child| {
            if lists(child) {
                vec![child]
            } else {
                named_children(child)
                    .into_iter()
                    .filter(|child| lists(*child))
                    .collect()
            }
        })
        .flat_map(|list| field_children(list, "name"))
        .collect()
}

impl<'s> Walker<'s> {
    fn text(&self, node: Node) -> &'s str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn children(&mut self, node: Node) {
        for child in named_children(node) {
            self.walk(child);
        }
    }

    fn scoped(&mut self, work: impl FnOnce(&mut Self)) {
        self.scopes.push(Vec::new());
        work(self);
        self.scopes.pop();
    }

    fn declare(&mut self, node: Node, kind: SymbolKind, value: Value) -> usize {
        let name = self.text(node).to_owned();
        let id = self.analysis.symbols.len();
        self.analysis.symbols.push(Symbol {
            name: name.clone(),
            kind,
            definition: Span::of(node),
            value,
            hint: None,
            parameter_hints: Vec::new(),
        });

        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name, id));
        }

        id
    }

    fn lookup(&self, name: &str) -> Option<usize> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.iter().rev().find(|(known, _)| known == name))
            .map(|(_, id)| *id)
    }

    fn reference(&mut self, node: Node) -> Option<usize> {
        let symbol = self.lookup(self.text(node))?;
        self.analysis.references.push(Reference {
            symbol,
            span: Span::of(node),
        });
        Some(symbol)
    }

    fn walk(&mut self, node: Node) {
        match node.kind() {
            "block" => self.scoped(|walker| walker.children(node)),
            "variable_declaration" => self.local_declaration(node),
            "destructuring_declaration" => self.destructuring(node),
            "function_declaration" => self.function_declaration(node),
            "function_definition" | "method_declaration" => self.function_body(node),
            "lambda_expression" => self.lambda(node),
            "for_statement" => self.looped(node, &["body"]),
            "dot_index_expression" | "safe_index_expression" => self.index(node, "field"),
            "method_index_expression" => self.index(node, "method"),
            "field" => self.table_field(node),
            "named_argument" => self.value_field(node),
            "assignment_statement" => self.assignment(node),
            "function_call" => self.call(node),
            "match_arm" => self.match_arm(node),
            "list_expression" => self.looped(node, &["condition", "value"]),
            "return_statement" => self.return_statement(node),
            "identifier" => {
                self.reference(node);
            }
            "class_declaration" | "enum_declaration" | "record_declaration" | "type_statement" => {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .filter(|name| name.kind() == "identifier")
                {
                    self.declare(name, SymbolKind::Local, Value::Literal("table"));
                }

                if matches!(node.kind(), "record_declaration" | "type_statement") {
                    self.types_in(node);
                }
            }
            "define_statement" => {
                self.value_field(node);

                if let Some(name) = node.child_by_field_name("name") {
                    self.declare(name, SymbolKind::Local, Value::Unknown);
                }
            }
            "named_condition" => {
                self.value_field(node);

                for name in node
                    .child_by_field_name("names")
                    .map(|names| field_children(names, "name"))
                    .unwrap_or_default()
                {
                    self.declare(name, SymbolKind::Local, Value::Unknown);
                }
            }
            "type" => self.type_names(node),
            "export_statement" => self.export(node),
            "string" | "declare_statement" | "class_expression" | "goto_statement"
            | "label_statement" | "comment" => {}
            _ => self.children(node),
        }
    }

    fn export(&mut self, node: Node) {
        self.children(node);

        for name in exported_names(node) {
            if let Some(symbol) = self.lookup(self.text(name)) {
                self.analysis
                    .exports
                    .insert(self.text(name).to_owned(), symbol);
            }
        }
    }

    /// Reads the types that stand in a declaration or a list of parameters.
    fn types_in(&mut self, node: Node) {
        for child in named_children(node) {
            match child.kind() {
                "type" => self.type_names(child),
                "parameter" | "record_field" | "shape_field" => self.types_in(child),
                _ => {}
            }
        }
    }

    /// The records and types that a type names: `User`, or `users.User` of another file.
    fn type_names(&mut self, node: Node) {
        self.types_in(node);
        let names: Vec<Node> = node
            .children()
            .filter(|child| matches!(child.kind(), "identifier" | "."))
            .collect();

        for (index, name) in names.iter().enumerate() {
            let is_first = index == 0 || names[index - 1].kind() != ".";

            if name.kind() != "identifier" || !is_first || TYPE_NAMES.contains(&self.text(*name)) {
                continue;
            }

            let table = self.reference(*name);

            if let [_, dot, field, ..] = &names[index..]
                && dot.kind() == "."
            {
                self.analysis.fields.push(FieldUse {
                    table,
                    field: self.text(*field).to_owned(),
                    span: Span::of(*field),
                    assigns: false,
                });
            }
        }
    }

    fn value_field(&mut self, node: Node) {
        if let Some(value) = node.child_by_field_name("value") {
            self.walk(value);
        }
    }

    fn value_of(&self, node: Node) -> Value {
        match node.kind() {
            "number" => Value::Literal(
                if self.text(node).contains(['.', 'e', 'E']) && !self.text(node).starts_with("0x") {
                    "number"
                } else {
                    "integer"
                },
            ),
            "string" | "interpolated_string" => Value::Literal("string"),
            "true" | "false" => Value::Literal("boolean"),
            "nil" => Value::Literal("nil"),
            "table_constructor" => Value::Literal("table"),
            "function_definition" | "lambda_expression" => Value::Function(self.parameters(node)),
            "identifier" => self
                .lookup(self.text(node))
                .map_or(Value::Unknown, Value::Symbol),
            "dot_index_expression" => match dotted(self.source, node) {
                Some(path) if path.starts_with("astral.") => Value::Call(path),
                _ => Value::Unknown,
            },
            "function_call" => self.call_value(node),
            "parenthesized_expression" => named_children(node)
                .first()
                .map_or(Value::Unknown, |inner| self.value_of(*inner)),
            _ => Value::Unknown,
        }
    }

    fn call_value(&self, node: Node) -> Value {
        let Some(name) = node.child_by_field_name("name") else {
            return Value::Unknown;
        };

        let path = dotted(self.source, name).unwrap_or_default();

        if path == "require" {
            return first_string(self.source, node)
                .map_or(Value::Unknown, |(module, _)| Value::Module(module));
        }

        if path.is_empty() {
            return Value::Unknown;
        }

        let target = if name.kind() == "identifier" {
            self.lookup(&path)
                .and_then(|symbol| self.analysis.alias_of(symbol).map(str::to_owned))
                .unwrap_or(path)
        } else {
            path
        };

        Value::Call(format!("{target}()"))
    }

    fn parameters(&self, node: Node) -> Vec<String> {
        if node.kind() == "lambda_expression" {
            return lambda_parameters(node)
                .into_iter()
                .map(|name| self.text(name).to_owned())
                .collect();
        }

        node.child_by_field_name("parameters")
            .map(|parameters| {
                named_children(parameters)
                    .into_iter()
                    .filter_map(|parameter| match parameter.kind() {
                        "parameter" => parameter
                            .child_by_field_name("name")
                            .map(|name| self.text(name).to_owned()),
                        "vararg_expression" => Some("...".to_owned()),
                        "identifier" => Some(self.text(parameter).to_owned()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn name_hints(&self, list: Node) -> Vec<Option<String>> {
        let mut hints: Vec<Option<String>> = Vec::new();

        for child in named_children(list) {
            match child.kind() {
                "type" => {
                    if let Some(last) = hints.last_mut() {
                        *last = Some(self.text(child).to_owned());
                    }
                }
                "identifier" => hints.push(None),
                _ => {}
            }
        }

        hints
    }

    fn parameter_hints(&self, node: Node) -> Vec<Option<String>> {
        node.child_by_field_name("parameters")
            .map(|parameters| {
                named_children(parameters)
                    .into_iter()
                    .filter(|parameter| {
                        matches!(
                            parameter.kind(),
                            "parameter" | "identifier" | "vararg_expression"
                        )
                    })
                    .map(|parameter| {
                        parameter
                            .child_by_field_name("type")
                            .map(|hint| self.text(hint).to_owned())
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn local_declaration(&mut self, node: Node) {
        let children = named_children(node);
        let assignment = children
            .iter()
            .find(|child| child.kind() == "assignment_statement");
        let list = assignment
            .and_then(|assignment| {
                named_children(*assignment)
                    .into_iter()
                    .find(|child| child.kind() == "variable_list")
            })
            .or_else(|| {
                children
                    .iter()
                    .copied()
                    .find(|child| child.kind() == "variable_list")
            });
        let values: Vec<Node> = assignment
            .and_then(|assignment| {
                named_children(*assignment)
                    .into_iter()
                    .find(|child| child.kind() == "expression_list")
            })
            .map(|list| field_children(list, "value"))
            .unwrap_or_default();

        for value in &values {
            self.walk(*value);
        }

        let Some(list) = list else {
            return;
        };

        let hints = self.name_hints(list);
        self.types_in(list);

        for (index, name) in field_children(list, "name").into_iter().enumerate() {
            let value = values
                .get(index)
                .map_or(Value::Unknown, |value| self.value_of(*value));
            let symbol = self.declare(name, SymbolKind::Local, value);
            self.analysis.symbols[symbol].hint = hints.get(index).cloned().flatten();

            if let Some(table) = values
                .get(index)
                .filter(|value| value.kind() == "table_constructor")
            {
                self.constructor_fields(*table, symbol);
            }

            if let Some(function) = values.get(index) {
                self.parameter_list(*function, symbol);
            }
        }

        if let Some(body) = node
            .child_by_field_name("guard")
            .and_then(|guard| guard.child_by_field_name("body"))
        {
            self.walk(body);
        }
    }

    fn parameter_list(&mut self, function: Node, symbol: usize) {
        if let Some(list) = function.child_by_field_name("parameters") {
            self.analysis.parameter_lists.push((Span::of(list), symbol));
        }
    }

    fn destructuring(&mut self, node: Node) {
        let value = node.child_by_field_name("value");

        if let Some(value) = value {
            self.walk(value);
        }

        let table = value
            .filter(|value| value.kind() == "identifier")
            .and_then(|value| self.lookup(self.text(value)));

        self.destructured_fields(node, table);
    }

    /// Declares a parameter, and the names its table is unpacked into.
    fn declare_parameter(&mut self, name: Node) -> usize {
        let symbol = self.declare(name, SymbolKind::Parameter, Value::Unknown);

        if name.kind() == "destructured_parameter" {
            if let Some(scope) = self.scopes.last_mut() {
                scope.pop();
            }

            self.destructured_fields(name, Some(symbol));
        }

        symbol
    }

    fn destructured_fields(&mut self, node: Node, table: Option<usize>) {
        for field in field_children(node, "field") {
            let name = field.child_by_field_name("name");
            let key = field.child_by_field_name("key");

            if let Some(key) = key.filter(|key| key.kind() == "identifier") {
                self.analysis.fields.push(FieldUse {
                    table,
                    field: self.text(key).to_owned(),
                    span: Span::of(key),
                    assigns: false,
                });
            }

            let Some(name) = name else {
                continue;
            };

            if key.is_some_and(|key| Span::of(key) == Span::of(name)) {
                self.analysis
                    .shorthands
                    .push((Span::of(name), Shorthand::Binding));
            }

            self.declare(name, SymbolKind::Local, Value::Unknown);
        }
    }

    fn constructor_fields(&mut self, table: Node, symbol: usize) {
        for field in named_children(table)
            .into_iter()
            .filter(|child| child.kind() == "field")
        {
            if let Some(name) = field
                .child_by_field_name("name")
                .filter(|name| name.kind() == "identifier")
            {
                self.analysis.fields.push(FieldUse {
                    table: Some(symbol),
                    field: self.text(name).to_owned(),
                    span: Span::of(name),
                    assigns: true,
                });
            }
        }
    }

    fn function_declaration(&mut self, node: Node) {
        let parameters = self.parameters(node);

        if let Some(name) = node.child_by_field_name("name") {
            match name.kind() {
                "identifier" if is_local(node) => {
                    let symbol =
                        self.declare(name, SymbolKind::Function, Value::Function(parameters));
                    self.analysis.symbols[symbol].parameter_hints = self.parameter_hints(node);
                    self.parameter_list(node, symbol);
                }
                "identifier" => {
                    self.reference(name);
                }
                _ => {
                    self.assigning = true;
                    self.walk(name);
                    self.assigning = false;
                }
            }
        }

        self.function_body(node);
    }

    fn function_body(&mut self, node: Node) {
        self.scoped(|walker| {
            walker.types_in(node);

            if let Some(parameters) = node.child_by_field_name("parameters") {
                walker.types_in(parameters);

                for parameter in named_children(parameters) {
                    match parameter.kind() {
                        "parameter" => {
                            if let Some(default) = parameter.child_by_field_name("default") {
                                walker.walk(default);
                            }

                            if let Some(name) = parameter.child_by_field_name("name") {
                                let symbol = walker.declare_parameter(name);
                                walker.analysis.symbols[symbol].hint = parameter
                                    .child_by_field_name("type")
                                    .map(|hint| walker.text(hint).to_owned());
                            }
                        }
                        "identifier" => {
                            walker.declare(parameter, SymbolKind::Parameter, Value::Unknown);
                        }
                        _ => {}
                    }
                }
            }

            if let Some(body) = node.child_by_field_name("body") {
                walker.walk(body);
            }
        });
    }

    fn lambda(&mut self, node: Node) {
        self.scoped(|walker| {
            walker.lambda_names(node);

            if let Some(body) = node.child_by_field_name("body") {
                walker.walk(body);
            }
        });
    }

    fn lambda_names(&mut self, node: Node) {
        let mut last = None;

        for child in node
            .child_by_field_name("parameters")
            .map(named_children)
            .unwrap_or_default()
        {
            match child.field_name() {
                Some("name") => {
                    last = Some(self.declare_parameter(child));
                }
                Some("type") => {
                    self.type_names(child);

                    if let Some(symbol) = last {
                        self.analysis.symbols[symbol].hint = Some(self.text(child).to_owned());
                    }
                }
                Some("default") => self.walk(child),
                _ => {}
            }
        }
    }

    /// A loop whose names count in the fields `parts`.
    fn looped(&mut self, node: Node, parts: &[&str]) {
        let clause = node.child_by_field_name("clause");
        let mut names = Vec::new();

        if let Some(clause) = clause {
            match clause.kind() {
                "for_generic_clause" => {
                    for child in named_children(clause) {
                        match child.kind() {
                            "variable_list" => names.extend(field_children(child, "name")),
                            _ => self.walk(child),
                        }
                    }
                }
                "for_numeric_clause" => {
                    for field in ["start", "end", "step"] {
                        if let Some(value) = clause.child_by_field_name(field) {
                            self.walk(value);
                        }
                    }

                    names.extend(clause.child_by_field_name("name"));
                }
                _ => {
                    let table = clause.child_by_field_name("table");

                    if let Some(table) = table {
                        self.walk(table);
                    }

                    names.extend(
                        named_children(clause)
                            .into_iter()
                            .filter(|child| child.kind() == "variable_list")
                            .flat_map(|list| field_children(list, "name")),
                    );
                }
            }
        }

        self.scoped(|walker| {
            for name in names {
                walker.declare(name, SymbolKind::Local, Value::Unknown);
            }

            for part in parts {
                if let Some(part) = node.child_by_field_name(part) {
                    walker.walk(part);
                }
            }
        });
    }

    fn match_arm(&mut self, node: Node) {
        self.scoped(|walker| {
            for pattern in field_children(node, "pattern") {
                walker.pattern(pattern);
            }

            for part in ["condition", "body"] {
                if let Some(part) = node.child_by_field_name(part) {
                    walker.walk(part);
                }
            }
        });
    }

    fn pattern(&mut self, node: Node) {
        if node.kind() != "table_pattern" {
            self.walk(node);
            return;
        }

        for field in field_children(node, "field") {
            if let Some(value) = field.child_by_field_name("value") {
                self.pattern(value);
                continue;
            }

            if let Some(record) = field.child_by_field_name("record") {
                self.reference(record);
            }

            if let Some(name) = field.child_by_field_name("name") {
                self.bind(name);
            }
        }
    }

    fn bind(&mut self, name: Node) {
        let text = self.text(name);
        let is_bound = self
            .scopes
            .last()
            .is_some_and(|scope| scope.iter().any(|(known, _)| known == text));

        if is_bound {
            self.reference(name);
        } else {
            self.declare(name, SymbolKind::Field, Value::Unknown);
        }
    }

    fn index(&mut self, node: Node, field_name: &str) {
        let assigns = std::mem::take(&mut self.assigning);
        let table = node.child_by_field_name("table");
        let symbol = table.and_then(|table| {
            if table.kind() == "identifier" {
                self.reference(table)
            } else {
                self.walk(table);
                None
            }
        });

        if let Some(field) = node.child_by_field_name(field_name) {
            self.analysis.fields.push(FieldUse {
                table: symbol,
                field: self.text(field).to_owned(),
                span: Span::of(field),
                assigns,
            });
        }
    }

    fn table_field(&mut self, node: Node) {
        let name = node.child_by_field_name("name");
        let value = node.child_by_field_name("value");

        if let (Some(name), Some(value)) = (name, value)
            && Span::of(name) == Span::of(value)
        {
            self.analysis
                .shorthands
                .push((Span::of(name), Shorthand::Field(Span::of(node))));
        }

        for child in named_children(node) {
            if Some(child) == name && child.kind() == "identifier" {
                continue;
            }

            self.walk(child);
        }
    }

    fn assignment(&mut self, node: Node) {
        let children = named_children(node);

        for child in children
            .iter()
            .filter(|child| child.kind() != "variable_list")
        {
            self.walk(*child);
        }

        for list in children
            .iter()
            .filter(|child| child.kind() == "variable_list")
        {
            for target in field_children(*list, "name") {
                self.assigning = true;
                self.walk(target);
                self.assigning = false;
            }
        }
    }

    fn call(&mut self, node: Node) {
        let name = node.child_by_field_name("name");
        let path = name
            .and_then(|name| dotted(self.source, name))
            .unwrap_or_default();
        let symbol = name
            .filter(|name| name.kind() == "identifier")
            .and_then(|name| self.lookup(self.text(name)));
        let table = name
            .filter(|name| {
                matches!(
                    name.kind(),
                    "dot_index_expression" | "method_index_expression"
                )
            })
            .and_then(|name| name.child_by_field_name("table"))
            .filter(|table| table.kind() == "identifier")
            .and_then(|table| self.lookup(self.text(table)));
        let arguments = node
            .child_by_field_name("arguments")
            .map(|arguments| {
                named_children(arguments)
                    .into_iter()
                    .filter(|argument| argument.kind() != "comment")
                    .map(|argument| self.argument(argument))
                    .collect()
            })
            .unwrap_or_default();

        let last_name = name.and_then(|name| match name.kind() {
            "identifier" => Some(name),
            _ => name
                .child_by_field_name("field")
                .or_else(|| name.child_by_field_name("method")),
        });

        self.analysis.calls.push(Call {
            path,
            name: last_name.map(Span::of),
            symbol,
            table,
            arguments,
        });
        self.children(node);
    }

    fn argument(&self, node: Node) -> Argument {
        let name = node
            .child_by_field_name("name")
            .filter(|_| node.kind() == "named_argument");
        let value = node
            .child_by_field_name("value")
            .filter(|_| name.is_some())
            .unwrap_or(node);

        Argument {
            span: Span::of(node),
            text: self.text(value).to_owned(),
            string: string_content(self.source, value),
            value: self.value_of(value),
            name: name.map(|name| (Span::of(name), self.text(name).to_owned())),
        }
    }

    fn return_statement(&mut self, node: Node) {
        self.children(node);

        if self.scopes.len() != 1 {
            return;
        }

        let values: Vec<Node> = named_children(node)
            .into_iter()
            .flat_map(named_children)
            .collect();

        if let [value] = values.as_slice()
            && value.kind() == "identifier"
        {
            self.analysis.exported = self.lookup(self.text(*value));
        }
    }
}

fn lambda_parameters(node: Node) -> Vec<Node> {
    node.child_by_field_name("parameters")
        .map(|parameters| parameters.children_by_field_name("name"))
        .unwrap_or_default()
}

pub fn dotted(source: &str, node: Node) -> Option<String> {
    match node.kind() {
        "identifier" => Some(source[node.start_byte()..node.end_byte()].to_owned()),
        "dot_index_expression" => {
            let table = dotted(source, node.child_by_field_name("table")?)?;
            let field = node.child_by_field_name("field")?;
            Some(format!(
                "{table}.{}",
                &source[field.start_byte()..field.end_byte()]
            ))
        }
        "method_index_expression" => {
            let table = dotted(source, node.child_by_field_name("table")?)?;
            let method = node.child_by_field_name("method")?;
            Some(format!(
                "{table}:{}",
                &source[method.start_byte()..method.end_byte()]
            ))
        }
        _ => None,
    }
}

fn string_content(source: &str, node: Node) -> Option<(String, Span)> {
    if node.kind() != "string" {
        return None;
    }

    let content = node.child_by_field_name("content")?;
    Some((
        source[content.start_byte()..content.end_byte()].to_owned(),
        Span::of(content),
    ))
}

fn first_string(source: &str, call: Node) -> Option<(String, Span)> {
    let arguments = call.child_by_field_name("arguments")?;

    if arguments.kind() == "string" {
        return string_content(source, arguments);
    }

    named_children(arguments)
        .first()
        .and_then(|argument| string_content(source, *argument))
}

fn outline_of(source: &str, node: Node, analysis: &Analysis) -> Vec<OutlineItem> {
    let mut items = Vec::new();

    for child in named_children(node) {
        match child.kind() {
            "function_declaration" => {
                let Some(name) = child.child_by_field_name("name") else {
                    continue;
                };

                let kind = if name.kind() == "identifier" {
                    OutlineKind::Function
                } else {
                    OutlineKind::Method
                };

                items.push(OutlineItem {
                    name: source[name.start_byte()..name.end_byte()].to_owned(),
                    kind,
                    span: Span::of(child),
                    selection: Span::of(name),
                    children: child
                        .child_by_field_name("body")
                        .map(|body| outline_of(source, body, analysis))
                        .unwrap_or_default(),
                });
            }
            "variable_declaration" => items.extend(local_outline(source, child, analysis)),
            "class_declaration" | "enum_declaration" | "record_declaration" => {
                if let Some(name) = child.child_by_field_name("name") {
                    items.push(OutlineItem {
                        name: source[name.start_byte()..name.end_byte()].to_owned(),
                        kind: OutlineKind::Variable,
                        span: Span::of(child),
                        selection: Span::of(name),
                        children: methods_of(source, child, analysis),
                    });
                }
            }
            "function_call"
            | "assignment_statement"
            | "return_statement"
            | "expression_list"
            | "arguments"
            | "do_statement"
            | "defer_statement"
            | "if_statement"
            | "match_statement"
            | "match_expression"
            | "match_arm"
            | "block" => {
                let nested = outline_of(source, child, analysis);
                items.extend(
                    nested
                        .into_iter()
                        .filter(|item| item.kind != OutlineKind::Variable),
                );
            }
            "function_definition" | "lambda_expression" => {
                if let Some(body) = child.child_by_field_name("body") {
                    items.extend(
                        outline_of(source, body, analysis)
                            .into_iter()
                            .filter(|item| item.kind != OutlineKind::Variable),
                    );
                }
            }
            _ => {}
        }
    }

    items
}

fn methods_of(source: &str, class: Node, analysis: &Analysis) -> Vec<OutlineItem> {
    field_children(class, "member")
        .into_iter()
        .filter(|member| member.kind() == "method_declaration")
        .filter_map(|method| {
            let name = method.child_by_field_name("name")?;

            Some(OutlineItem {
                name: source[name.start_byte()..name.end_byte()].to_owned(),
                kind: OutlineKind::Method,
                span: Span::of(method),
                selection: Span::of(name),
                children: method
                    .child_by_field_name("body")
                    .map(|body| outline_of(source, body, analysis))
                    .unwrap_or_default(),
            })
        })
        .collect()
}

fn local_outline(source: &str, node: Node, analysis: &Analysis) -> Vec<OutlineItem> {
    let names: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(|child| match child.kind() {
            "assignment_statement" => named_children(child),
            _ => vec![child],
        })
        .filter(|child| child.kind() == "variable_list")
        .flat_map(|list| field_children(list, "name"))
        .collect();
    let functions: Vec<Option<Node>> = named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "assignment_statement")
        .flat_map(named_children)
        .filter(|child| child.kind() == "expression_list")
        .flat_map(|list| field_children(list, "value"))
        .map(|value| {
            matches!(value.kind(), "function_definition" | "lambda_expression").then_some(value)
        })
        .collect();

    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let function = functions.get(index).copied().flatten();

            OutlineItem {
                name: source[name.start_byte()..name.end_byte()].to_owned(),
                kind: if function.is_some() {
                    OutlineKind::Function
                } else {
                    OutlineKind::Variable
                },
                span: Span::of(node),
                selection: Span::of(name),
                children: function
                    .and_then(|function| function.child_by_field_name("body"))
                    .map(|body| outline_of(source, body, analysis))
                    .unwrap_or_default(),
            }
        })
        .collect()
}
