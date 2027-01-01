//! Follows what the API may not find into the code that uses it.

use std::collections::{HashMap, HashSet};

use crate::mask::code_mask;
use crate::syntax::parse;

use crate::syntax::tree::{Block, Expression, FieldKind, Function, Part, Statement, StatementKind};

const ARITHMETIC: [&str; 15] = [
    "+", "-", "*", "/", "//", "%", "^", "..", "<", ">", "<=", ">=", "&", "|", "<<",
];
const SHORT_CIRCUIT: [&str; 3] = ["and", "or", "??"];

#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub start: usize,
    pub end: usize,
    pub message: String,
}

/// What code does first with a value that can be missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    /// Reads or calculates with it, which stops the addon when it is missing.
    Needs,
    /// Looks at it, hands it on, or uses it only sometimes.
    Other,
}

/// Which parameters each function of the file needs, by the function's name.
type Needed = HashMap<String, Vec<bool>>;

struct Follower<'a> {
    name: &'a str,
    needed: &'a Needed,
}

fn is_named(expression: &Expression, wanted: &str) -> bool {
    match expression {
        Expression::Name { name } => name == wanted,
        Expression::Paren { inner } => is_named(inner, wanted),
        _ => false,
    }
}

impl Follower<'_> {
    fn is_it(&self, expression: &Expression) -> bool {
        is_named(expression, self.name)
    }

    /// The first use in parts that run one after the other.
    fn first<'e>(&self, parts: impl IntoIterator<Item = &'e Expression>) -> Option<Use> {
        parts.into_iter().find_map(|part| self.expression(part))
    }

    /// A use in code that does not always run tells nothing certain.
    fn sometimes(found: Option<Use>) -> Option<Use> {
        found.map(|_| Use::Other)
    }

    fn function(&self, function: &Function) -> Option<Use> {
        let hidden = function
            .parameters
            .iter()
            .any(|parameter| parameter.name == self.name);

        (!hidden).then(|| Self::sometimes(self.block(&function.body)))?
    }

    fn read_of(&self, object: &Expression) -> Option<Use> {
        if self.is_it(object) {
            return Some(Use::Needs);
        }

        self.expression(object)
    }

    fn call(&self, callee: &Expression, arguments: &[Expression]) -> Option<Use> {
        let needed = match callee {
            Expression::Name { name } => self.needed.get(name),
            _ => None,
        };

        self.read_of(callee).or_else(|| {
            arguments.iter().enumerate().find_map(|(index, argument)| {
                let needs = needed.and_then(|needed| needed.get(index)) == Some(&true);

                if needs && self.is_it(argument) {
                    return Some(Use::Needs);
                }

                self.expression(argument)
            })
        })
    }

    fn binary(&self, operator: &str, left: &Expression, right: &Expression) -> Option<Use> {
        if SHORT_CIRCUIT.contains(&operator) {
            return self
                .expression(left)
                .or_else(|| Self::sometimes(self.expression(right)));
        }

        if ARITHMETIC.contains(&operator) && (self.is_it(left) || self.is_it(right)) {
            return Some(Use::Needs);
        }

        self.first([left, right])
    }

    fn expression(&self, expression: &Expression) -> Option<Use> {
        match expression {
            Expression::Name { name } => (name == self.name).then_some(Use::Other),
            Expression::Member {
                object, safe: true, ..
            } => self.expression(object),
            Expression::Member { object, .. } => self.read_of(object),
            Expression::Index { object, key } => {
                self.read_of(object).or_else(|| self.expression(key))
            }
            Expression::Method {
                object, arguments, ..
            } => self.read_of(object).or_else(|| self.first(arguments)),
            Expression::Call {
                callee, arguments, ..
            } => self.call(callee, arguments),
            Expression::New { class, arguments } => {
                self.expression(class).or_else(|| self.first(arguments))
            }
            Expression::Binary {
                operator,
                left,
                right,
            } => self.binary(operator, left, right),
            Expression::Unary { operator, operand } => {
                if matches!(operator.as_str(), "-" | "#" | "~") && self.is_it(operand) {
                    return Some(Use::Needs);
                }

                self.expression(operand)
            }
            Expression::Paren { inner } => self.expression(inner),
            Expression::Table { fields, .. } => fields.iter().find_map(|field| match &field.kind {
                FieldKind::Positional { value } | FieldKind::Named { value, .. } => {
                    self.expression(value)
                }
                FieldKind::Keyed { key, value } => self.first([key, value]),
            }),
            Expression::Interpolated { parts, .. } => parts.iter().find_map(|part| match part {
                Part::Value { value, .. } => self.expression(value),
                Part::Text { .. } => None,
            }),
            Expression::Function { function } => self.function(function),
            Expression::Lambda { parameters, body } => {
                (!parameters.iter().any(|parameter| parameter == self.name))
                    .then(|| Self::sometimes(self.expression(body)))?
            }
            Expression::Code { text } => self.mentioned(text),
            _ => None,
        }
    }

    /// Code that is kept as text: any mention of the name counts as a look at it.
    fn mentioned(&self, text: &str) -> Option<Use> {
        code_mask(text)
            .split(|character: char| !character.is_alphanumeric() && character != '_')
            .any(|word| word == self.name)
            .then_some(Use::Other)
    }

    fn block(&self, block: &Block) -> Option<Use> {
        block
            .statements
            .iter()
            .find_map(|statement| self.statement(statement))
    }

    fn body(&self, names: &[String], body: &Block) -> Option<Use> {
        (!names.iter().any(|name| name == self.name)).then(|| Self::sometimes(self.block(body)))?
    }

    fn assignment(&self, targets: &[Expression], values: &[Expression]) -> Option<Use> {
        self.first(values).or_else(|| {
            targets.iter().find_map(|target| {
                if self.is_it(target) {
                    Some(Use::Other)
                } else {
                    self.expression(target)
                }
            })
        })
    }

    fn statement(&self, statement: &Statement) -> Option<Use> {
        match &statement.kind {
            StatementKind::Local {
                bindings,
                values,
                otherwise,
            } => self
                .first(values)
                .or_else(|| Self::sometimes(self.block(otherwise.as_ref()?)))
                .or_else(|| {
                    bindings
                        .iter()
                        .any(|binding| binding.name == self.name)
                        .then_some(Use::Other)
                }),
            StatementKind::Assign { targets, values } => self.assignment(targets, values),
            StatementKind::Compound {
                operator,
                target,
                value,
            } => self.expression(value).or_else(|| {
                if self.is_it(target) {
                    let fills = operator.starts_with("??") || operator.starts_with("or");

                    return Some(if fills { Use::Other } else { Use::Needs });
                }

                self.expression(target)
            }),
            StatementKind::Call { call } => self.expression(call),
            StatementKind::Do { body } => self.block(body),
            StatementKind::While { condition, body } => self
                .expression(condition)
                .or_else(|| Self::sometimes(self.block(body))),
            StatementKind::Repeat { body, condition } => {
                self.block(body).or_else(|| self.expression(condition))
            }
            StatementKind::If {
                branches,
                otherwise,
            } => self.branches(branches, otherwise.as_ref()),
            StatementKind::NumericFor {
                variable,
                start,
                finish,
                step,
                body,
            } => self
                .first([start, finish].into_iter().chain(step))
                .or_else(|| self.body(std::slice::from_ref(variable), body)),
            StatementKind::GenericFor {
                names,
                values,
                body,
            } => self.first(values).or_else(|| self.body(names, body)),
            StatementKind::AsFor { list, name, body } => self
                .expression(list)
                .or_else(|| self.body(std::slice::from_ref(name), body)),
            StatementKind::Function { function, .. }
            | StatementKind::LocalFunction { function, .. } => self.function(function),
            StatementKind::Class { body, .. } => Self::sometimes(self.block(body)),
            StatementKind::Return { values } => self.first(values),
            StatementKind::Code { text } => self.mentioned(text),
            _ => None,
        }
    }

    fn branches(
        &self,
        branches: &[crate::syntax::tree::Branch],
        otherwise: Option<&Block>,
    ) -> Option<Use> {
        let first = branches.first()?;

        self.expression(&first.condition).or_else(|| {
            let later = branches.iter().skip(1);

            Self::sometimes(
                self.first(later.map(|branch| &branch.condition))
                    .or_else(|| branches.iter().find_map(|branch| self.block(&branch.body)))
                    .or_else(|| self.block(otherwise?)),
            )
        })
    }
}

