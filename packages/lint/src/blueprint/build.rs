use serde_json::{Map, Value, json};

use super::graph::{End, Graph, Link, Node};
use super::origin::origin;
use crate::syntax::print_bindings;
use crate::syntax::print_expression;
use crate::syntax::print_parameters;
use crate::syntax::tree::{Block, Expression, FieldKind, Function, Part, Statement, StatementKind};

const INLINE_LIMIT: usize = 40;
pub const ROOT_KEY: &str = "main";

pub struct Builder {
    pub graph: Graph,
    next_id: u32,
}

fn is_leaf(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Nil
            | Expression::True
            | Expression::False
            | Expression::Vararg
            | Expression::Number { .. }
            | Expression::String { .. }
            | Expression::Name { .. }
    )
}

fn is_simple(expression: &Expression) -> bool {
    match expression {
        Expression::Member { object, .. } => is_simple(object),
        Expression::Index { object, key } => is_simple(object) && is_simple(key),
        Expression::Unary { operand, .. } => is_simple(operand),
        Expression::Binary { left, right, .. } => is_simple(left) && is_simple(right),
        Expression::Paren { inner } => is_simple(inner),
        Expression::Interpolated { parts, .. } => parts.iter().all(|part| match part {
            Part::Text { .. } => true,
            Part::Value { value } => is_simple(value),
        }),
        other => is_leaf(other),
    }
}

pub fn inlineable(expression: &Expression) -> bool {
    is_leaf(expression)
        || is_simple(expression) && print_expression(expression).len() <= INLINE_LIMIT
}

fn statement_meta(statement: &Statement) -> Value {
    let mut meta = Map::new();
    if !statement.comments.is_empty() {
        meta.insert("comments".into(), json!(statement.comments));
    }
    if !statement.inner_comments.is_empty() {
        meta.insert("inner_comments".into(), json!(statement.inner_comments));
    }
    if let Some(trailing) = &statement.trailing {
        meta.insert("trailing".into(), json!(trailing));
    }
    if statement.blank_before {
        meta.insert("blank_before".into(), json!(true));
    }
    if statement.blank_after_comments {
        meta.insert("blank_after_comments".into(), json!(true));
    }
    Value::Object(meta)
}

fn note(statement: &Statement) -> Option<String> {
    let text = statement
        .comments
        .iter()
        .chain(statement.trailing.iter())
        .map(|comment| comment.text.trim_start_matches('-').trim().to_owned())
        .collect::<Vec<_>>()
        .join("\n");
    (!text.is_empty()).then_some(text)
}

impl Builder {
    pub fn new() -> Self {
        Self {
            graph: Graph::default(),
            next_id: 1,
        }
    }

    fn add(&mut self, kind: &str, key: String, values: Map<String, Value>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.graph.nodes.push(Node {
            id,
            kind: kind.to_owned(),
            key,
            x: 0.0,
            y: 0.0,
            values,
            meta: Value::Null,
            span: None,
            origin: None,
            moved: false,
        });
        id
    }

    fn node_mut(&mut self, id: u32) -> &mut Node {
        self.graph
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .expect("node just added")
    }

    fn set(&mut self, id: u32, name: &str, value: Value) {
        self.node_mut(id).values.insert(name.to_owned(), value);
    }

    fn meta(&mut self, id: u32, name: &str, value: Value) {
        let node = self.node_mut(id);
        if !node.meta.is_object() {
            node.meta = Value::Object(Map::new());
        }
        if let Value::Object(map) = &mut node.meta {
            map.insert(name.to_owned(), value);
        }
    }

    fn link(&mut self, from: u32, from_pin: &str, to: u32, to_pin: &str) {
        self.graph.links.push(Link {
            from: End {
                node: from,
                pin: from_pin.to_owned(),
            },
            to: End {
                node: to,
                pin: to_pin.to_owned(),
            },
        });
    }

    pub fn root(&mut self, block: &Block) {
        let root = self.add("chunk", ROOT_KEY.to_owned(), Map::new());
        self.block(block, root, "body", ROOT_KEY);
    }

