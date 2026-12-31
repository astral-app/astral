use std::collections::HashMap;

use crate::syntax::concrete::{self, Node};
use crate::syntax::tree::{Block, Expression, FieldKind, Function, Part, Statement, StatementKind};
use crate::syntax::{parse, print, print_expression};

use super::model::{Branch, Choice, FieldView, Flow, Input, Lane, Missing, ScopeValue, Step};
use super::sdk::{self, Param};
use super::text;
use super::words::{Vocabulary, humanize, last_segment, sentence, vocabulary};

const COMPARISONS: [(&str, &str); 7] = [
    ("==", "is"),
    ("~=", "is not"),
    ("!=", "is not"),
    ("<", "is less than"),
    (">", "is more than"),
    ("<=", "is at most"),
    (">=", "is at least"),
];

const LOGIC: [(&str, &str); 2] = [("and", "and also"), ("or", "or else")];
const SETUP_TITLE: &str = "When the plugin starts";

#[derive(Clone)]
struct Var {
    name: String,
    kind: Option<String>,
}

pub struct Reader<'a> {
    vocabulary: &'a Vocabulary,
    source: &'a str,
    line_starts: Vec<usize>,
    checks: HashMap<usize, Vec<usize>>,
    scopes: Vec<Vec<Var>>,
}

fn conditions(node: Node, found: &mut HashMap<usize, Vec<usize>>) {
    let condition = |node: Node| {
        node.child_by_field_name("condition")
            .map(|condition| condition.start_byte())
    };

    if matches!(
        node.kind(),
        "if_statement" | "while_statement" | "repeat_statement"
    ) {
        let alternatives = node
            .children()
            .filter(|child| child.kind() == "elseif_statement")
            .filter_map(condition);
        found.insert(
            node.start_byte(),
            condition(node).into_iter().chain(alternatives).collect(),
        );
    }

    for child in node.children() {
        conditions(child, found);
    }
}

pub fn read(source: &str) -> Result<Flow, String> {
    let block = parse(source)?;

    let mut checks = HashMap::new();
    conditions(concrete::parse(source).root_node(), &mut checks);

    let mut reader = Reader {
        vocabulary: vocabulary(),
        source,
        line_starts: core::iter::once(0)
            .chain(source.match_indices('\n').map(|(at, _)| at + 1))
            .collect(),
        checks,
        scopes: vec![Vec::new()],
    };

    Ok(reader.root(&block))
}

fn statement_pointer(block: &str, index: usize) -> String {
    format!("{block}/statements/{index}")
}

fn is_function(expression: &Expression) -> bool {
    matches!(expression, Expression::Function { .. })
}

fn table_has_function(expression: &Expression) -> bool {
    let Expression::Table { fields, .. } = expression else {
        return false;
    };

    fields.iter().any(|field| match &field.kind {
        FieldKind::Named { value, .. } => is_function(value),
        _ => false,
    })
}

fn starts_lane(expression: &Expression) -> bool {
    match expression {
        Expression::Call { arguments, .. } | Expression::Method { arguments, .. } => arguments
            .iter()
            .any(|argument| is_function(argument) || table_has_function(argument)),
        _ => false,
    }
}

