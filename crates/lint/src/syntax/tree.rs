use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_before: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub same_line: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub statements: Vec<Statement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments_after: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Statement {
    #[serde(flatten)]
    pub kind: StatementKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inner_comments: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trailing: Option<Comment>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_before: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_after_comments: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<[usize; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub condition: Expression,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionName {
    pub path: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
}

impl fmt::Display for FunctionName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.path.join("."))?;

        if let Some(method) = &self.method {
            write!(formatter, ":{method}")?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StatementKind {
    Local {
        bindings: Vec<Binding>,
        values: Vec<Expression>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        otherwise: Option<Block>,
    },
    Assign {
        targets: Vec<Expression>,
        values: Vec<Expression>,
    },
    Compound {
        operator: String,
        target: Expression,
        value: Expression,
    },
    Call {
        call: Expression,
    },
    Do {
        body: Block,
    },
    While {
        condition: Expression,
        body: Block,
    },
    Repeat {
        body: Block,
        condition: Expression,
    },
    If {
        branches: Vec<Branch>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        otherwise: Option<Block>,
    },
    NumericFor {
        variable: String,
        start: Expression,
        finish: Expression,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<Expression>,
        body: Block,
    },
    GenericFor {
        names: Vec<String>,
        values: Vec<Expression>,
        body: Block,
    },
    AsFor {
        list: Expression,
        name: String,
        body: Block,
    },
    Function {
        name: FunctionName,
        function: Function,
    },
    LocalFunction {
        name: String,
        function: Function,
    },
    Class {
        #[serde(default, skip_serializing_if = "is_false")]
        local: bool,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<Expression>,
        body: Block,
    },
    Return {
        values: Vec<Expression>,
    },
    Break,
    Continue,
    Goto {
        label: String,
    },
    Label {
        label: String,
    },
    /// A statement that has no blocks, as it is written.
    Code {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Expression>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Function {
    pub parameters: Vec<Parameter>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub vararg: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns: Option<String>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    #[serde(flatten)]
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trailing: Option<Comment>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_before: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_after_comments: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case")]
pub enum FieldKind {
    Positional {
        value: Expression,
    },
    Named {
        name: String,
        value: Expression,
        #[serde(default, skip_serializing_if = "is_false")]
        short: bool,
    },
    Keyed {
        key: Expression,
        value: Expression,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum Part {
    Text {
        text: String,
    },
    Value {
        value: Expression,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Expression {
    Nil,
    True,
    False,
    Vararg,
    Number {
        text: String,
    },
    String {
        text: String,
    },
    Interpolated {
        quote: String,
        parts: Vec<Part>,
    },
    Function {
        function: Box<Function>,
    },
    Lambda {
        parameters: Vec<String>,
        body: Box<Expression>,
    },
    Table {
        fields: Vec<Field>,
        #[serde(default, skip_serializing_if = "is_false")]
        multiline: bool,
    },
    Binary {
        operator: String,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Unary {
        operator: String,
        operand: Box<Expression>,
    },
    Name {
        name: String,
    },
    Member {
        object: Box<Expression>,
        name: String,
        #[serde(default, skip_serializing_if = "is_false")]
        safe: bool,
    },
    Index {
        object: Box<Expression>,
        key: Box<Expression>,
    },
    Call {
        callee: Box<Expression>,
        arguments: Vec<Expression>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    },
    Method {
        object: Box<Expression>,
        name: String,
        arguments: Vec<Expression>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    },
    Paren {
        inner: Box<Expression>,
    },
    New {
        class: Box<Expression>,
        arguments: Vec<Expression>,
    },
    /// A value that has no blocks, as it is written.
    Code {
        text: String,
    },
}

fn is_false(value: &bool) -> bool {
    !value
}