    fn after(&mut self, owner: u32, pin: &str, block: &Block) {
        if block.comments_after.is_empty() {
            return;
        }
        let node = self.node_mut(owner);
        let mut after = node
            .meta
            .get("after")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        if let Value::Object(map) = &mut after {
            map.insert(pin.to_owned(), json!(block.comments_after));
        }
        self.meta(owner, "after", after);
    }

    fn block(&mut self, block: &Block, owner: u32, pin: &str, key: &str) {
        self.after(owner, pin, block);
        let mut previous = (owner, pin.to_owned());
        for (index, statement) in block.statements.iter().enumerate() {
            let id = self.statement(statement, &format!("{key}.{index}"));
            self.link(previous.0, &previous.1, id, "exec");
            previous = (id, "next".to_owned());
        }
    }

    fn inputs(&mut self, expressions: &[Expression], consumer: u32, prefix: &str, key: &str) {
        for (index, expression) in expressions.iter().enumerate() {
            self.input(expression, consumer, &format!("{prefix}{}", index + 1), key);
        }
    }

    fn input(&mut self, expression: &Expression, consumer: u32, pin: &str, key: &str) {
        if inlineable(expression) {
            self.set(consumer, pin, json!(print_expression(expression)));
            return;
        }
        let id = self.expression(expression, &format!("{key}>{pin}"));
        self.link(id, "value", consumer, pin);
    }

    fn function_values(&mut self, id: u32, function: &Function, key: &str) {
        self.set(id, "params", json!(print_parameters(function)));
        if let Some(returns) = &function.returns {
            self.meta(id, "returns", json!(returns));
        }
        self.block(&function.body, id, "body", &format!("{key}:body"));
    }

    fn call(
        &mut self,
        kind: &str,
        key: String,
        target: &Expression,
        name: Option<&str>,
        arguments: &[Expression],
        style: Option<&String>,
    ) -> u32 {
        let mut values = Map::new();
        values.insert("count".into(), json!(arguments.len()));
        if let Some(name) = name {
            values.insert("name".into(), json!(name));
        }
        let id = self.add(kind, key.clone(), values);
        if let Some(style) = style {
            self.meta(id, "style", json!(style));
        }
        let target_pin = if name.is_some() { "object" } else { "callee" };
        self.input(target, id, target_pin, &key);
        self.inputs(arguments, id, "a", &key);
        id
    }

