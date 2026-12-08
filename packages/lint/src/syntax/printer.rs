use super::parser::priority_of;
use super::tree::{
    Binding, Block, Comment, Expression, Field, FieldKind, Function, Parameter, Part, Statement,
    StatementKind,
};
use crate::format::format;

const UNARY_PRIORITY: u8 = 12;
const RIGHT_ASSOCIATIVE: [&str; 2] = ["..", "^"];

struct Printer<'a> {
    output: String,
    indent: usize,
    source: Option<&'a str>,
}

fn names(names: &[String]) -> String {
    names.join(", ")
}

fn binding(binding: &Binding) -> String {
    let mut text = binding.name.clone();
    if let Some(attribute) = &binding.attribute {
        text.push_str(&format!(" <{attribute}>"));
    }
    if let Some(hint) = &binding.hint {
        text.push_str(&format!(": {hint}"));
    }
    text
}

fn expression_priority(expression: &Expression) -> u8 {
    match expression {
        Expression::Binary { operator, .. } => priority_of(operator),
        Expression::Unary { .. } => UNARY_PRIORITY,
        Expression::Lambda { .. } => 0,
        _ => u8::MAX,
    }
}

fn is_prefix(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Name { .. }
            | Expression::Member { .. }
            | Expression::Index { .. }
            | Expression::Call { .. }
            | Expression::Method { .. }
            | Expression::Paren { .. }
            | Expression::New { .. }
    )
}

