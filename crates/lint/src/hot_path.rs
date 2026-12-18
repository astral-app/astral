use std::collections::BTreeMap;

use crate::syntax::tree::{Block, Expression, Field, FieldKind, Function, Part, StatementKind};

const HOT_REGISTRARS: [&str; 3] = [
    "astral.ui.decorate",
    "astral.ui.patch",
    "astral.ui.style_text",
];

const EXPENSIVE_PREFIXES: [&str; 2] = ["astral.storage.", "astral.files."];

const EXPENSIVE_CALLS: [&str; 5] = [
    "astral.json.decode",
    "astral.json.encode",
    "astral.net.request",
    "astral.discord.request",
    "astral.settings.set",
];

pub struct Finding {
    pub line: usize,
    pub call: String,
    pub registrar: String,
}

fn dotted(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Name { name } => Some(name.clone()),
        Expression::Member { object, name, .. } => Some(format!("{}.{name}", dotted(object)?)),
        _ => None,
    }
}

fn expensive(path: &str) -> bool {
    EXPENSIVE_CALLS.contains(&path)
        || EXPENSIVE_PREFIXES
            .iter()
            .any(|prefix| path.starts_with(prefix))
}

fn line_at(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

struct Walk<'a> {
    source: &'a str,
    functions: BTreeMap<String, &'a Function>,
    found: Vec<Finding>,
}

impl<'a> Walk<'a> {
    fn block(&mut self, block: &'a Block) {
        for statement in &block.statements {
            let line = statement
                .span
                .map_or(0, |[start, _]| line_at(self.source, start));

            match &statement.kind {
                StatementKind::Local { values, .. } => self.expressions(values, line),
                StatementKind::Assign { targets, values } => {
                    self.expressions(targets, line);
                    self.expressions(values, line);
                }
                StatementKind::Compound { target, value, .. } => {
                    self.expression(target, line);
                    self.expression(value, line);
                }
                StatementKind::Call { call } => self.expression(call, line),
                StatementKind::Do { body } | StatementKind::Class { body, .. } => self.block(body),
                StatementKind::While { condition, body }
                | StatementKind::Repeat { body, condition } => {
                    self.expression(condition, line);
                    self.block(body);
                }
                StatementKind::If {
                    branches,
                    otherwise,
                } => {
                    for branch in branches {
                        self.expression(&branch.condition, line);
                        self.block(&branch.body);
                    }

                    if let Some(otherwise) = otherwise {
                        self.block(otherwise);
                    }
                }
                StatementKind::NumericFor {
                    start,
                    finish,
                    step,
                    body,
                    ..
                } => {
                    self.expression(start, line);
                    self.expression(finish, line);

                    if let Some(step) = step {
                        self.expression(step, line);
                    }

                    self.block(body);
                }
                StatementKind::GenericFor { values, body, .. } => {
                    self.expressions(values, line);
                    self.block(body);
                }
                StatementKind::AsFor { list, body, .. } => {
                    self.expression(list, line);
                    self.block(body);
                }
                StatementKind::Function { function, .. } => self.block(&function.body),
                StatementKind::LocalFunction { name, function } => {
                    self.functions.insert(name.clone(), function);
                    self.block(&function.body);
                }
                StatementKind::Return { values } => self.expressions(values, line),
                StatementKind::Break
                | StatementKind::Continue
                | StatementKind::Goto { .. }
                | StatementKind::Label { .. } => {}
            }
        }
    }

    fn expressions(&mut self, expressions: &'a [Expression], line: usize) {
        for expression in expressions {
            self.expression(expression, line);
        }
    }

    fn expression(&mut self, expression: &'a Expression, line: usize) {
        match expression {
            Expression::Call {
                callee, arguments, ..
            } => {
                if let Some(registrar) =
                    dotted(callee).filter(|path| HOT_REGISTRARS.contains(&path.as_str()))
                {
                    for argument in arguments {
                        self.hot_callback(argument, &registrar, line);
                    }
                }

                self.expression(callee, line);
                self.expressions(arguments, line);
            }
            Expression::Method {
                object, arguments, ..
            } => {
                self.expression(object, line);
                self.expressions(arguments, line);
            }
            Expression::Function { function } => self.block(&function.body),
            Expression::Lambda { body, .. } => self.expression(body, line),
            Expression::Table { fields, .. } => self.fields(fields, line),
            Expression::Binary { left, right, .. } => {
                self.expression(left, line);
                self.expression(right, line);
            }
            Expression::Unary { operand, .. } => self.expression(operand, line),
            Expression::Paren { inner } => self.expression(inner, line),
            Expression::New { class, arguments } => {
                self.expression(class, line);
                self.expressions(arguments, line);
            }
            Expression::Member { object, .. } => self.expression(object, line),
            Expression::Index { object, key } => {
                self.expression(object, line);
                self.expression(key, line);
            }
            Expression::Interpolated { parts, .. } => {
                for part in parts {
                    if let Part::Value { value } = part {
                        self.expression(value, line);
                    }
                }
            }
            _ => {}
        }
    }