fn lane_call(statement: &Statement) -> Option<(&Expression, &'static str, Option<&str>)> {
    match &statement.kind {
        StatementKind::Call { call } if starts_lane(call) => Some((call, "/call", None)),
        StatementKind::Local {
            bindings, values, ..
        } if bindings.len() == 1 && values.len() == 1 && starts_lane(&values[0]) => {
            Some((&values[0], "/values/0", Some(bindings[0].name.as_str())))
        }
        StatementKind::Assign { targets, values }
            if targets.len() == 1 && values.len() == 1 && starts_lane(&values[0]) =>
        {
            match &targets[0] {
                Expression::Name { name } => Some((&values[0], "/values/0", Some(name.as_str()))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn fill(template: &str, values: &[(String, String)]) -> String {
    let mut text = template.to_owned();

    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }

    text
}

fn dotted(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Name { name } => Some(name.clone()),
        Expression::Member { object, name, .. } => Some(format!("{}.{name}", dotted(object)?)),
        _ => None,
    }
}

fn quoted(text: &str) -> String {
    format!("“{text}”")
}

impl Reader<'_> {
    fn root(&mut self, block: &Block) -> Flow {
        let mut setup = Branch {
            label: String::new(),
            block: String::new(),
            end: block.statements.len(),
            ..Branch::default()
        };

        let mut lanes = Vec::new();

        for (index, statement) in block.statements.iter().enumerate() {
            let pointer = statement_pointer("", index);

            if let Some(lane) = self.lane(statement, &pointer) {
                lanes.push(lane);
                continue;
            }

            let step = self.step(statement, &pointer, index);
            setup.steps.push(step);
            self.declare(statement);
        }

        let mut all = vec![Lane {
            pointer: String::new(),
            kind: "setup",
            title: SETUP_TITLE.into(),
            category: "Start".into(),
            branches: vec![setup],
            ..Lane::default()
        }];
        all.extend(lanes);
        Flow { lanes: all }
    }

    fn lane(&mut self, statement: &Statement, pointer: &str) -> Option<Lane> {
        let code = self.statement_code(statement);

        match &statement.kind {
            StatementKind::LocalFunction { name, function } => {
                self.add_var(name, None);
                Some(Lane {
                    pointer: pointer.to_owned(),
                    kind: "reusable",
                    title: format!("Reusable steps: {}", humanize(name)),
                    category: "Reusable".into(),
                    saved_as: Some(name.clone()),
                    branches: vec![self.function_branch(
                        function,
                        &format!("{pointer}/function"),
                        "Steps",
                        "",
                    )],
                    code,
                    ..Lane::default()
                })
            }
            StatementKind::Function { name, function } if name.method.is_none() => {
                let joined = name.path.join(".");
                Some(Lane {
                    pointer: pointer.to_owned(),
                    kind: "reusable",
                    title: format!("Reusable steps: {}", humanize(&joined)),
                    category: "Reusable".into(),
                    saved_as: Some(joined),
                    branches: vec![self.function_branch(
                        function,
                        &format!("{pointer}/function"),
                        "Steps",
                        "",
                    )],
                    code,
                    ..Lane::default()
                })
            }
            _ => {
                let (call, suffix, saved_as) = lane_call(statement)?;
                let call_pointer = format!("{pointer}{suffix}");
                let (path, title_path) = self.call_path(call);
                let mut branches = Vec::new();
                let fields = self.call_fields(call, &call_pointer, path.as_deref(), &mut branches);
                let title = self.trigger_title(call, title_path.as_deref(), &fields);

                if let Some(name) = saved_as {
                    self.add_var(name, None);
                }

                Some(Lane {
                    pointer: pointer.to_owned(),
                    kind: "trigger",
                    title,
                    category: title_path
                        .as_deref()
                        .map(|path| self.vocabulary.words.category(path))
                        .unwrap_or_else(|| "Lua".into()),
                    fields,
                    saved_as: saved_as.map(str::to_owned),
                    branches,
                    code,
                })
            }
        }
    }

    fn trigger_title(&self, call: &Expression, path: Option<&str>, fields: &[FieldView]) -> String {
        let Some(path) = path else {
            return format!("When {} runs", self.friendly(call));
        };

        let arguments: Vec<(String, String)> = self.named_arguments(path, fields);

        match self.vocabulary.words.trigger(path) {
            Some(template) => fill(&template, &arguments),
            None => self.vocabulary.words.title(path),
        }
    }

    fn named_arguments(&self, path: &str, fields: &[FieldView]) -> Vec<(String, String)> {
        let params = self
            .vocabulary
            .sdk
            .function(path)
            .map(|function| function.params.clone())
            .unwrap_or_default();
        params
            .iter()
            .filter_map(|param| {
                let label = humanize(&param.name);
                fields
                    .iter()
                    .find(|field| field.label.eq_ignore_ascii_case(&label))
                    .map(|field| (param.name.clone(), field.text.clone()))
            })
            .collect()
    }

    fn function_branch(
        &mut self,
        function: &Function,
        pointer: &str,
        label: &str,
        kind: &str,
    ) -> Branch {
        let kinds = sdk::signature_params(kind);
        let inputs: Vec<Input> = function
            .parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let kind = kinds
                    .get(index)
                    .map(|param| param.kind.clone())
                    .or_else(|| parameter.hint.clone())
                    .unwrap_or_default();

                Input {
                    name: parameter.name.clone(),
                    label: humanize(&parameter.name),
                    kind,
                }
            })
            .collect();
        self.scopes.push(
            inputs
                .iter()
                .map(|input| Var {
                    name: input.name.clone(),
                    kind: (!input.kind.is_empty()).then(|| input.kind.clone()),
                })
                .collect(),
        );
        let mut branch = self.block(&function.body, &format!("{pointer}/body"), label);
        self.scopes.pop();
        branch.inputs = inputs;
        branch
    }

    fn block(&mut self, block: &Block, pointer: &str, label: &str) -> Branch {
        self.scopes.push(Vec::new());
        let mut steps = Vec::new();

        for (index, statement) in block.statements.iter().enumerate() {
            let step = self.step(statement, &statement_pointer(pointer, index), index);
            steps.push(step);
            self.declare(statement);
        }

        self.scopes.pop();

        Branch {
            label: label.to_owned(),
            block: pointer.to_owned(),
            end: block.statements.len(),
            steps,
            ..Branch::default()
        }
    }

    fn declare(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Local {
                bindings, values, ..
            } => {
                for (index, binding) in bindings.iter().enumerate() {
                    let kind = values.get(index).and_then(|value| self.type_of(value));
                    self.add_var(&binding.name, kind);
                }
            }
            StatementKind::LocalFunction { name, .. } => self.add_var(name, None),
            _ => {}
        }
    }

    fn add_var(&mut self, name: &str, kind: Option<String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(Var {
                name: name.to_owned(),
                kind,
            });
        }
    }

    fn var(&self, name: &str) -> Option<&Var> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.iter().rev())
            .find(|var| var.name == name)
    }

    fn type_of(&self, expression: &Expression) -> Option<String> {
        match expression {
            Expression::Name { name } => self.var(name).and_then(|var| var.kind.clone()),
            Expression::Call { .. } | Expression::Method { .. } => {
                let (path, _) = self.call_path(expression);
                self.vocabulary.sdk.function(&path?)?.returns.clone()
            }
            Expression::Member { object, name, .. } => {
                let class = self.type_of(object)?;
                let fields = self.vocabulary.sdk.class(&class)?;
                fields
                    .iter()
                    .find(|field| &field.name == name)
                    .map(|field| field.kind.clone())
            }
            Expression::Paren { inner } => self.type_of(inner),
            _ => None,
        }
    }

    fn call_path(&self, call: &Expression) -> (Option<String>, Option<String>) {
        match call {
            Expression::Call { callee, .. } => {
                let path = dotted(callee);
                let known = path
                    .clone()
                    .filter(|path| self.vocabulary.sdk.function(path).is_some());
                (known, path)
            }
            Expression::Method { object, name, .. } => {
                let class = self.type_of(object);
                let path = class.map(|class| format!("{}:{name}", class.trim_end_matches('?')));
                let known = path
                    .clone()
                    .filter(|path| self.vocabulary.sdk.function(path).is_some());
                (known.clone(), known.or(Some(name.clone())))
            }
            _ => (None, None),
        }
    }

    fn statement_code(&self, statement: &Statement) -> String {
        print(
            &Block {
                statements: vec![statement.clone()],
                comments_after: Vec::new(),
            },
            Some(self.source),
        )
        .trim_end()
        .to_owned()
    }

    fn scope_values(&self) -> Vec<ScopeValue> {
        let mut values: Vec<ScopeValue> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();

        for var in self
            .scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.iter().rev())
        {
            if !seen.insert(var.name.clone()) || var.name == "_" {
                continue;
            }

            values.push(ScopeValue {
                label: humanize(&var.name),
                code: var.name.clone(),
            });

            let Some(kind) = &var.kind else {
                continue;
            };

            for field in self.vocabulary.sdk.class(kind).into_iter().flatten() {
                values.push(ScopeValue {
                    label: format!("{} › {}", humanize(&var.name), humanize(&field.name)),
                    code: format!("{}.{}", var.name, field.name),
                });
            }

            for (path, function) in &self.vocabulary.sdk.functions {
                let Some(method) = path.strip_prefix(&format!("{}:", kind.trim_end_matches('?')))
                else {
                    continue;
                };

                if function.params.iter().any(|param| !param.optional) {
                    continue;
                }

                if let Some(template) = self.vocabulary.words.value(path) {
                    values.push(ScopeValue {
                        label: fill(&template, &[("object".into(), humanize(&var.name))]),
                        code: format!("{}:{method}()", var.name),
                    });
                }
            }
        }

        values.push(ScopeValue {
            label: "my user ID".into(),
            code: "astral.discord.me()".into(),
        });
        values
    }

    fn line(&self, at: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= at)
    }

    fn step(&mut self, statement: &Statement, pointer: &str, index: usize) -> Step {
        let [at, end] = statement.span.unwrap_or_default();

        let mut step = Step {
            pointer: pointer.to_owned(),
            index,
            at,
            lines: [self.line(at), self.line(end)],
            checks: self.checks.get(&at).cloned().unwrap_or_default(),
            kind: "code",
            title: "Lua".into(),
            category: "Lua".into(),
            values: self.scope_values(),
            code: self.statement_code(statement),
            ..Step::default()
        };

        match &statement.kind {
            StatementKind::Call { call } => {
                self.call_step(&mut step, call, &format!("{pointer}/call"))
            }
            StatementKind::Local {
                bindings, values, ..
            } if bindings.len() == 1 && values.len() <= 1 => {
                self.save_step(&mut step, &bindings[0].name, values.first(), pointer);
            }
            StatementKind::Assign { targets, values }
                if targets.len() == 1 && values.len() == 1 =>
            {
                step.kind = "change";
                step.category = "Logic".into();
                step.title = format!("Change {}", self.friendly(&targets[0]));
                step.fields = vec![self.field(
                    &values[0],
                    &format!("{pointer}/values/0"),
                    "New value",
                    "",
                    "",
                )];
            }
            StatementKind::Compound {
                operator,
                target,
                value,
            } => {
                step.kind = "change";
                step.category = "Logic".into();

                let verb = match operator.as_str() {
                    "+=" => "Add to",
                    "-=" => "Subtract from",
                    "*=" => "Multiply",
                    "/=" => "Divide",
                    "..=" => "Append to",
                    _ => "Update",
                };

                step.title = format!("{verb} {}", self.friendly(target));
                step.fields = vec![self.field(value, &format!("{pointer}/value"), "By", "", "")];
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                step.kind = "router";
                step.category = "Logic".into();
                step.title = "Check".into();

                for (number, branch) in branches.iter().enumerate() {
                    let branch_pointer = format!("{pointer}/branches/{number}");
                    let condition =
                        self.condition(&branch.condition, &format!("{branch_pointer}/condition"));
                    let label = if number == 0 { "If" } else { "Or if" };
                    let mut view =
                        self.block(&branch.body, &format!("{branch_pointer}/body"), label);
                    view.condition = Some(condition);
                    step.branches.push(view);
                }

                if let Some(otherwise) = otherwise {
                    step.branches.push(self.block(
                        otherwise,
                        &format!("{pointer}/otherwise"),
                        "Otherwise",
                    ));
                }

                step.summary = step
                    .branches
                    .first()
                    .and_then(|branch| branch.condition.as_ref())
                    .map(|condition| condition.text.clone())
                    .unwrap_or_default();
            }
            StatementKind::NumericFor {
                variable,
                start,
                finish,
                step: by,
                body,
            } => {
                step.kind = "loop";
                step.category = "Logic".into();
                step.title = "Repeat with a counter".into();
                step.fields = vec![
                    self.field(start, &format!("{pointer}/start"), "From", "number", ""),
                    self.field(finish, &format!("{pointer}/finish"), "To", "number", ""),
                ];

                if let Some(by) = by {
                    step.fields.push(self.field(
                        by,
                        &format!("{pointer}/step"),
                        "Step",
                        "number",
                        "",
                    ));
                }

                self.scopes.push(vec![Var {
                    name: variable.clone(),
                    kind: Some("number".into()),
                }]);
                let mut branch = self.block(body, &format!("{pointer}/body"), "Each time");
                self.scopes.pop();
                branch.inputs = vec![Input {
                    name: variable.clone(),
                    label: humanize(variable),
                    kind: "number".into(),
                }];
                step.summary = format!("{} to {}", step.fields[0].text, step.fields[1].text);
                step.branches.push(branch);
            }
            StatementKind::GenericFor {
                names,
                values,
                body,
            } => {
                step.kind = "loop";
                step.category = "Logic".into();
                step.title = "Repeat for each".into();
                step.fields = values
                    .iter()
                    .enumerate()
                    .map(|(number, value)| {
                        self.field(value, &format!("{pointer}/values/{number}"), "In", "", "")
                    })
                    .collect();
                step.summary = step
                    .fields
                    .first()
                    .map(|field| field.text.clone())
                    .unwrap_or_default();
                self.loop_branch(&mut step, names, body, pointer);
            }
            StatementKind::AsFor { list, name, body } => {
                step.kind = "loop";
                step.category = "Logic".into();
                step.title = "Repeat for each".into();
                step.fields = vec![self.field(list, &format!("{pointer}/list"), "In", "", "")];
                step.summary = step.fields[0].text.clone();
                self.loop_branch(&mut step, std::slice::from_ref(name), body, pointer);
            }
            StatementKind::While { condition, body } => {
                step.kind = "loop";
                step.category = "Logic".into();
                step.title = "Repeat while".into();
                let condition = self.condition(condition, &format!("{pointer}/condition"));
                step.summary = condition.text.clone();
                step.fields = vec![condition];
                step.branches
                    .push(self.block(body, &format!("{pointer}/body"), "Each time"));
            }
            StatementKind::Repeat { body, condition } => {
                step.kind = "loop";
                step.category = "Logic".into();
                step.title = "Repeat until".into();
                step.branches
                    .push(self.block(body, &format!("{pointer}/body"), "Each time"));
                let condition = self.condition(condition, &format!("{pointer}/condition"));
                step.summary = condition.text.clone();
                step.fields = vec![condition];
            }
            StatementKind::Return { values } => {
                step.kind = "finish";
                step.category = "Logic".into();

                step.title = if values.is_empty() {
                    "Stop here".into()
                } else {
                    "Finish with".into()
                };

                step.fields = values
                    .iter()
                    .enumerate()
                    .map(|(number, value)| {
                        self.field(
                            value,
                            &format!("{pointer}/values/{number}"),
                            "Result",
                            "",
                            "",
                        )
                    })
                    .collect();
                step.summary = step
                    .fields
                    .first()
                    .map(|field| field.text.clone())
                    .unwrap_or_default();
            }
            StatementKind::Break => {
                step.kind = "finish";
                step.category = "Logic".into();
                step.title = "Stop repeating".into();
            }
            StatementKind::Continue => {
                step.kind = "finish";
                step.category = "Logic".into();
                step.title = "Skip to the next round".into();
            }
            StatementKind::Do { body } => {
                step.kind = "group";
                step.category = "Logic".into();
                step.title = "Group".into();
                step.branches
                    .push(self.block(body, &format!("{pointer}/body"), "Steps"));
            }
            StatementKind::LocalFunction { name, function } => {
                step.kind = "group";
                step.category = "Reusable".into();
                step.title = format!("Reusable steps: {}", humanize(name));
                step.branches.push(self.function_branch(
                    function,
                    &format!("{pointer}/function"),
                    "Steps",
                    "",
                ));
            }
            _ => {}
        }

        step
    }

    fn loop_branch(&mut self, step: &mut Step, names: &[String], body: &Block, pointer: &str) {
        self.scopes.push(
            names
                .iter()
                .map(|name| Var {
                    name: name.clone(),
                    kind: None,
                })
                .collect(),
        );
        let mut branch = self.block(body, &format!("{pointer}/body"), "Each time");
        self.scopes.pop();
        branch.inputs = names
            .iter()
            .filter(|name| name.as_str() != "_")
            .map(|name| Input {
                name: name.clone(),
                label: humanize(name),
                kind: String::new(),
            })
            .collect();
        step.branches.push(branch);
    }

    fn save_step(
        &mut self,
        step: &mut Step,
        name: &str,
        value: Option<&Expression>,
        pointer: &str,
    ) {
        step.kind = "save";
        step.category = "Logic".into();

        let name_field = FieldView {
            pointer: format!("{pointer}/bindings/0/name"),
            label: "Name".into(),
            control: "name",
            text: name.to_owned(),
            code: name.to_owned(),
            ..FieldView::default()
        };

        let Some(value) = value else {
            step.title = format!("Make an empty {}", humanize(name));
            step.fields = vec![name_field];
            return;
        };

        let call_pointer = format!("{pointer}/values/0");
        let (path, _) = self.call_path(value);

        if let Some(path) =
            path.filter(|_| matches!(value, Expression::Call { .. } | Expression::Method { .. }))
        {
            self.call_step(step, value, &call_pointer);
            step.kind = "save";
            step.summary = format!("saved as {}", humanize(name));
            step.fields.insert(0, name_field);
            step.category = self.vocabulary.words.category(&path);
            return;
        }

        step.title = format!("Save as {}", humanize(name));
        step.fields = vec![
            name_field,
            self.field(value, &call_pointer, "Value", "", ""),
        ];
        step.summary = step.fields[1].text.clone();
    }

    fn call_step(&mut self, step: &mut Step, call: &Expression, pointer: &str) {
        let (path, title_path) = self.call_path(call);
        step.kind = "action";
        let mut branches = Vec::new();
        step.fields = self.call_fields(call, pointer, path.as_deref(), &mut branches);
        step.branches = branches;

        step.title = match (&path, &title_path, call) {
            (Some(path), _, _) => self.vocabulary.words.title(path),
            (None, Some(name), Expression::Call { .. }) if self.var(name).is_some() => {
                format!("Run {}", humanize(name))
            }
            (None, Some(name), _) => self.vocabulary.words.title(name),
            _ => "Run".into(),
        };

        if let Expression::Method { object, .. } = call
            && path.is_none()
        {
            step.title = format!("{} on {}", step.title, self.friendly(object));
        }

        step.category = path
            .as_deref()
            .or(title_path.as_deref())
            .map(|path| self.vocabulary.words.category(path))
            .unwrap_or_else(|| "Lua".into());
        step.summary = step
            .fields
            .iter()
            .filter(|field| field.control != "group")
            .take(2)
            .map(|field| field.text.clone())
            .collect::<Vec<_>>()
            .join(" · ");
    }

    fn call_fields(
        &mut self,
        call: &Expression,
        pointer: &str,
        path: Option<&str>,
        branches: &mut Vec<Branch>,
    ) -> Vec<FieldView> {
        let arguments = match call {
            Expression::Call { arguments, .. } | Expression::Method { arguments, .. } => arguments,
            _ => return Vec::new(),
        };

        let params: Vec<Param> = path
            .and_then(|path| self.vocabulary.sdk.function(path))
            .map(|function| function.params.clone())
            .unwrap_or_default();
        let mut fields = Vec::new();

        for (index, argument) in arguments.iter().enumerate() {
            let param = params.get(index);
            let label = param.map_or_else(
                || format!("Value {}", index + 1),
                |param| sentence(&humanize(&param.name)),
            );
            let kind = param.map(|param| param.kind.as_str()).unwrap_or_default();
            let note = param.map(|param| param.note.as_str()).unwrap_or_default();
            let argument_pointer = format!("{pointer}/arguments/{index}");

            if let Expression::Function { function } = argument {
                branches.push(self.function_branch(
                    function,
                    &format!("{argument_pointer}/function"),
                    &label,
                    kind,
                ));
                continue;
            }

            let mut field = if table_has_function(argument) {
                self.table_with_functions(argument, &argument_pointer, &label, kind, branches)
            } else {
                self.field(argument, &argument_pointer, &label, kind, note)
            };

            field.removable =
                param.is_some_and(|param| param.optional) && index + 1 == arguments.len();
            fields.push(field);
        }

        if let Some(param) = params.get(arguments.len()) {
            let mut extra = Missing {
                label: sentence(&humanize(&param.name)),
                note: param.note.clone(),
                mode: "argument",
                pointer: format!("{pointer}/arguments/{}", arguments.len()),
                lua: super::palette::default_value(&self.vocabulary.sdk, param),
            };

            if extra.lua == "nil" {
                extra.lua = "\"\"".into();
            }

            fields.push(FieldView {
                pointer: extra.pointer.clone(),
                label: extra.label.clone(),
                control: "absent",
                note: param.note.clone(),
                missing: vec![extra],
                ..FieldView::default()
            });
        }

        fields
    }

    fn table_with_functions(
        &mut self,
        table: &Expression,
        pointer: &str,
        label: &str,
        kind: &str,
        branches: &mut Vec<Branch>,
    ) -> FieldView {
        let mut view = self.field(table, pointer, label, kind, "");

        let Expression::Table { fields, .. } = table else {
            return view;
        };

        let class = self.vocabulary.sdk.class(kind).cloned().unwrap_or_default();

        for (index, field) in fields.iter().enumerate() {
            if let FieldKind::Named {
                name,
                value: Expression::Function { function },
                ..
            } = &field.kind
            {
                let param_kind = class
                    .iter()
                    .find(|param| &param.name == name)
                    .map(|param| param.kind.clone())
                    .unwrap_or_default();
                branches.push(self.function_branch(
                    function,
                    &format!("{pointer}/fields/{index}/value/function"),
                    &sentence(&humanize(name)),
                    &param_kind,
                ));
            }
        }

        view.fields.retain(|field| field.control != "steps");
        view
    }

    fn field(
        &mut self,
        expression: &Expression,
        pointer: &str,
        label: &str,
        kind: &str,
        note: &str,
    ) -> FieldView {
        let mut view = FieldView {
            pointer: pointer.to_owned(),
            label: label.to_owned(),
            control: "value",
            text: self.friendly(expression),
            code: print_expression(expression),
            note: note.to_owned(),
            ..FieldView::default()
        };

        match expression {
            Expression::String { .. } | Expression::Interpolated { .. } => {
                if let Some(parts) = text::parts(expression) {
                    let value = text::shown(&parts);
                    let colour = kind.contains("Color") || label.to_lowercase().contains("colo");
                    let plain = matches!(expression, Expression::String { .. });

                    view.control = if plain && colour && value.starts_with('#') {
                        "color"
                    } else {
                        "text"
                    };

                    view.parts = parts;
                    view.text = value;
                }
            }
            Expression::Number { text } => {
                view.control = "number";
                view.text = text.clone();
            }
            Expression::True | Expression::False => {
                view.control = "toggle";
                view.text = print_expression(expression);
            }
            Expression::Member { .. } => {
                if let Some(path) = dotted(expression) {
                    let parent = path
                        .rsplit_once('.')
                        .map(|(parent, _)| parent)
                        .unwrap_or_default();

                    if let Some(found) = self.vocabulary.sdk.enum_at(parent) {
                        view.control = "choice";
                        view.text = humanize(last_segment(&path));
                        view.choices = found
                            .members
                            .iter()
                            .map(|member| Choice {
                                label: humanize(member),
                                code: format!("{}.{member}", found.path),
                            })
                            .collect();
                    }
                }
            }
            Expression::Table { fields, .. } => self.group(&mut view, fields, pointer, kind),
            Expression::Function { .. } | Expression::Lambda { .. } => {
                view.control = "steps";
            }
            Expression::Binary { operator, .. }
                if COMPARISONS.iter().any(|(code, _)| code == operator) =>
            {
                return self.condition(expression, pointer).labelled(label, note);
            }
            Expression::Method { .. } | Expression::Call { .. } => {
                self.builder(&mut view, expression, pointer)
            }
            _ => {}
        }

        if let Some(found) = self.vocabulary.sdk.enumeration(kind)
            && view.control != "choice"
            && matches!(expression, Expression::String { .. })
        {
            view.control = "choice";
            view.choices = found
                .members
                .iter()
                .map(|member| Choice {
                    label: humanize(member),
                    code: format!("{}.{member}", found.path),
                })
                .collect();
        }

        view
    }

    fn group(
        &mut self,
        view: &mut FieldView,
        fields: &[crate::syntax::tree::Field],
        pointer: &str,
        kind: &str,
    ) {
        view.control = "group";
        let class = self.vocabulary.sdk.class(kind).cloned().unwrap_or_default();
        let mut present = Vec::new();

        for (index, field) in fields.iter().enumerate() {
            let value_pointer = format!("{pointer}/fields/{index}/value");

            let child = match &field.kind {
                FieldKind::Named { name, value, .. } => {
                    present.push(name.clone());
                    let param = class.iter().find(|param| &param.name == name);
                    let child_kind = param.map(|param| param.kind.clone()).unwrap_or_default();
                    let child_note = param.map(|param| param.note.clone()).unwrap_or_default();
                    let mut child = self.field(
                        value,
                        &value_pointer,
                        &sentence(&humanize(name)),
                        &child_kind,
                        &child_note,
                    );
                    child.pointer.clone_from(&value_pointer);
                    child
                }
                FieldKind::Positional { value } => self.field(
                    value,
                    &value_pointer,
                    &format!("Item {}", index + 1),
                    "",
                    "",
                ),
                FieldKind::Keyed { value, .. } => {
                    self.field(value, &value_pointer, "Entry", "", "")
                }
            };

            let mut child = child;
            child.removable = true;
            child.pointer = value_pointer;
            view.fields.push(child);
        }

        view.missing = class
            .iter()
            .filter(|param| !present.contains(&param.name) && !param.kind.starts_with("fun("))
            .map(|param| Missing {
                label: sentence(&humanize(&param.name)),
                note: param.note.clone(),
                mode: "field",
                pointer: format!("{pointer}/fields"),
                lua: format!(
                    "{} = {}",
                    param.name,
                    super::palette::default_value(&self.vocabulary.sdk, param)
                ),
            })
            .collect();

        view.text = if fields.is_empty() {
            "nothing".into()
        } else {
            view.fields
                .iter()
                .take(3)
                .map(|field| format!("{}: {}", field.label, field.text))
                .collect::<Vec<_>>()
                .join(", ")
        };
    }

    fn builder(&mut self, view: &mut FieldView, expression: &Expression, pointer: &str) {
        let mut chain = Vec::new();
        let mut current = expression;
        let mut current_pointer = pointer.to_owned();

        while let Expression::Method {
            object, arguments, ..
        } = current
        {
            let (path, _) = self.call_path(current);

            let Some(path) = path else {
                break;
            };

            if !matches!(
                object.as_ref(),
                Expression::Method { .. } | Expression::Call { .. }
            ) {
                break;
            }

            chain.push((path, arguments, current_pointer.clone()));
            current = object;
            current_pointer = format!("{current_pointer}/object");
        }

        let Expression::Call { .. } = current else {
            return;
        };

        let (Some(root), _) = self.call_path(current) else {
            return;
        };

        let Some(class) = self
            .vocabulary
            .sdk
            .function(&root)
            .and_then(|function| function.returns.clone())
        else {
            return;
        };

        if chain.is_empty()
            && !self
                .vocabulary
                .sdk
                .functions
                .keys()
                .any(|path| path.starts_with(&format!("{class}:")))
        {
            return;
        }

        view.control = "builder";
        let mut ignored = Vec::new();
        view.fields = self.call_fields(current, &current_pointer, Some(&root), &mut ignored);
        let mut used = Vec::new();

        for (path, arguments, modifier_pointer) in chain.iter().rev() {
            used.push(path.clone());
            let title = sentence(&self.vocabulary.words.title(path));

            let mut modifier = match arguments.first() {
                Some(argument) => {
                    let param = self
                        .vocabulary
                        .sdk
                        .function(path)
                        .and_then(|function| function.params.first().cloned());
                    let kind = param.map(|param| param.kind).unwrap_or_default();
                    self.field(
                        argument,
                        &format!("{modifier_pointer}/arguments/0"),
                        &title,
                        &kind,
                        "",
                    )
                }
                None => FieldView {
                    pointer: modifier_pointer.clone(),
                    label: title,
                    control: "flag",
                    text: "on".into(),
                    ..FieldView::default()
                },
            };

            modifier.removable = true;
            modifier.missing.push(Missing {
                label: "Remove".into(),
                mode: "unwrap",
                pointer: modifier_pointer.clone(),
                ..Missing::default()
            });
            view.fields.push(modifier);
        }

        let code = print_expression(expression);
        view.missing = self
            .vocabulary
            .sdk
            .functions
            .iter()
            .filter(|(path, _)| path.starts_with(&format!("{class}:")) && !used.contains(path))
            .filter(|(path, function)| {
                !path.ends_with(":build")
                    && !function
                        .params
                        .iter()
                        .any(|param| param.kind.starts_with("fun("))
            })
            .map(|(path, function)| {
                let arguments = function
                    .params
                    .iter()
                    .filter(|param| !param.optional)
                    .map(|param| super::palette::default_value(&self.vocabulary.sdk, param))
                    .collect::<Vec<_>>()
                    .join(", ");

                Missing {
                    label: sentence(&self.vocabulary.words.title(path)),
                    note: function.doc.clone(),
                    mode: "set",
                    pointer: pointer.to_owned(),
                    lua: format!("{code}:{}({arguments})", last_segment(path)),
                }
            })
            .collect();
    }

    fn condition(&mut self, expression: &Expression, pointer: &str) -> FieldView {
        let mut view = FieldView {
            pointer: pointer.to_owned(),
            label: "Condition".into(),
            control: "value",
            text: self.friendly(expression),
            code: print_expression(expression),
            ..FieldView::default()
        };

        match expression {
            Expression::Binary {
                operator,
                left,
                right,
            } => {
                let table: &[(&str, &str)] = if COMPARISONS.iter().any(|(code, _)| code == operator)
                {
                    &COMPARISONS
                } else if LOGIC.iter().any(|(code, _)| code == operator) {
                    &LOGIC
                } else {
                    return view;
                };

                let logic = table.len() == LOGIC.len();
                view.control = if logic { "logic" } else { "compare" };

                let left_view = if logic {
                    self.condition(left, &format!("{pointer}/left"))
                } else {
                    self.field(left, &format!("{pointer}/left"), "Value", "", "")
                };

                let right_view = if logic {
                    self.condition(right, &format!("{pointer}/right"))
                } else {
                    self.field(right, &format!("{pointer}/right"), "Compared with", "", "")
                };

                let operator_view = FieldView {
                    pointer: format!("{pointer}/operator"),
                    label: "Test".into(),
                    control: "operator",
                    text: table
                        .iter()
                        .find(|(code, _)| code == operator)
                        .map(|(_, words)| (*words).to_owned())
                        .unwrap_or_default(),
                    code: operator.clone(),
                    choices: table
                        .iter()
                        .filter(|(code, _)| *code != "!=" || operator == "!=")
                        .filter(|(code, _)| *code != "~=" || operator != "!=")
                        .map(|(code, words)| Choice {
                            label: (*words).to_owned(),
                            code: (*code).to_owned(),
                        })
                        .collect(),
                    ..FieldView::default()
                };

                view.fields = vec![left_view, operator_view, right_view];
            }
            Expression::Unary { operator, operand } if operator == "not" => {
                view.control = "not";
                view.fields = vec![self.condition(operand, &format!("{pointer}/operand"))];
            }
            _ => {}
        }

        view
    }

    pub fn friendly(&self, expression: &Expression) -> String {
        match expression {
            Expression::Nil => "nothing".into(),
            Expression::True => "yes".into(),
            Expression::False => "no".into(),
            Expression::Number { text } => text.clone(),
            Expression::String { text } => {
                quoted(&text::literal(text).unwrap_or_else(|| text.clone()))
            }
            Expression::Interpolated { parts, .. } => quoted(
                &parts
                    .iter()
                    .map(|part| match part {
                        Part::Text { text } => {
                            text::unescaped(text).unwrap_or_else(|| text.clone())
                        }
                        Part::Value { value, .. } => format!("[{}]", self.friendly(value)),
                    })
                    .collect::<String>(),
            ),
            Expression::Name { name } => humanize(name),
            Expression::Member { object, name, .. } => {
                if let Some(path) = dotted(expression)
                    && path.starts_with("astral.")
                {
                    return humanize(last_segment(&path));
                }

                format!("{} › {}", self.friendly(object), humanize(name))
            }
            Expression::Index { object, key } => {
                format!("{} › {}", self.friendly(object), self.friendly(key))
            }
            Expression::Paren { inner } => self.friendly(inner),
            Expression::Unary { operator, operand } => match operator.as_str() {
                "not" => format!("not {}", self.friendly(operand)),
                "#" => format!("the count of {}", self.friendly(operand)),
                "-" => format!("minus {}", self.friendly(operand)),
                _ => print_expression(expression),
            },
            Expression::Binary {
                operator,
                left,
                right,
            } => {
                let words = COMPARISONS
                    .iter()
                    .chain(LOGIC.iter())
                    .find(|(code, _)| code == operator)
                    .map(|(_, words)| (*words).to_owned())
                    .unwrap_or_else(|| {
                        match operator.as_str() {
                            "+" => "plus",
                            "-" => "minus",
                            "*" => "times",
                            "/" => "divided by",
                            "%" => "remainder after dividing by",
                            ".." => "followed by",
                            "??" => "or if missing",
                            other => other,
                        }
                        .to_owned()
                    });

                let words = if words == "and also" {
                    "and".into()
                } else if words == "or else" {
                    "or".into()
                } else {
                    words
                };

                format!("{} {words} {}", self.friendly(left), self.friendly(right))
            }
            Expression::Call { arguments, .. } | Expression::Method { arguments, .. } => {
                let (path, title_path) = self.call_path(expression);

                let object = match expression {
                    Expression::Method { object, .. } => self.friendly(object),
                    _ => String::new(),
                };

                if let Some(template) = path
                    .as_deref()
                    .and_then(|path| self.vocabulary.words.value(path))
                {
                    let params = path
                        .as_deref()
                        .and_then(|path| self.vocabulary.sdk.function(path))
                        .map(|function| function.params.clone())
                        .unwrap_or_default();
                    let mut values: Vec<(String, String)> = params
                        .iter()
                        .zip(arguments)
                        .map(|(param, argument)| (param.name.clone(), self.friendly(argument)))
                        .collect();
                    values.push(("object".into(), object));

                    if let Some(first) = arguments.first() {
                        values.push(("value".into(), self.friendly(first)));
                    }

                    return fill(&template, &values);
                }

                let name = title_path
                    .map(|path| humanize(last_segment(&path)))
                    .unwrap_or_else(|| "result".into());

                if object.is_empty() {
                    format!(
                        "{name} of {}",
                        arguments
                            .iter()
                            .map(|argument| self.friendly(argument))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                    .trim_end_matches(" of ")
                    .to_owned()
                } else {
                    format!("{object} › {name}")
                }
            }
            Expression::Table { fields, .. } if fields.is_empty() => "an empty list".into(),
            Expression::Table { .. } => "a table".into(),
            Expression::Function { .. } | Expression::Lambda { .. } => "steps".into(),
            _ => print_expression(expression),
        }
    }
}

trait Labelled {
    fn labelled(self, label: &str, note: &str) -> Self;
}

impl Labelled for FieldView {
    fn labelled(mut self, label: &str, note: &str) -> Self {
        label.clone_into(&mut self.label);
        note.clone_into(&mut self.note);
        self
    }
}