/// Every block of the file, the outermost first.
fn blocks<'t>(block: &'t Block, found: &mut Vec<&'t Block>) {
    found.push(block);

    for statement in &block.statements {
        walk_statement(statement, &mut |expression| {
            if let Expression::Function { function } = expression {
                blocks(&function.body, found);
            }
        });
        let mut inner = Vec::new();
        inner_blocks(&statement.kind, &mut inner);

        for block in inner {
            blocks(block, found);
        }
    }
}

fn inner_blocks<'t>(kind: &'t StatementKind, found: &mut Vec<&'t Block>) {
    match kind {
        StatementKind::Local { otherwise, .. } => found.extend(otherwise),
        StatementKind::Do { body }
        | StatementKind::While { body, .. }
        | StatementKind::Repeat { body, .. }
        | StatementKind::NumericFor { body, .. }
        | StatementKind::GenericFor { body, .. }
        | StatementKind::AsFor { body, .. }
        | StatementKind::Class { body, .. } => found.push(body),
        StatementKind::Function { function, .. }
        | StatementKind::LocalFunction { function, .. } => found.push(&function.body),
        StatementKind::If {
            branches,
            otherwise,
        } => {
            found.extend(branches.iter().map(|branch| &branch.body));
            found.extend(otherwise);
        }
        _ => {}
    }
}

