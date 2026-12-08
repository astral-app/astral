use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::graph::{Graph, Node, count, flag, text};
use super::origin::origin;
use super::spec::table_keys;
use crate::syntax::lexer::is_keyword;
use crate::syntax::tree::{
    Block, Branch, Comment, Expression, Field, FieldKind, Function, FunctionName, Part, Statement,
    StatementKind,
};
use crate::syntax::{parse, parse_expression};

const MAX_DEPTH: usize = 200;

pub struct Lowering<'a> {
    graph: &'a Graph,
}

fn meta<T: DeserializeOwned + Default>(node: &Node, name: &str) -> T {
    node.meta
        .get(name)
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn named(node: &Node, what: &str) -> String {
    format!("{what} of node {} ({})", node.id, node.kind)
}

fn parameters(text: &str, returns: Option<String>) -> Result<Function, String> {
    match parse_expression(&format!("fn({text}) end"))
        .map_err(|error| format!("Failed to read parameters '{text}': {error}"))?
    {
        Expression::Function { function } => Ok(Function {
            returns,
            ..*function
        }),
        _ => Err(format!("Failed to read parameters '{text}'")),
    }
}

fn function_name(text: &str) -> Result<FunctionName, String> {
    let block = parse(&format!("fn {text}() end"))
        .map_err(|error| format!("Failed to read function name '{text}': {error}"))?;
    match block
        .statements
        .into_iter()
        .next()
        .map(|statement| statement.kind)
    {
        Some(StatementKind::Function { name, .. }) => Ok(name),
        _ => Err(format!("Failed to read function name '{text}'")),
    }
}

fn plain_name(text: &str, what: &str) -> Result<String, String> {
    let name = text.trim();
    let valid = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
        && !is_keyword(name);
    if valid {
        Ok(name.to_owned())
    } else {
        Err(format!("Failed to read {what} '{text}': not a name"))
    }
}

fn names(text: &str, what: &str) -> Result<Vec<String>, String> {
    text.split(',').map(|name| plain_name(name, what)).collect()
}

fn comments(node: &Node, name: &str) -> Vec<Comment> {
    meta(node, name)
}

impl<'a> Lowering<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    fn node(&self, id: u32) -> Result<&'a Node, String> {
        self.graph
            .node(id)
            .ok_or_else(|| format!("Failed to find node {id}"))
    }

    pub fn root(&self) -> Result<Block, String> {
        let root = self
            .graph
            .nodes
            .iter()
            .find(|node| node.kind == "chunk")
            .ok_or("Failed to find the main.lua node")?;
        self.chain(root, "body", 0)
    }

    fn after(&self, owner: &Node, pin: &str) -> Vec<Comment> {
        owner
            .meta
            .get("after")
            .and_then(|after| after.get(pin))
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default()
    }

    fn chain(&self, owner: &Node, pin: &str, depth: usize) -> Result<Block, String> {
        if depth > MAX_DEPTH {
            return Err(format!(
                "Failed to lower node {}: nested too deeply",
                owner.id
            ));
        }
        let mut statements = Vec::new();
        let mut seen = BTreeSet::new();
        let mut current = self.graph.target_of(owner.id, pin);
        while let Some(id) = current {
            if !seen.insert(id) {
                return Err(format!(
                    "Failed to lower node {id}: its chain loops back on itself"
                ));
            }
            let node = self.node(id)?;
            statements.push(self.statement(node, depth + 1)?);
            current = self.graph.target_of(id, "next");
        }
        Ok(Block {
            statements,
            comments_after: self.after(owner, pin),
        })
    }

    fn input(&self, node: &Node, pin: &str, depth: usize) -> Result<Option<Expression>, String> {
        if let Some(source) = self.graph.source_of(node.id, pin) {
            let from = self.node(source.node)?;
            return self.expression(from, depth + 1).map(Some);
        }
        let inline = text(&node.values, pin);
        if inline.trim().is_empty() {
            return Ok(None);
        }
        parse_expression(&inline)
            .map(Some)
            .map_err(|error| format!("Failed to read {}: {error}", named(node, pin)))
    }

    fn required(&self, node: &Node, pin: &str, depth: usize) -> Result<Expression, String> {
        Ok(self.input(node, pin, depth)?.unwrap_or(Expression::Nil))
    }

    fn numbered(
        &self,
        node: &Node,
        prefix: &str,
        total: usize,
        depth: usize,
    ) -> Result<Vec<Expression>, String> {
        (1..=total)
            .map(|index| self.required(node, &format!("{prefix}{index}"), depth))
            .collect()
    }

    fn function(&self, node: &Node, depth: usize) -> Result<Function, String> {
        let returns = node
            .meta
            .get("returns")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut function = parameters(&text(&node.values, "params"), returns)?;
        function.body = self.chain(node, "body", depth)?;
        Ok(function)
    }

    fn call(&self, node: &Node, depth: usize) -> Result<Expression, String> {
        let arguments = self.numbered(node, "a", count(&node.values, "count"), depth)?;
        let style: Option<String> = meta(node, "style");
        if node.kind.starts_with("method") {
            return Ok(Expression::Method {
                object: Box::new(self.required(node, "object", depth)?),
                name: plain_name(&text(&node.values, "name"), "method name")?,
                arguments,
                style,
            });
        }
        Ok(Expression::Call {
            callee: Box::new(self.required(node, "callee", depth)?),
            arguments,
            style,
        })
    }

    fn statement(&self, node: &Node, depth: usize) -> Result<Statement, String> {
        let values = &node.values;
        let kind = match node.kind.as_str() {
            "local" => {
                let declared = parse(&format!("local {}", text(values, "names")))
                    .map_err(|error| format!("Failed to read {}: {error}", named(node, "names")))?;
                let bindings = match declared
                    .statements
                    .into_iter()
                    .next()
                    .map(|statement| statement.kind)
                {
                    Some(StatementKind::Local { bindings, .. }) => bindings,
                    _ => return Err(format!("Failed to read {}", named(node, "names"))),
                };
                StatementKind::Local {
                    bindings,
                    values: self.numbered(node, "v", count(values, "count"), depth)?,
                }
            }
            "assign" => StatementKind::Assign {
                targets: self.numbered(node, "t", count(values, "targets"), depth)?,
                values: self.numbered(node, "v", count(values, "count"), depth)?,
            },
            "compound" => StatementKind::Compound {
                operator: text(values, "operator"),
                target: self.required(node, "target", depth)?,
                value: self.required(node, "value", depth)?,
            },
            "call" | "method" => StatementKind::Call {
                call: self.call(node, depth)?,
            },
            "do" => StatementKind::Do {
                body: self.chain(node, "body", depth)?,
            },
            "while" => StatementKind::While {
                condition: self.required(node, "condition", depth)?,
                body: self.chain(node, "body", depth)?,
            },
            "repeat" => StatementKind::Repeat {
                body: self.chain(node, "body", depth)?,
                condition: self.required(node, "condition", depth)?,
            },
            "if" => {
                let branches = (1..=count(values, "count").max(1))
                    .map(|index| {
                        Ok(Branch {
                            condition: self.required(node, &format!("c{index}"), depth)?,
                            body: self.chain(node, &format!("then{index}"), depth)?,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let otherwise = if flag(values, "otherwise") {
                    Some(self.chain(node, "else", depth)?)
                } else {
                    None
                };
                StatementKind::If {
                    branches,
                    otherwise,
                }
            }
            "numeric_for" => StatementKind::NumericFor {
                variable: plain_name(&text(values, "variable"), "loop variable")?,
                start: self.required(node, "start", depth)?,
                finish: self.required(node, "finish", depth)?,
                step: self.input(node, "step", depth)?,
                body: self.chain(node, "body", depth)?,
            },
            "generic_for" => StatementKind::GenericFor {
                names: names(&text(values, "names"), "loop names")?,
                values: self.numbered(node, "v", count(values, "count"), depth)?,
                body: self.chain(node, "body", depth)?,
            },
            "as_for" => StatementKind::AsFor {
                list: self.required(node, "list", depth)?,
                name: plain_name(&text(values, "name"), "loop name")?,
                body: self.chain(node, "body", depth)?,
            },
            "function" => StatementKind::Function {
                name: function_name(&text(values, "name"))?,
                function: self.function(node, depth)?,
            },
            "local_function" => StatementKind::LocalFunction {
                name: plain_name(&text(values, "name"), "function name")?,
                function: self.function(node, depth)?,
            },
            "class" => StatementKind::Class {
                local: flag(values, "local"),
                name: plain_name(&text(values, "name"), "class name")?,
                parent: self.input(node, "parent", depth)?,
                body: self.chain(node, "body", depth)?,
            },
            "return" => StatementKind::Return {
                values: self.numbered(node, "v", count(values, "count"), depth)?,
            },
            "break" => StatementKind::Break,
            "continue" => StatementKind::Continue,
            "goto" => StatementKind::Goto {
                label: plain_name(&text(values, "label"), "label")?,
            },
            "label" => StatementKind::Label {
                label: plain_name(&text(values, "label"), "label")?,
            },
            other => {
                let expression = self.expression(node, depth)?;
                if matches!(
                    expression,
                    Expression::Call { .. } | Expression::Method { .. }
                ) {
                    StatementKind::Call { call: expression }
                } else {
                    return Err(format!(
                        "Failed to lower node {}: a {other} node can't stand alone",
                        node.id
                    ));
                }
            }
        };
        let mut statement = Statement {
            kind,
            comments: comments(node, "comments"),
            inner_comments: comments(node, "inner_comments"),
            trailing: meta(node, "trailing"),
            blank_before: meta(node, "blank_before"),
            blank_after_comments: meta(node, "blank_after_comments"),
            span: None,
        };
        if node.span.is_some() && node.origin.as_deref() == Some(origin(&statement).as_str()) {
            statement.span = node.span;
        }
        Ok(statement)
    }

    fn table(&self, node: &Node, depth: usize) -> Result<Expression, String> {
        let layout: Vec<Value> = meta(node, "fields");
        let mut fields = Vec::new();
        for (index, key) in table_keys(&text(&node.values, "keys")).iter().enumerate() {
            let number = index + 1;
            let value = self.required(node, &format!("f{number}"), depth)?;
            let kind = match key.as_str() {
                "#" => FieldKind::Positional { value },
                "[]" => FieldKind::Keyed {
                    key: self.required(node, &format!("k{number}"), depth)?,
                    value,
                },
                name => FieldKind::Named {
                    name: plain_name(name, "table key").or_else(|error| {
                        if is_keyword(name) {
                            Ok(name.to_owned())
                        } else {
                            Err(error)
                        }
                    })?,
                    value,
                },
            };
            let extra = layout.get(index).cloned().unwrap_or(Value::Null);
            let read = |name: &str| extra.get(name).cloned().unwrap_or(Value::Null);
            fields.push(Field {
                kind,
                comments: serde_json::from_value(read("comments")).unwrap_or_default(),
                trailing: serde_json::from_value(read("trailing")).unwrap_or_default(),
                blank_before: read("blank_before").as_bool().unwrap_or(false),
                blank_after_comments: read("blank_after_comments").as_bool().unwrap_or(false),
            });
        }
        Ok(Expression::Table {
            fields,
            multiline: meta(node, "multiline"),
        })
    }

    fn expression(&self, node: &Node, depth: usize) -> Result<Expression, String> {
        if depth > MAX_DEPTH {
            return Err(format!(
                "Failed to lower node {}: nested too deeply",
                node.id
            ));
        }
        let values = &node.values;
        let boxed = |pin: &str| self.required(node, pin, depth).map(Box::new);
        Ok(match node.kind.as_str() {
            "call" | "call_value" | "method" | "method_value" => self.call(node, depth)?,
            "closure" => Expression::Function {
                function: Box::new(self.function(node, depth)?),
            },
            "lambda" => {
                let text = text(values, "params");
                let parameters = if text.trim().is_empty() {
                    Vec::new()
                } else {
                    text.split(',').map(|name| name.trim().to_owned()).collect()
                };
                Expression::Lambda {
                    parameters,
                    body: boxed("result")?,
                }
            }
            "table" => self.table(node, depth)?,
            "binary" => Expression::Binary {
                operator: text(values, "operator"),
                left: boxed("left")?,
                right: boxed("right")?,
            },
            "unary" => Expression::Unary {
                operator: text(values, "operator"),
                operand: boxed("operand")?,
            },
            "index" => Expression::Index {
                object: boxed("object")?,
                key: boxed("key")?,
            },
            "member" => Expression::Member {
                object: boxed("object")?,
                name: text(values, "name").trim().to_owned(),
            },
            "interpolated" => {
                let template = text(values, "template");
                let mut parts = Vec::new();
                for (index, piece) in template.split("{}").enumerate() {
                    if index > 0 {
                        parts.push(Part::Value {
                            value: self.required(node, &format!("p{index}"), depth)?,
                        });
                    }
                    if !piece.is_empty() {
                        parts.push(Part::Text {
                            text: piece.to_owned(),
                        });
                    }
                }
                let quote: Option<String> = meta(node, "quote");
                Expression::Interpolated {
                    quote: quote.unwrap_or_else(|| "\"".to_owned()),
                    parts,
                }
            }
            "paren" if node.meta.get("bare").is_some() => self.required(node, "inner", depth)?,
            "paren" => Expression::Paren {
                inner: boxed("inner")?,
            },
            "new" => Expression::New {
                class: boxed("class")?,
                arguments: self.numbered(node, "a", count(values, "count"), depth)?,
            },
            other => {
                return Err(format!(
                    "Failed to lower node {}: a {other} node has no value",
                    node.id
                ));
            }
        })
    }
}
