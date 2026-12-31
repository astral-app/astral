use std::collections::{HashMap, HashSet};

use astral_lint::flow::text::literal;
use astral_lint::regex_source;
use astral_lint::suggest::{closest, question};
use astral_lint::syntax::concrete::Node;
use astral_pluto_vm::{pattern, values_in_format};

use super::model::{Part, Type};
use super::walk::{Walker, children_named, is_function, kind_of};
use super::{Function, Mistake, PatternUse};
use crate::analysis::{Span, Value};
use crate::library::members;

const KINDS: [&str; 8] = [
    "nil", "boolean", "number", "string", "table", "function", "thread", "userdata",
];

const LIBRARIES: [&str; 5] = ["string", "table", "math", "utf8", "coroutine"];

const PATTERN_READERS: [&str; 4] = [
    "string.find",
    "string.match",
    "string.gmatch",
    "string.gsub",
];

const COMPARISONS: [&str; 7] = ["==", "~=", "!=", "<", ">", "<=", ">="];
const EQUALITIES: [&str; 3] = ["==", "~=", "!="];
const LENGTHS: [&str; 3] = ["length", "size", "count"];
const PLAIN_FIND: usize = 3;

/// Things Discord gives one ID: a server and its @everyone role, a thread and the message it began with.
const SHARED_IDS: [[&str; 2]; 2] = [["Guild", "Role"], ["Channel", "Message"]];

/// What each local gets from where, for the ones that only get single values.
pub type Sources<'t> = HashMap<usize, Option<Vec<Node<'t>>>>;

pub fn collect_sources<'t>(
    node: Node<'t>,
    symbols: &HashMap<usize, usize>,
    found: &mut Sources<'t>,
) {
    let symbol_of = |name: Node| {
        symbols
            .get(&name.start_byte())
            .copied()
            .filter(|_| name.kind() == "identifier")
    };

    match node.kind() {
        "assignment_statement" => {
            let values = children_named(node, "expression_list")
                .map(|list| list.children_by_field_name("value"))
                .unwrap_or_default();
            let names = children_named(node, "variable_list")
                .map(|list| list.children_by_field_name("name"))
                .unwrap_or_default();

            for (index, name) in names.iter().enumerate() {
                let Some(symbol) = symbol_of(*name) else {
                    continue;
                };

                let known = found.entry(symbol).or_insert_with(|| Some(Vec::new()));

                match (values.get(index), known.as_mut()) {
                    (Some(value), Some(known)) => known.push(*value),
                    _ => *known = None,
                }
            }
        }
        "compound_assignment_statement" | "function_declaration" => {
            if let Some(symbol) = node.child_by_field_name("name").and_then(symbol_of) {
                found.insert(symbol, None);
            }
        }
        "for_numeric_clause" => {
            if let Some(symbol) = node.child_by_field_name("name").and_then(symbol_of) {
                found.insert(symbol, Some(Vec::new()));
            }
        }
        _ => {}
    }

    for child in node.named_children() {
        collect_sources(child, symbols, found);
    }
}

fn kinds(value: &Type) -> Option<HashSet<&'static str>> {
    value
        .is_known()
        .then(|| value.parts.iter().map(kind_of).collect::<Option<_>>())
        .flatten()
}

fn is_only(value: &Type, kind: &str) -> bool {
    kinds(value).is_some_and(|kinds| kinds.len() == 1 && kinds.contains(kind))
}

fn described(kind: &str) -> &str {
    match kind {
        "string" => "text",
        "boolean" => "true or false",
        "nil" => "nil",
        "number" => "a number",
        "table" => "a table",
        "function" => "a function",
        _ => "something else",
    }
}

fn thing(id: &str) -> String {
    match id {
        "Guild" => "server".to_owned(),
        _ => id.to_lowercase(),
    }
}

fn listed(kinds: &HashSet<&'static str>) -> String {
    let mut names: Vec<&str> = kinds.iter().map(|kind| described(kind)).collect();
    names.sort_unstable();
    names.join(" or ")
}

fn counted(count: usize) -> String {
    match count {
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}

fn unwrapped(mut node: Node) -> Node {
    while node.kind() == "parenthesized_expression"
        && let Some(inner) = node.named_children().first()
    {
        node = *inner;
    }

    node
}

pub(super) fn gives_many(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_call" | "vararg_expression" | "try_expression"
    )
}