fn expressions(kind: &StatementKind) -> Vec<&Expression> {
    match kind {
        StatementKind::Local { values, .. }
        | StatementKind::Return { values }
        | StatementKind::GenericFor { values, .. } => values.iter().collect(),
        StatementKind::Assign { targets, values } => targets.iter().chain(values).collect(),
        StatementKind::Compound { target, value, .. } => vec![target, value],
        StatementKind::Call { call } => vec![call],
        StatementKind::While { condition, .. } | StatementKind::Repeat { condition, .. } => {
            vec![condition]
        }
        StatementKind::If { branches, .. } => {
            branches.iter().map(|branch| &branch.condition).collect()
        }
        StatementKind::NumericFor {
            start,
            finish,
            step,
            ..
        } => [start, finish].into_iter().chain(step).collect(),
        StatementKind::AsFor { list, .. } => vec![list],
        _ => Vec::new(),
    }
}

/// Visits the expressions of a statement, but not those in its blocks or in functions written there.
fn walk_statement<'t>(statement: &'t Statement, visit: &mut impl FnMut(&'t Expression)) {
    for expression in expressions(&statement.kind) {
        walk(expression, visit);
    }
}

fn walk<'t>(expression: &'t Expression, visit: &mut impl FnMut(&'t Expression)) {
    visit(expression);

    match expression {
        Expression::Member { object, .. } => walk(object, visit),
        Expression::Index { object, key } => {
            walk(object, visit);
            walk(key, visit);
        }
        Expression::Method {
            object: first,
            arguments,
            ..
        }
        | Expression::Call {
            callee: first,
            arguments,
            ..
        }
        | Expression::New {
            class: first,
            arguments,
        } => {
            walk(first, visit);

            for argument in arguments {
                walk(argument, visit);
            }
        }
        Expression::Binary { left, right, .. } => {
            walk(left, visit);
            walk(right, visit);
        }
        Expression::Unary { operand: inner, .. }
        | Expression::Paren { inner }
        | Expression::Lambda { body: inner, .. } => walk(inner, visit),
        Expression::Table { fields, .. } => {
            for field in fields {
                match &field.kind {
                    FieldKind::Positional { value } | FieldKind::Named { value, .. } => {
                        walk(value, visit);
                    }
                    FieldKind::Keyed { key, value } => {
                        walk(key, visit);
                        walk(value, visit);
                    }
                }
            }
        }
        Expression::Interpolated { parts, .. } => {
            for part in parts {
                if let Part::Value { value, .. } = part {
                    walk(value, visit);
                }
            }
        }
        _ => {}
    }
}