    fn fields(&mut self, fields: &'a [Field], line: usize) {
        for field in fields {
            match &field.kind {
                FieldKind::Positional { value } | FieldKind::Named { value, .. } => {
                    self.expression(value, line);
                }
                FieldKind::Keyed { key, value } => {
                    self.expression(key, line);
                    self.expression(value, line);
                }
            }
        }
    }

    fn hot_callback(&mut self, argument: &'a Expression, registrar: &str, line: usize) {
        let mut calls = Vec::new();

        match argument {
            Expression::Function { function } => {
                direct_calls_in_block(&function.body, self.source, &mut calls)
            }
            Expression::Lambda { body, .. } => direct_calls(body, line, &mut calls),
            Expression::Name { name } => {
                if let Some(function) = self.functions.get(name) {
                    direct_calls_in_block(&function.body, self.source, &mut calls);
                }
            }
            _ => {}
        }

        for (call_line, call) in calls {
            self.found.push(Finding {
                line: if call_line == 0 { line } else { call_line },
                call,
                registrar: registrar.to_owned(),
            });
        }
    }
}

fn direct_calls_in_block(block: &Block, source: &str, calls: &mut Vec<(usize, String)>) {
    for statement in &block.statements {
        let line = statement
            .span
            .map_or(0, |[start, _]| line_at(source, start));
        let mut each = |expression: &Expression| direct_calls(expression, line, calls);

        match &statement.kind {
            StatementKind::Local { values, .. } | StatementKind::Return { values } => {
                values.iter().for_each(&mut each);
            }
            StatementKind::Assign { targets, values } => {
                targets.iter().chain(values).for_each(&mut each);
            }
            StatementKind::Compound { target, value, .. } => {
                each(target);
                each(value);
            }
            StatementKind::Call { call } => each(call),
            StatementKind::Do { body } => direct_calls_in_block(body, source, calls),
            StatementKind::While { condition, body }
            | StatementKind::Repeat { body, condition } => {
                each(condition);
                direct_calls_in_block(body, source, calls);
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for branch in branches {
                    direct_calls(&branch.condition, line, calls);
                    direct_calls_in_block(&branch.body, source, calls);
                }

                if let Some(otherwise) = otherwise {
                    direct_calls_in_block(otherwise, source, calls);
                }
            }
            StatementKind::NumericFor {
                start,
                finish,
                step,
                body,
                ..
            } => {
                each(start);
                each(finish);
                step.iter().for_each(&mut each);
                direct_calls_in_block(body, source, calls);
            }
            StatementKind::GenericFor { values, body, .. } => {
                values.iter().for_each(&mut each);
                direct_calls_in_block(body, source, calls);
            }
            StatementKind::AsFor { list, body, .. } => {
                each(list);
                direct_calls_in_block(body, source, calls);
            }
            _ => {}
        }
    }
}

fn direct_calls(expression: &Expression, line: usize, calls: &mut Vec<(usize, String)>) {
    match expression {
        Expression::Call {
            callee, arguments, ..
        } => {
            if let Some(path) = dotted(callee).filter(|path| expensive(path)) {
                calls.push((line, path));
            }

            direct_calls(callee, line, calls);

            for argument in arguments {
                direct_calls(argument, line, calls);
            }
        }
        Expression::Method {
            object, arguments, ..
        } => {
            direct_calls(object, line, calls);

            for argument in arguments {
                direct_calls(argument, line, calls);
            }
        }
        Expression::Binary { left, right, .. } => {
            direct_calls(left, line, calls);
            direct_calls(right, line, calls);
        }
        Expression::Unary { operand, .. } => direct_calls(operand, line, calls),
        Expression::Paren { inner } => direct_calls(inner, line, calls),
        Expression::Member { object, .. } => direct_calls(object, line, calls),
        Expression::Index { object, key } => {
            direct_calls(object, line, calls);
            direct_calls(key, line, calls);
        }
        Expression::Table { fields, .. } => {
            for field in fields {
                match &field.kind {
                    FieldKind::Positional { value } | FieldKind::Named { value, .. } => {
                        direct_calls(value, line, calls);
                    }
                    FieldKind::Keyed { key, value } => {
                        direct_calls(key, line, calls);
                        direct_calls(value, line, calls);
                    }
                }
            }
        }
        Expression::Interpolated { parts, .. } => {
            for part in parts {
                if let Part::Value { value } = part {
                    direct_calls(value, line, calls);
                }
            }
        }
        _ => {}
    }
}

pub fn findings(source: &str) -> Vec<Finding> {
    let Ok(block) = crate::syntax::parse(source) else {
        return Vec::new();
    };
    let mut walk = Walk {
        source,
        functions: BTreeMap::new(),
        found: Vec::new(),
    };
    walk.block(&block);
    walk.found
}