fn needed(function: &Function) -> usize {
    function
        .names
        .iter()
        .zip(&function.parameters)
        .rposition(|(name, value)| name != "..." && !value.has_nil())
        .map_or(0, |last| last + 1)
}

/// What a regular expression that the phone cannot read is told about it.
fn regex_problem(source: &str) -> Option<String> {
    let (body, flags) = regex_source::split(source);

    if let Some(flag) = flags.chars().find(|flag| !"gimsu".contains(*flag)) {
        return Some(format!("regex has no flag '{flag}'"));
    }

    let error = regex::Regex::new(body).err()?.to_string();
    let reason = error.lines().last()?.trim_start_matches("error: ");

    Some(format!("this regex fails: {reason}"))
}

impl<'t> Walker<'_, 't> {
    fn mistake(&mut self, node: Node, message: String, fix: Option<String>) {
        let mistake = Mistake {
            span: Span {
                start: node.start_byte(),
                end: node.end_byte(),
            },
            message,
            fix,
        };

        if let Some(found) = &mut self.found
            && !found.mistakes.contains(&mistake)
        {
            found.mistakes.push(mistake);
        }
    }

    fn is_own_name(&self, node: Node) -> bool {
        self.symbols.contains_key(&node.start_byte())
    }

    /// Whether nothing but the code that was read can change what `node` is.
    fn is_sure(&self, node: Node<'t>, seen: &mut HashSet<usize>) -> bool {
        match node.kind() {
            "nil"
            | "true"
            | "false"
            | "number"
            | "string"
            | "interpolated_string"
            | "table_constructor"
            | "function_definition"
            | "lambda_expression" => true,
            "identifier" => {
                let Some(symbol) = self.symbols.get(&node.start_byte()) else {
                    return false;
                };

                if self.writes.elsewhere.contains(symbol) {
                    return false;
                }

                if self.analysis.symbols[*symbol].hint.is_some() || !seen.insert(*symbol) {
                    return true;
                }

                match self.sources.get(symbol) {
                    Some(Some(values)) => values.iter().all(|value| self.is_sure(*value, seen)),
                    _ => false,
                }
            }
            "parenthesized_expression" => node
                .named_children()
                .first()
                .is_some_and(|inner| self.is_sure(*inner, seen)),
            "binary_expression" => {
                let compares = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| COMPARISONS.contains(&self.text(operator)));

                compares
                    || ["left", "right"].iter().all(|side| {
                        node.child_by_field_name(side)
                            .is_some_and(|side| self.is_sure(side, seen))
                    })
            }
            "unary_expression" => {
                let negates = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| matches!(self.text(operator), "not" | "!"));

                negates
                    || node
                        .child_by_field_name("operand")
                        .is_some_and(|operand| self.is_sure(operand, seen))
            }
            "function_call" => {
                let Some(name) = node.child_by_field_name("name") else {
                    return false;
                };

                if name.kind() == "method_index_expression" {
                    return name
                        .child_by_field_name("table")
                        .is_some_and(|table| self.is_sure(table, seen));
                }

                let path = self.text(name);

                !self.is_own_name(name)
                    && !path.starts_with("astral.")
                    && self.library.builtin(path).is_some()
            }
            _ => false,
        }
    }

    pub(super) fn is_certain(&self, node: Node<'t>) -> bool {
        self.is_sure(node, &mut HashSet::new())
    }

    fn is_negation(&self, node: Node) -> bool {
        node.kind() == "unary_expression"
            && node
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(self.text(operator), "not" | "!"))
    }

    pub(super) fn check_comparison(
        &mut self,
        node: Node<'t>,
        sides: [(Node<'t>, &Type); 2],
        operator: &str,
    ) {
        if self.found.is_none() || !COMPARISONS.contains(&operator) {
            return;
        }

        let is_equality = EQUALITIES.contains(&operator);

        if is_equality
            && (self.check_negation(node, sides, operator)
                || self.check_kind_name(sides, operator)
                || self.check_new_value(node, sides, operator))
        {
            return;
        }

        let [(left, first), (right, second)] = sides;

        if is_equality && let Some((one, other)) = self.mixed_ids(first, second) {
            self.mistake(
                node,
                format!(
                    "this is always {}, because it compares the ID of a {one} with the ID of a {other}",
                    operator != "=="
                ),
                None,
            );
            return;
        }

        let kinds = |value: &Type| kinds(&self.library.opened(value));

        let (Some(one), Some(other)) = (kinds(first), kinds(second)) else {
            return;
        };

        let is_nil = |kinds: &HashSet<&str>| kinds.iter().all(|kind| *kind == "nil");

        if !one.is_disjoint(&other)
            || is_nil(&one)
            || is_nil(&other)
            || !self.is_certain(left)
            || !self.is_certain(right)
        {
            return;
        }

        let result = match operator {
            "==" => "is always false",
            "~=" | "!=" => "is always true",
            _ => "fails",
        };

        self.mistake(
            node,
            format!(
                "this {result}, because it compares {} with {}",
                listed(&one),
                listed(&other)
            ),
            None,
        );
    }

    /// `not a == b` compares `not a` with `b`.
    fn check_negation(
        &mut self,
        node: Node<'t>,
        [(left, _), (right, second)]: [(Node<'t>, &Type); 2],
        operator: &str,
    ) -> bool {
        let is_other =
            kinds(&self.library.opened(second)).is_some_and(|kinds| !kinds.contains("boolean"));

        if !self.is_negation(left) || !is_other || !self.is_certain(right) {
            return false;
        }

        let Some(operand) = left.child_by_field_name("operand") else {
            return false;
        };

        let opposite = if operator == "==" { "~=" } else { "==" };
        let meant = format!("{} {opposite} {}", self.text(operand), self.text(right));

        self.mistake(
            node,
            format!(
                "'not' only belongs to '{}' here, so this is always {}; write {meant}",
                self.text(operand),
                operator != "=="
            ),
            Some(meant),
        );
        true
    }

    /// `type(value) == "text"`.
    fn check_kind_name(&mut self, sides: [(Node<'t>, &Type); 2], operator: &str) -> bool {
        let [(left, _), (right, _)] = sides;

        for (tested, name) in [(left, right), (right, left)] {
            let asks_type = tested.kind() == "function_call"
                && tested
                    .child_by_field_name("name")
                    .is_some_and(|name| self.text(name) == "type" && !self.is_own_name(name));

            let Some(kind) = (name.kind() == "string")
                .then(|| literal(self.text(name)))
                .flatten()
                .filter(|kind| asks_type && !KINDS.contains(&kind.as_str()))
            else {
                continue;
            };

            let meant = closest(&kind, KINDS);
            let hint = meant.map(question).unwrap_or_default();
            let quote = &self.text(name)[..1];

            self.mistake(
                name,
                format!(
                    "type never gives '{kind}', so this is always {}{hint}",
                    operator != "=="
                ),
                meant
                    .filter(|_| quote != "[")
                    .map(|meant| format!("{quote}{meant}{quote}")),
            );
            return true;
        }

        false
    }

    /// `items == {}`.
    fn check_new_value(
        &mut self,
        node: Node<'t>,
        sides: [(Node<'t>, &Type); 2],
        operator: &str,
    ) -> bool {
        let is_new = |node: Node| node.kind() == "table_constructor" || is_function(node);
        let [(left, _), (right, _)] = sides;

        let Some((new, other)) = [(right, left), (left, right)]
            .into_iter()
            .find(|(side, _)| is_new(unwrapped(*side)))
        else {
            return false;
        };

        if self.source.contains("__eq") {
            return false;
        }

        let new = unwrapped(new);
        let is_empty = new.kind() == "table_constructor" && new.named_children().is_empty();

        let what = if is_function(new) {
            "function"
        } else {
            "table"
        };

        let hint = if is_empty {
            format!(
                "; write next({}) {} nil to see whether it is empty",
                self.text(other),
                if operator == "==" { "==" } else { "~=" }
            )
        } else {
            String::new()
        };

        self.mistake(
            node,
            format!(
                "this is always {}, because a new {what} only equals itself{hint}",
                operator != "=="
            ),
            None,
        );
        true
    }

    /// `if x == 1 or 2 then`.
    pub(super) fn check_condition(&mut self, node: Node<'t>) {
        if self.found.is_none() {
            return;
        }

        match node.kind() {
            "parenthesized_expression" => {
                for inner in node.named_children() {
                    self.check_condition(inner);
                }
            }
            "unary_expression" if self.is_negation(node) => {
                if let Some(operand) = node.child_by_field_name("operand") {
                    self.check_condition(operand);
                }
            }
            "binary_expression" => self.check_choice(node),
            _ => {}
        }
    }

    fn check_choice(&mut self, node: Node<'t>) {
        let (Some(left), Some(operator), Some(right)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("operator"),
            node.child_by_field_name("right"),
        ) else {
            return;
        };

        let operator = self.text(operator);

        if operator != "and" && operator != "or" {
            return;
        }

        if operator == "and" || !matches!(right.kind(), "number" | "string") {
            self.check_condition(left);
            self.check_condition(right);
            return;
        }

        let given = self.text(right);
        let meant = self
            .compared(left)
            .map(|compared| format!("{compared} == {given}"));
        let hint = meant
            .as_ref()
            .map(|meant| format!("; write or {meant}"))
            .unwrap_or_default();

        self.mistake(
            right,
            format!("this is always true, because {given} on its own counts as true{hint}"),
            meant,
        );
    }

    /// What the last comparison before `or` compares.
    fn compared(&self, node: Node<'t>) -> Option<&str> {
        let left = node.child_by_field_name("left")?;

        match self.text(node.child_by_field_name("operator")?) {
            "==" => Some(self.text(left)),
            "or" => node
                .child_by_field_name("right")
                .and_then(|right| self.compared(right))
                .or_else(|| self.compared(left)),
            _ => None,
        }
    }

    pub(super) fn check_keys(&mut self, table: Node<'t>) {
        if self.found.is_none() {
            return;
        }

        let mut seen = HashSet::new();

        for field in table.named_children() {
            let Some(name) = field
                .child_by_field_name("name")
                .filter(|_| field.kind() == "field")
            else {
                continue;
            };

            let is_computed = field.child(0).is_some_and(|first| first.kind() == "[");
            let written = self.text(name);

            let key = match name.kind() {
                "identifier" if !is_computed => written.to_owned(),
                "string" => match literal(written) {
                    Some(key) => key,
                    None => continue,
                },
                "number" => format!("[{written}]"),
                _ => continue,
            };

            if !seen.insert(key.clone()) {
                self.mistake(
                    name,
                    format!("this table already has '{key}', and only the last one stays"),
                    None,
                );
            }
        }
    }

    fn is_given(&self, path: &str) -> bool {
        self.source.match_indices(path).any(|(at, _)| {
            let before = self.source[..at].trim_end();
            let after = self.source[at + path.len()..].trim_start();

            before.ends_with("fn")
                || before.ends_with("function")
                || after.starts_with('=') && !after.starts_with("==")
        })
    }

    fn unknown_member(
        &mut self,
        library: &str,
        table: Node,
        name: Node,
        message: impl FnOnce(&str) -> String,
    ) {
        let written = self.text(name);

        if self.found.is_none()
            || members(library).any(|entry| entry.name() == written)
            || self.is_given(&format!("{library}.{written}"))
        {
            return;
        }

        if library == "string"
            && self.text(table) != library
            && (LENGTHS.contains(&written) || closest(written, LENGTHS).is_some())
        {
            let meant = format!("#{}", self.text(table));
            let message = format!("{}; write {meant} for its length", message(written));
            self.mistake(name, message, None);
            return;
        }

        let meant = closest(written, members(library).map(|entry| entry.name()));
        let hint = meant.map(question).unwrap_or_default();
        self.mistake(
            name,
            format!("{}{hint}", message(written)),
            meant.map(str::to_owned),
        );
    }

    /// The addon's own file that a variable holds.
    fn own_module(&self, node: Node) -> Option<String> {
        let symbol = self.symbols.get(&node.start_byte())?;

        match &self.analysis.symbols[*symbol].value {
            Value::Module(module) if !self.writes.elsewhere.contains(symbol) => {
                Some(module.clone())
            }
            _ => None,
        }
    }

    /// A field that another file of the addon neither has nor mentions.
    fn check_own_module(&mut self, table: Node<'t>, name: Node<'t>, base: &Type) {
        let [Part::Shape(fields)] = base.parts.as_slice() else {
            return;
        };

        let written = self.text(name);

        if self.found.is_none() || base.is_open || fields.contains_key(written) {
            return;
        }

        let known: Vec<String> = fields.keys().cloned().collect();
        let source = self
            .own_module(table)
            .and_then(|module| Some((self.modules.source(&module)?, module)));

        let Some((source, module)) = source else {
            return;
        };

        if !lists_its_fields(&source)
            || has_word(&source, written)
            || self.is_given(&format!("{}.{written}", self.text(table)))
        {
            return;
        }

        let meant = closest(written, known.iter().map(String::as_str));
        let hint = meant.map(question).unwrap_or_default();
        self.mistake(
            name,
            format!("{module} has no '{written}'{hint}"),
            meant.map(str::to_owned),
        );
    }

    /// A field or method of text, or of a library, that does not exist.
    pub(super) fn check_member(&mut self, table: Node<'t>, name: Node<'t>, base: &Type) {
        match base.parts.as_slice() {
            [Part::Library(path)] if LIBRARIES.contains(&&**path) => {
                let path = path.clone();
                self.unknown_member(&path, table, name, |written| {
                    format!("{path} has no '{written}'")
                });
            }
            _ if is_only(base, "string") && self.is_certain(table) => {
                let text = self.text(table);
                self.unknown_member("string", table, name, |written| {
                    format!("'{text}' is text, which has no '{written}'")
                });
            }
            [Part::Shape(_)] => self.check_own_module(table, name, base),
            _ => {}
        }
    }

    pub(super) fn check_call(&mut self, name: Node<'t>, callee: &Type, given: &[Node<'t>]) {
        if self.found.is_none() {
            return;
        }

        if self.text(name) == "regex.new"
            && let Some(problem) = given
                .first()
                .filter(|source| source.kind() == "string")
                .and_then(|source| literal(self.text(*source)))
                .and_then(|source| regex_problem(&source))
        {
            self.mistake(given[0], problem, None);
        }

        let [Part::Library(path)] = callee.parts.as_slice() else {
            return;
        };

        let is_method = name.kind() == "method_index_expression";
        let owner = name.child_by_field_name("table");

        let Some(function) = self.library.builtin(path).cloned() else {
            return;
        };

        if is_method && !owner.is_some_and(|owner| self.is_certain(owner)) {
            return;
        }

        let mut values: Vec<Node> = Vec::new();
        values.extend(owner.filter(|_| is_method).map(unwrapped));
        values.extend(given);

        if values.iter().any(|value| value.kind() == "named_argument") {
            return;
        }

        self.check_texts(path, &values);
        let count = given.len() + usize::from(is_method);
        let is_open = given.last().is_some_and(|last| gives_many(*last));
        let needed = needed(&function);

        if !is_open && count < needed {
            self.mistake(
                name,
                format!("{path} needs {}, but gets {count}", counted(needed)),
                None,
            );
        }
    }

    /// Arguments that don't fit the types that a function of another file declares.
    pub(super) fn check_arguments(
        &mut self,
        function: &Function,
        given: &[Node<'t>],
        values: &[Type],
    ) {
        if self.found.is_none() || values.len() != given.len() {
            return;
        }

        for (index, (argument, value)) in given.iter().zip(values).enumerate() {
            let expected = function.parameters.get(index);

            let (Some(expected), Some(name)) = (expected, function.names.get(index)) else {
                break;
            };

            let (Some(wanted), Some(found)) = (kinds(expected), kinds(value)) else {
                continue;
            };

            if let (true, Some(wanted), Some(found)) =
                (wanted.is_disjoint(&found), expected.label(), value.label())
            {
                let path = &function.name;
                let position = index + 1;
                self.mistake(
                    *argument,
                    format!("{path}: argument {position} '{name}' expects {wanted}, got {found}"),
                    None,
                );
            }
        }
    }

    /// An ID of one thing where the ID of another belongs, such as a channel's for a user's.
    pub(super) fn check_ids(
        &mut self,
        function: &Function,
        shift: usize,
        given: &[Node<'t>],
        values: &[Type],
    ) {
        if self.found.is_none() || values.len() != given.len() {
            return;
        }

        for (index, (argument, value)) in given.iter().zip(values).enumerate() {
            let place = index + shift;

            if let Some(wanted) = function.parameters.get(place)
                && let Some((wanted, found)) = self.mixed_ids(wanted, value)
                && let Some(name) = function.names.get(place)
            {
                self.mistake(
                    *argument,
                    format!(
                        "{}: '{name}' is the ID of a {wanted}, but this is the ID of a {found}",
                        function.name
                    ),
                    None,
                );
            }
        }
    }

    fn mixed_ids(&self, one: &Type, other: &Type) -> Option<(String, String)> {
        let one = self.library.id_kind(one)?;
        let other = self.library.id_kind(other)?;
        let is_shared = SHARED_IDS
            .iter()
            .any(|pair| pair.contains(&one.as_str()) && pair.contains(&other.as_str()));

        (one != other && !is_shared).then(|| (thing(&one), thing(&other)))
    }

    fn written(&self, values: &[Node], index: usize) -> Option<String> {
        values
            .get(index)
            .filter(|value| value.kind() == "string")
            .and_then(|value| literal(self.text(*value)))
    }

    /// Which text search a call is, also when nothing says that what it searches is a text.
    fn searches(&self, name: Node<'t>, callee: &Type) -> Option<&'static str> {
        let reader = |path: &str| PATTERN_READERS.iter().copied().find(|known| *known == path);

        if let [Part::Library(path)] = callee.parts.as_slice() {
            return reader(path);
        }

        let method = name
            .child_by_field_name("method")
            .filter(|_| !callee.is_known())?;
        reader(&format!("string.{}", self.text(method)))
    }

    /// The one text that a name always holds.
    fn text_of_name(&self, node: Node<'t>) -> Option<Node<'t>> {
        let symbol = self.symbols.get(&node.start_byte())?;

        if self.writes.elsewhere.contains(symbol) {
            return None;
        }

        match self.sources.get(symbol) {
            Some(Some(values)) => match values.as_slice() {
                [value] if value.kind() == "string" => Some(*value),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn note_pattern(&mut self, name: Node<'t>, callee: &Type, given: &[Node<'t>]) {
        if self.found.is_none() || given.iter().any(|one| one.kind() == "named_argument") {
            return;
        }

        let Some(path) = self.searches(name, callee) else {
            return;
        };

        let first = usize::from(name.kind() != "method_index_expression");
        let is_plain = path == "string.find"
            && given
                .get(first + PLAIN_FIND - 1)
                .is_some_and(|plain| !matches!(plain.kind(), "false" | "nil"));

        let Some(written) = given.get(first).copied().filter(|_| !is_plain) else {
            return;
        };

        let named = self.text_of_name(written);
        let source = named.unwrap_or(written);

        if source.kind() != "string" {
            return;
        }

        let Some(pattern) = literal(self.text(source)) else {
            return;
        };

        for node in [Some(written), named].into_iter().flatten() {
            let used = PatternUse {
                span: Span {
                    start: node.start_byte(),
                    end: node.end_byte(),
                },
                pattern: pattern.clone(),
                is_repeated: path == "string.gmatch",
            };

            if let Some(found) = &mut self.found
                && !found.patterns.contains(&used)
            {
                found.patterns.push(used);
            }
        }
    }

    fn check_texts(&mut self, path: &str, values: &[Node<'t>]) {
        if PATTERN_READERS.contains(&path)
            && (path != "string.find" || values.len() <= PLAIN_FIND)
            && let Some(written) = self.written(values, 1)
            && let Err(problem) = pattern::check(written.as_bytes())
        {
            self.mistake(values[1], format!("this pattern fails: {problem}"), None);
        }

        if path != "string.format" {
            return;
        }

        let Some(written) = self.written(values, 0) else {
            return;
        };

        let is_open = values.last().is_some_and(|last| gives_many(*last));
        let given = values.len() - 1;

        match values_in_format(written.as_bytes()) {
            Err(problem) => {
                self.mistake(values[0], format!("this format fails: {problem}"), None);
            }
            Ok(needed) if !is_open && given < needed => {
                let message = format!("this format needs {}, but gets {given}", counted(needed));
                self.mistake(values[0], message, None);
            }
            Ok(_) => {}
        }
    }
}

/// Whether a file names every field it gives, so none are added under a computed name.
fn lists_its_fields(source: &str) -> bool {
    let given = source
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("return "))
        .map_or("", str::trim);

    !["setmetatable", "rawset"]
        .iter()
        .any(|word| source.contains(word))
        && !source.contains(&format!("{given}["))
}

fn has_word(source: &str, word: &str) -> bool {
    let is_part = |character: char| character.is_alphanumeric() || character == '_';

    source.match_indices(word).any(|(at, _)| {
        !source[..at].ends_with(is_part) && !source[at + word.len()..].starts_with(is_part)
    })
}