fn dotted(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Name { name } => Some(name.clone()),
        Expression::Member { object, name, .. } => Some(format!("{}.{name}", dotted(object)?)),
        _ => None,
    }
}

struct File<'a> {
    source: &'a str,
    mask: String,
    blocks: Vec<&'a Block>,
    aliases: HashMap<&'a str, String>,
    needed: Needed,
    may_be_missing: &'a dyn Fn(&str) -> bool,
}

/// The functions with a name of their own that nothing else in the file has.
fn functions<'a>(blocks: &[&'a Block]) -> HashMap<&'a str, &'a Function> {
    let mut found = HashMap::new();
    let mut taken = HashSet::new();

    for statement in blocks.iter().flat_map(|block| &block.statements) {
        match &statement.kind {
            StatementKind::LocalFunction { name, function } => {
                if found.insert(name.as_str(), function).is_some() {
                    taken.insert(name.as_str());
                }
            }
            StatementKind::Local {
                bindings, values, ..
            } => {
                for binding in bindings {
                    if found.contains_key(binding.name.as_str()) {
                        taken.insert(binding.name.as_str());
                    }
                }

                if let ([binding], [Expression::Function { function }]) =
                    (bindings.as_slice(), values.as_slice())
                {
                    found.insert(&binding.name, function);
                }
            }
            StatementKind::Assign { targets, .. } => {
                taken.extend(targets.iter().filter_map(|target| match target {
                    Expression::Name { name } => Some(name.as_str()),
                    _ => None,
                }));
            }
            _ => {}
        }
    }

    found.retain(|name, _| !taken.contains(name));
    found
}

fn needed_by(functions: &HashMap<&str, &Function>) -> Needed {
    let mut needed = Needed::new();

    loop {
        let next: Needed = functions
            .iter()
            .map(|(name, function)| {
                let needs = function
                    .parameters
                    .iter()
                    .map(|parameter| {
                        let follower = Follower {
                            name: &parameter.name,
                            needed: &needed,
                        };

                        parameter.default.is_none()
                            && follower.block(&function.body) == Some(Use::Needs)
                    })
                    .collect();

                ((*name).to_owned(), needs)
            })
            .collect();

        if next == needed {
            return next;
        }

        needed = next;
    }
}