impl Printer<'_> {
    fn push(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn newline(&mut self) {
        self.output.push('\n');
        self.output.push_str(&"\t".repeat(self.indent));
    }

    fn comment_lines(&mut self, comments: &[Comment], first_in_block: bool) {
        for (index, comment) in comments.iter().enumerate() {
            if comment.blank_before && !(first_in_block && index == 0) {
                self.newline();
            }
            self.push(&comment.text);
            self.newline();
        }
    }

    fn block(&mut self, block: &Block) {
        self.indent += 1;
        self.newline();
        self.statements(block);
        self.indent -= 1;
        self.trim_line();
        self.newline();
    }

    fn trim_line(&mut self) {
        let trimmed = self.output.trim_end_matches(['\t', '\n', ' ']).len();
        self.output.truncate(trimmed);
    }

    fn statements(&mut self, block: &Block) {
        for (index, statement) in block.statements.iter().enumerate() {
            if index > 0 && statement.blank_before {
                self.newline();
            }
            self.statement(statement, index == 0);
        }
        if !block.comments_after.is_empty() {
            if block.comments_after[0].blank_before && !block.statements.is_empty() {
                self.newline();
            }
            let mut comments = block.comments_after.clone();
            if let Some(first) = comments.first_mut() {
                first.blank_before = false;
            }
            self.comment_lines(&comments, true);
        }
    }

    fn statement(&mut self, statement: &Statement, first_in_block: bool) {
        let mut comments = statement.comments.clone();
        if let Some(first) = comments.first_mut() {
            first.blank_before = false;
        }
        self.comment_lines(&comments, first_in_block);
        if statement.blank_after_comments {
            self.newline();
        }
        let slice = statement
            .span
            .zip(self.source)
            .and_then(|([start, end], source)| source.get(start..end));
        match slice {
            Some(text) => self.push(text),
            None => {
                self.comment_lines(&statement.inner_comments, true);
                self.statement_kind(&statement.kind);
            }
        }
        if let Some(trailing) = &statement.trailing {
            self.push(" ");
            self.push(&trailing.text);
        }
        self.newline();
    }

    fn statement_kind(&mut self, kind: &StatementKind) {
        match kind {
            StatementKind::Local { bindings, values } => {
                let list: Vec<String> = bindings.iter().map(binding).collect();
                self.push(&format!("local {}", list.join(", ")));
                if !values.is_empty() {
                    self.push(" = ");
                    self.expressions(values);
                }
            }
            StatementKind::Assign { targets, values } => {
                self.expressions(targets);
                self.push(" = ");
                self.expressions(values);
            }
            StatementKind::Compound {
                operator,
                target,
                value,
            } => {
                self.expression(target);
                self.push(&format!(" {operator} "));
                self.expression(value);
            }
            StatementKind::Call { call } => self.expression(call),
            StatementKind::Do { body } => {
                self.push("do");
                self.block(body);
                self.push("end");
            }
            StatementKind::While { condition, body } => {
                self.push("while ");
                self.expression(condition);
                self.push(" do");
                self.block(body);
                self.push("end");
            }
            StatementKind::Repeat { body, condition } => {
                self.push("repeat");
                self.block(body);
                self.push("until ");
                self.expression(condition);
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for (index, branch) in branches.iter().enumerate() {
                    self.push(if index == 0 { "if " } else { "elseif " });
                    self.expression(&branch.condition);
                    self.push(" then");
                    self.block(&branch.body);
                }
                if let Some(otherwise) = otherwise {
                    self.push("else");
                    self.block(otherwise);
                }
                self.push("end");
            }
            StatementKind::NumericFor {
                variable,
                start,
                finish,
                step,
                body,
            } => {
                self.push(&format!("for {variable} = "));
                self.expression(start);
                self.push(", ");
                self.expression(finish);
                if let Some(step) = step {
                    self.push(", ");
                    self.expression(step);
                }
                self.push(" do");
                self.block(body);
                self.push("end");
            }
            StatementKind::GenericFor {
                names: bound,
                values,
                body,
            } => {
                self.push(&format!("for {} in ", names(bound)));
                self.expressions(values);
                self.push(" do");
                self.block(body);
                self.push("end");
            }
            StatementKind::AsFor { list, name, body } => {
                self.push("for ");
                self.expression(list);
                self.push(&format!(" as {name} do"));
                self.block(body);
                self.push("end");
            }
            StatementKind::Function { name, function } => {
                let mut path = name.path.join(".");
                if let Some(method) = &name.method {
                    path.push(':');
                    path.push_str(method);
                }
                self.push(&format!("fn {path}"));
                self.function(function);
            }
            StatementKind::LocalFunction { name, function } => {
                self.push(&format!("local fn {name}"));
                self.function(function);
            }
            StatementKind::Class {
                local,
                name,
                parent,
                body,
            } => {
                if *local {
                    self.push("local ");
                }
                self.push(&format!("class {name}"));
                if let Some(parent) = parent {
                    self.push(" extends ");
                    self.expression(parent);
                }
                self.block(body);
                self.push("end");
            }
            StatementKind::Return { values } => {
                self.push("return");
                if !values.is_empty() {
                    self.push(" ");
                    self.expressions(values);
                }
            }
            StatementKind::Break => self.push("break"),
            StatementKind::Continue => self.push("continue"),
            StatementKind::Goto { label } => self.push(&format!("goto {label}")),
            StatementKind::Label { label } => self.push(&format!("::{label}::")),
        }
    }

    fn parameter(&mut self, parameter: &Parameter) {
        self.push(&parameter.name);
        if let Some(hint) = &parameter.hint {
            self.push(&format!(": {hint}"));
        }
        if let Some(default) = &parameter.default {
            self.push(" = ");
            self.expression(default);
        }
    }

    fn function(&mut self, function: &Function) {
        self.push("(");
        for (index, parameter) in function.parameters.iter().enumerate() {
            if index > 0 {
                self.push(", ");
            }
            self.parameter(parameter);
        }
        if function.vararg {
            if !function.parameters.is_empty() {
                self.push(", ");
            }
            self.push("...");
        }
        self.push(")");
        if let Some(returns) = &function.returns {
            self.push(&format!(": {returns}"));
        }
        if function.body.statements.is_empty() && function.body.comments_after.is_empty() {
            self.push(" end");
            return;
        }
        self.block(&function.body);
        self.push("end");
    }

    fn expressions(&mut self, expressions: &[Expression]) {
        for (index, expression) in expressions.iter().enumerate() {
            if index > 0 {
                self.push(", ");
            }
            self.expression(expression);
        }
    }

    fn wrapped(&mut self, expression: &Expression, wrap: bool) {
        if wrap {
            self.push("(");
        }
        self.expression(expression);
        if wrap {
            self.push(")");
        }
    }

    fn prefix(&mut self, expression: &Expression) {
        self.wrapped(expression, !is_prefix(expression));
    }

    fn arguments(&mut self, arguments: &[Expression], style: Option<&String>) {
        let single = arguments.len() == 1;
        match (style.map(String::as_str), arguments.first()) {
            (Some("string"), Some(argument @ Expression::String { .. })) if single => {
                self.push(" ");
                self.expression(argument);
            }
            (Some("table"), Some(argument @ Expression::Table { .. })) if single => {
                self.push(" ");
                self.expression(argument);
            }
            _ => {
                self.push("(");
                self.expressions(arguments);
                self.push(")");
            }
        }
    }

    fn field(&mut self, field: &Field) {
        match &field.kind {
            FieldKind::Positional { value } => self.expression(value),
            FieldKind::Named { name, value } => {
                self.push(&format!("{name} = "));
                self.expression(value);
            }
            FieldKind::Keyed { key, value } => {
                self.push("[");
                self.expression(key);
                self.push("] = ");
                self.expression(value);
            }
        }
    }

    fn table(&mut self, fields: &[Field], multiline: bool) {
        if fields.is_empty() {
            self.push("{}");
            return;
        }
        if !multiline {
            self.push("{ ");
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.field(field);
            }
            self.push(" }");
            return;
        }
        self.push("{");
        self.indent += 1;
        for (index, field) in fields.iter().enumerate() {
            self.newline();
            if field.blank_before && index > 0 {
                self.newline();
            }
            let mut comments = field.comments.clone();
            if let Some(first) = comments.first_mut() {
                first.blank_before = false;
            }
            self.comment_lines(&comments, true);
            if field.blank_after_comments {
                self.newline();
            }
            self.field(field);
            self.push(",");
            if let Some(trailing) = &field.trailing {
                self.push(" ");
                self.push(&trailing.text);
            }
        }
        self.indent -= 1;
        self.newline();
        self.push("}");
    }

    fn binary(&mut self, operator: &str, left: &Expression, right: &Expression) {
        let priority = priority_of(operator);
        let right_associative = RIGHT_ASSOCIATIVE.contains(&operator);
        let left_priority = expression_priority(left);
        let right_priority = expression_priority(right);
        self.wrapped(
            left,
            left_priority < priority || left_priority == priority && right_associative,
        );
        self.push(&format!(" {operator} "));
        self.wrapped(
            right,
            right_priority < priority || right_priority == priority && !right_associative,
        );
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Nil => self.push("nil"),
            Expression::True => self.push("true"),
            Expression::False => self.push("false"),
            Expression::Vararg => self.push("..."),
            Expression::Number { text } | Expression::String { text } => self.push(text),
            Expression::Interpolated { quote, parts } => {
                self.push("$");
                self.push(quote);
                for part in parts {
                    match part {
                        Part::Text { text } => self.push(text),
                        Part::Value { value } => {
                            self.push("{");
                            self.expression(value);
                            self.push("}");
                        }
                    }
                }
                self.push(quote);
            }
            Expression::Function { function } => {
                self.push("fn");
                self.function(function);
            }
            Expression::Lambda { parameters, body } => {
                self.push(&format!("|{}| -> ", names(parameters)));
                self.expression(body);
            }
            Expression::Table { fields, multiline } => self.table(fields, *multiline),
            Expression::Binary {
                operator,
                left,
                right,
            } => self.binary(operator, left, right),
            Expression::Unary { operator, operand } => {
                self.push(operator);
                let operand_text_starts_minus = matches!(
                    operand.as_ref(),
                    Expression::Unary { operator: inner, .. } if inner == "-"
                ) || matches!(operand.as_ref(), Expression::Number { text } if text.starts_with('-'));
                if operator == "not" || operator == "-" && operand_text_starts_minus {
                    self.push(" ");
                }
                self.wrapped(operand, expression_priority(operand) < UNARY_PRIORITY);
            }
            Expression::Name { name } => self.push(name),
            Expression::Member { object, name } => {
                self.prefix(object);
                self.push(&format!(".{name}"));
            }
            Expression::Index { object, key } => {
                self.prefix(object);
                self.push("[");
                self.expression(key);
                self.push("]");
            }
            Expression::Call {
                callee,
                arguments,
                style,
            } => {
                self.prefix(callee);
                self.arguments(arguments, style.as_ref());
            }
            Expression::Method {
                object,
                name,
                arguments,
                style,
            } => {
                self.prefix(object);
                self.push(&format!(":{name}"));
                self.arguments(arguments, style.as_ref());
            }
            Expression::Paren { inner } => {
                self.push("(");
                self.expression(inner);
                self.push(")");
            }
            Expression::New { class, arguments } => {
                self.push("new ");
                self.expression(class);
                self.push("(");
                self.expressions(arguments);
                self.push(")");
            }
        }
    }
}

pub fn print(block: &Block, source: Option<&str>) -> String {
    let mut printer = Printer {
        output: String::new(),
        indent: 0,
        source,
    };
    printer.statements(block);
    format(&printer.output)
}

pub fn print_expression(expression: &Expression) -> String {
    let mut printer = Printer {
        output: String::new(),
        indent: 0,
        source: None,
    };
    printer.expression(expression);
    printer.output
}

pub fn print_parameters(function: &Function) -> String {
    let mut printer = Printer {
        output: String::new(),
        indent: 0,
        source: None,
    };
    for (index, parameter) in function.parameters.iter().enumerate() {
        if index > 0 {
            printer.push(", ");
        }
        printer.parameter(parameter);
    }
    if function.vararg {
        if !function.parameters.is_empty() {
            printer.push(", ");
        }
        printer.push("...");
    }
    printer.output
}

pub fn print_bindings(bindings: &[Binding]) -> String {
    bindings.iter().map(binding).collect::<Vec<_>>().join(", ")
}