    fn statement(&mut self, statement: &Statement, key: &str) -> u32 {
        let key = key.to_owned();
        let id = match &statement.kind {
            StatementKind::Local { bindings, values } => {
                let id = self.add("local", key.clone(), Map::new());
                self.set(id, "names", json!(print_bindings(bindings)));
                self.set(id, "count", json!(values.len()));
                self.inputs(values, id, "v", &key);
                id
            }
            StatementKind::Assign { targets, values } => {
                let id = self.add("assign", key.clone(), Map::new());
                self.set(id, "targets", json!(targets.len()));
                self.set(id, "count", json!(values.len()));
                self.inputs(targets, id, "t", &key);
                self.inputs(values, id, "v", &key);
                id
            }
            StatementKind::Compound {
                operator,
                target,
                value,
            } => {
                let id = self.add("compound", key.clone(), Map::new());
                self.set(id, "operator", json!(operator));
                self.input(target, id, "target", &key);
                self.input(value, id, "value", &key);
                id
            }
            StatementKind::Call { call } => match call {
                Expression::Call {
                    callee,
                    arguments,
                    style,
                } => self.call("call", key.clone(), callee, None, arguments, style.as_ref()),
                Expression::Method {
                    object,
                    name,
                    arguments,
                    style,
                } => self.call(
                    "method",
                    key.clone(),
                    object,
                    Some(name),
                    arguments,
                    style.as_ref(),
                ),
                other => {
                    let id = self.add("call", key.clone(), Map::new());
                    self.input(other, id, "callee", &key);
                    id
                }
            },
            StatementKind::Do { body } => {
                let id = self.add("do", key.clone(), Map::new());
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::While { condition, body }
            | StatementKind::Repeat { body, condition } => {
                let kind = if matches!(statement.kind, StatementKind::While { .. }) {
                    "while"
                } else {
                    "repeat"
                };
                let id = self.add(kind, key.clone(), Map::new());
                self.input(condition, id, "condition", &key);
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                let id = self.add("if", key.clone(), Map::new());
                self.set(id, "count", json!(branches.len()));
                self.set(id, "otherwise", json!(otherwise.is_some()));
                for (index, branch) in branches.iter().enumerate() {
                    let number = index + 1;
                    self.input(&branch.condition, id, &format!("c{number}"), &key);
                    self.block(
                        &branch.body,
                        id,
                        &format!("then{number}"),
                        &format!("{key}:then{number}"),
                    );
                }
                if let Some(otherwise) = otherwise {
                    self.block(otherwise, id, "else", &format!("{key}:else"));
                }
                id
            }
            StatementKind::NumericFor {
                variable,
                start,
                finish,
                step,
                body,
            } => {
                let id = self.add("numeric_for", key.clone(), Map::new());
                self.set(id, "variable", json!(variable));
                self.input(start, id, "start", &key);
                self.input(finish, id, "finish", &key);
                if let Some(step) = step {
                    self.input(step, id, "step", &key);
                }
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::GenericFor {
                names,
                values,
                body,
            } => {
                let id = self.add("generic_for", key.clone(), Map::new());
                self.set(id, "names", json!(names.join(", ")));
                self.set(id, "count", json!(values.len()));
                self.inputs(values, id, "v", &key);
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::AsFor { list, name, body } => {
                let id = self.add("as_for", key.clone(), Map::new());
                self.set(id, "name", json!(name));
                self.input(list, id, "list", &key);
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::Function { name, function } => {
                let id = self.add("function", key.clone(), Map::new());
                let mut path = name.path.join(".");
                if let Some(method) = &name.method {
                    path.push(':');
                    path.push_str(method);
                }
                self.set(id, "name", json!(path));
                self.function_values(id, function, &key);
                id
            }
            StatementKind::LocalFunction { name, function } => {
                let id = self.add("local_function", key.clone(), Map::new());
                self.set(id, "name", json!(name));
                self.function_values(id, function, &key);
                id
            }
            StatementKind::Class {
                local,
                name,
                parent,
                body,
            } => {
                let id = self.add("class", key.clone(), Map::new());
                self.set(id, "name", json!(name));
                self.set(id, "local", json!(local));
                if let Some(parent) = parent {
                    self.input(parent, id, "parent", &key);
                }
                self.block(body, id, "body", &format!("{key}:body"));
                id
            }
            StatementKind::Return { values } => {
                let id = self.add("return", key.clone(), Map::new());
                self.set(id, "count", json!(values.len()));
                self.inputs(values, id, "v", &key);
                id
            }
            StatementKind::Break => self.add("break", key.clone(), Map::new()),
            StatementKind::Continue => self.add("continue", key.clone(), Map::new()),
            StatementKind::Goto { label } | StatementKind::Label { label } => {
                let kind = if matches!(statement.kind, StatementKind::Goto { .. }) {
                    "goto"
                } else {
                    "label"
                };
                let id = self.add(kind, key.clone(), Map::new());
                self.set(id, "label", json!(label));
                id
            }
        };
        let meta = statement_meta(statement);
        if let Value::Object(map) = meta {
            for (name, value) in map {
                self.meta(id, &name, value);
            }
        }
        if let Some(note) = note(statement) {
            self.meta(id, "note", json!(note));
        }
        let node = self.node_mut(id);
        node.span = statement.span;
        node.origin = Some(origin(statement));
        id
    }

    fn expression(&mut self, expression: &Expression, key: &str) -> u32 {
        let key = key.to_owned();
        match expression {
            Expression::Call {
                callee,
                arguments,
                style,
            } => self.call("call_value", key, callee, None, arguments, style.as_ref()),
            Expression::Method {
                object,
                name,
                arguments,
                style,
            } => self.call(
                "method_value",
                key,
                object,
                Some(name),
                arguments,
                style.as_ref(),
            ),
            Expression::Function { function } => {
                let id = self.add("closure", key.clone(), Map::new());
                self.function_values(id, function, &key);
                id
            }
            Expression::Lambda { parameters, body } => {
                let id = self.add("lambda", key.clone(), Map::new());
                self.set(id, "params", json!(parameters.join(", ")));
                self.input(body, id, "result", &key);
                id
            }
            Expression::Table { fields, multiline } => {
                let id = self.add("table", key.clone(), Map::new());
                let mut keys = Vec::new();
                let mut layout = Vec::new();
                for (index, field) in fields.iter().enumerate() {
                    let number = index + 1;
                    match &field.kind {
                        FieldKind::Positional { value } => {
                            keys.push("#".to_owned());
                            self.input(value, id, &format!("f{number}"), &key);
                        }
                        FieldKind::Named { name, value } => {
                            keys.push(name.clone());
                            self.input(value, id, &format!("f{number}"), &key);
                        }
                        FieldKind::Keyed {
                            key: field_key,
                            value,
                        } => {
                            keys.push("[]".to_owned());
                            self.input(field_key, id, &format!("k{number}"), &key);
                            self.input(value, id, &format!("f{number}"), &key);
                        }
                    }
                    layout.push(json!({
                        "comments": field.comments,
                        "trailing": field.trailing,
                        "blank_before": field.blank_before,
                        "blank_after_comments": field.blank_after_comments,
                    }));
                }
                self.set(id, "keys", json!(keys.join(", ")));
                self.meta(id, "fields", json!(layout));
                if *multiline {
                    self.meta(id, "multiline", json!(true));
                }
                id
            }
            Expression::Binary {
                operator,
                left,
                right,
            } => {
                let id = self.add("binary", key.clone(), Map::new());
                self.set(id, "operator", json!(operator));
                self.input(left, id, "left", &key);
                self.input(right, id, "right", &key);
                id
            }
            Expression::Unary { operator, operand } => {
                let id = self.add("unary", key.clone(), Map::new());
                self.set(id, "operator", json!(operator));
                self.input(operand, id, "operand", &key);
                id
            }
            Expression::Index { object, key: index } => {
                let id = self.add("index", key.clone(), Map::new());
                self.input(object, id, "object", &key);
                self.input(index, id, "key", &key);
                id
            }
            Expression::Member { object, name } => {
                let id = self.add("member", key.clone(), Map::new());
                self.set(id, "name", json!(name));
                self.input(object, id, "object", &key);
                id
            }
            Expression::Interpolated { quote, parts } => {
                let id = self.add("interpolated", key.clone(), Map::new());
                let mut template = String::new();
                let mut hole = 0;
                for part in parts {
                    match part {
                        Part::Text { text } => template.push_str(text),
                        Part::Value { value } => {
                            hole += 1;
                            template.push_str("{}");
                            self.input(value, id, &format!("p{hole}"), &key);
                        }
                    }
                }
                self.set(id, "template", json!(template));
                self.meta(id, "quote", json!(quote));
                id
            }
            Expression::Paren { inner } => {
                let id = self.add("paren", key.clone(), Map::new());
                self.input(inner, id, "inner", &key);
                id
            }
            Expression::New { class, arguments } => {
                let id = self.add("new", key.clone(), Map::new());
                self.set(id, "count", json!(arguments.len()));
                self.input(class, id, "class", &key);
                self.inputs(arguments, id, "a", &key);
                id
            }
            leaf => {
                let id = self.add("paren", key.clone(), Map::new());
                self.meta(id, "bare", json!(true));
                self.set(id, "inner", json!(print_expression(leaf)));
                id
            }
        }
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}