impl File<'_> {
    fn path(&self, callee: &Expression) -> Option<String> {
        let path = dotted(callee)?;
        let (first, rest) = path.split_once('.').unwrap_or((&path, ""));

        match self.aliases.get(first) {
            Some(whole) if rest.is_empty() => Some(whole.clone()),
            Some(whole) => Some(format!("{whole}.{rest}")),
            None => Some(path),
        }
    }

    /// The API function whose answer this is, when it may find nothing.
    fn missing_from(&self, expression: &Expression) -> Option<String> {
        match expression {
            Expression::Paren { inner } => self.missing_from(inner),
            Expression::Call { callee, .. } => {
                let path = self.path(callee)?;
                let inside = path.strip_prefix("astral.")?;

                (self.may_be_missing)(inside).then_some(path)
            }
            _ => None,
        }
    }

    fn finding(&self, statement: &Statement, at: &str, message: String) -> Option<Finding> {
        let [from, to] = statement.span?;
        let start = from + word_in(&self.mask[from..to], at)?;

        Some(Finding {
            start,
            end: start + at.len(),
            message,
        })
    }

    fn kept_in_variables(&self, found: &mut Vec<Finding>) {
        for block in &self.blocks {
            for (index, statement) in block.statements.iter().enumerate() {
                let StatementKind::Local {
                    bindings,
                    values,
                    otherwise: None,
                } = &statement.kind
                else {
                    continue;
                };
                let (Some(binding), [value]) = (bindings.first(), values.as_slice()) else {
                    continue;
                };
                let Some(path) = self.missing_from(value) else {
                    continue;
                };
                let follower = Follower {
                    name: &binding.name,
                    needed: &self.needed,
                };
                let used = block.statements[index + 1..]
                    .iter()
                    .find_map(|later| Some((later, follower.statement(later)?)));

                if let Some((later, Use::Needs)) = used {
                    let name = &binding.name;
                    found.extend(self.finding(later, name, format!(
                        "`{path}` may find nothing, and this needs `{name}`. Check it first, or read it with `{name}?.`"
                    )));
                }
            }
        }
    }

    fn used_at_once(&self, found: &mut Vec<Finding>) {
        for statement in self.blocks.iter().flat_map(|block| &block.statements) {
            walk_statement(statement, &mut |expression| match expression {
                Expression::Call {
                    callee, arguments, ..
                } => {
                    let Expression::Name { name } = &**callee else {
                        return;
                    };
                    let Some(needed) = self.needed.get(name) else {
                        return;
                    };

                    for (argument, needs) in arguments.iter().zip(needed) {
                        if let (true, Some(path)) = (*needs, self.missing_from(argument)) {
                            found.extend(self.finding(statement, name, format!(
                                "`{path}` may find nothing, and `{name}` needs it. Check it first, or read it with `?.` in `{name}`"
                            )));
                        }
                    }
                }
                Expression::Member {
                    object,
                    safe: false,
                    name,
                } => {
                    if let Some(path) = self.missing_from(object) {
                        found.extend(self.finding(
                            statement,
                            name,
                            format!("`{path}` may find nothing. Read the answer with `?.{name}`"),
                        ));
                    }
                }
                _ => {}
            });
        }
    }
}

fn word_in(text: &str, word: &str) -> Option<usize> {
    let is_part =
        |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let bytes = text.as_bytes();

    text.match_indices(word)
        .map(|(start, _)| start)
        .find(|start| {
            let before = start.checked_sub(1).and_then(|before| bytes.get(before));

            !is_part(before) && !is_part(bytes.get(start + word.len()))
        })
}

/// Where a value that the API may not find is used as if it were always there, also by the file's own functions.
pub fn findings(source: &str, may_be_missing: &dyn Fn(&str) -> bool) -> Vec<Finding> {
    let Ok(tree) = parse(source) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    blocks(&tree, &mut all);
    let aliases = tree
        .statements
        .iter()
        .filter_map(|statement| match &statement.kind {
            StatementKind::Local {
                bindings, values, ..
            } => match (bindings.as_slice(), values.as_slice()) {
                ([binding], [value]) => {
                    let path = dotted(value)?;

                    path.starts_with("astral.")
                        .then_some((binding.name.as_str(), path))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    let file = File {
        source,
        mask: code_mask(source),
        needed: needed_by(&functions(&all)),
        blocks: all,
        aliases,
        may_be_missing,
    };
    let mut found = Vec::new();
    file.kept_in_variables(&mut found);
    file.used_at_once(&mut found);
    found.sort_by_key(|finding| finding.start);
    found.dedup();
    debug_assert!(found.iter().all(|finding| finding.end <= file.source.len()));

    found
}
