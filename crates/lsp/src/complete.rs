use std::collections::BTreeMap;

use crate::analysis::{Analysis, Symbol, SymbolKind, Value, analyse};

use crate::infer::{
    Function, Part, ReadModule, Type, alone, builtin, module, record_fields, type_at,
};

use crate::library::{self, GLOBALS, KEYWORDS, members, methods};
use crate::{ApiEntry, completions};
use astral_lint::choices::starts_value;
use astral_lint::language::TYPE_NAMES;
use astral_lint::syntax::concrete::{Node, Token, TokenKind, Tree, parse, tokens};

const SETTINGS_PREFIX: &str = "astral.settings.";
const TRANSLATE: &str = "astral.i18n.t";
const REQUIRE: &str = "require";
const PERMISSIONS: &str = "astral.Permission";

const NAMES_FOLLOW: [&str; 9] = [
    "local", "fn", "function", "for", "goto", "record", "class", "enum", "global",
];

const SCOPES: [&str; 8] = [
    "chunk",
    "block",
    "function_definition",
    "function_declaration",
    "method_declaration",
    "lambda_expression",
    "for_statement",
    "match_arm",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Function,
    Method,
    Field,
    Variable,
    Module,
    Enum,
    Value,
    Keyword,
    Type,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub kind: Kind,
    pub detail: String,
    pub doc: String,
}

/// What a plugin's other files offer.
pub struct Around<'a> {
    pub entries: &'a BTreeMap<String, ApiEntry>,
    pub settings: &'a dyn Fn() -> Vec<String>,
    pub texts: &'a dyn Fn() -> Vec<(String, String)>,
    pub modules: &'a dyn Fn() -> Vec<String>,
    pub module: &'a dyn Fn(&str) -> Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Help {
    pub name: String,
    pub parameters: Vec<String>,
    pub returns: String,
    pub doc: String,
    pub active: usize,
}

fn suggestion(label: &str, kind: Kind, detail: impl Into<String>) -> Suggestion {
    Suggestion {
        label: label.to_owned(),
        kind,
        detail: detail.into(),
        doc: String::new(),
    }
}

fn from_entry(entry: &ApiEntry) -> Suggestion {
    Suggestion {
        label: entry.name().to_owned(),
        kind: match entry.kind {
            "function" => Kind::Function,
            "enum" => Kind::Enum,
            "value" => Kind::Value,
            "table" => Kind::Module,
            _ => Kind::Field,
        },
        detail: entry.detail.clone(),
        doc: entry.doc.clone(),
    }
}

struct Source<'t> {
    text: &'t str,
    tokens: Vec<Token>,
    comments: Vec<Token>,
}

impl<'t> Source<'t> {
    fn new(text: &'t str) -> Self {
        let (comments, tokens) = tokens(text)
            .into_iter()
            .filter(|token| token.kind != TokenKind::End)
            .partition(|token| token.kind == TokenKind::Comment);

        Self {
            text,
            tokens,
            comments,
        }
    }

    fn is_in_comment(&self, offset: usize) -> bool {
        self.comments
            .iter()
            .any(|comment| comment.start < offset && offset <= comment.end)
    }

    fn slice(&self, index: usize) -> &'t str {
        let token = self.tokens[index];
        &self.text[token.start..token.end]
    }

    /// How many tokens end at or before `offset`.
    fn before(&self, offset: usize) -> usize {
        self.tokens.partition_point(|token| token.end <= offset)
    }

    /// Where the name that ends with the token at `last` starts, as in `astral.i18n.t`.
    fn path_start(&self, last: usize) -> Option<usize> {
        let is_name = |index: usize| self.tokens[index].kind == TokenKind::Name;
        let mut start = Some(last).filter(|last| is_name(*last))?;

        while start >= 2 && matches!(self.slice(start - 1), "." | "?." | ":") && is_name(start - 2)
        {
            start -= 2;
        }

        Some(start)
    }

    /// The name of the function that the token at `last` ends, with a local name for part of the API spelled out.
    fn path(&self, last: usize) -> Option<String> {
        let start = self.path_start(last)?;
        let first = self.slice(start);
        let rest = &self.text[self.tokens[start].end..self.tokens[last].end];
        let analysis = analyse(self.text);
        let alias = analysis
            .symbol_at(self.tokens[start].start)
            .and_then(|symbol| analysis.alias_of(symbol));

        Some(format!("{}{rest}", alias.unwrap_or(first)))
    }

    /// The open `(` around the tokens before `end`, and how many arguments come before the last.
    fn open_call(&self, end: usize) -> Option<(usize, usize)> {
        let mut depth = 0usize;
        let mut blocks = 0usize;
        let mut commas = 0;

        for index in (0..end).rev() {
            match self.slice(index) {
                "end" if self.tokens[index].kind == TokenKind::Keyword => blocks += 1,
                "function" | "fn" | "if" | "do" if blocks > 0 => blocks -= 1,
                "function" | "fn" | "do" | "then" | "return" if depth == 0 => return None,
                _ if self.tokens[index].kind != TokenKind::Symbol => {}
                ")" | "}" | "]" => depth += 1,
                "(" if depth == 0 => return Some((index, commas)),
                "{" | "[" if depth == 0 => return None,
                "(" | "{" | "[" => depth -= 1,
                "," if depth == 0 && blocks == 0 => commas += 1,
                _ => {}
            }
        }

        None
    }

    /// The `{` around the tokens before `end`, when the next thing in it can be a field's name.
    fn open_table(&self, end: usize) -> Option<usize> {
        if !matches!(self.slice(end.checked_sub(1)?), "{" | "," | ";") {
            return None;
        }

        let mut depth = 0usize;

        for index in (0..end).rev() {
            if self.tokens[index].kind != TokenKind::Symbol {
                continue;
            }

            match self.slice(index) {
                ")" | "}" | "]" => depth += 1,
                "{" if depth == 0 => return Some(index),
                "(" | "[" if depth == 0 => return None,
                "(" | "{" | "[" => depth -= 1,
                _ => {}
            }
        }

        None
    }
}

fn detail_of(value: &Type) -> String {
    match value.parts.iter().find_map(|part| match part {
        Part::Function(function) => Some(function),
        _ => None,
    }) {
        Some(function) => format!("({})", parameters_of(function).join(", ")),
        None => value.label().unwrap_or_default(),
    }
}

fn typed(name: &str, value: &Type) -> Suggestion {
    let is_function = value
        .parts
        .iter()
        .any(|part| matches!(part, Part::Function(_) | Part::Own(_)));

    let kind = if is_function {
        Kind::Method
    } else {
        Kind::Field
    };

    suggestion(name, kind, detail_of(value))
}

/// The fields a file gives the table `symbol`, wherever it does so.
fn assigned(analysis: &Analysis, symbol: usize) -> Vec<Suggestion> {
    analysis
        .fields
        .iter()
        .filter(|field| field.assigns && field.table == Some(symbol))
        .map(|field| suggestion(&field.field, Kind::Field, ""))
        .collect()
}

fn of_module(name: &str, around: &Around) -> Vec<Suggestion> {
    let Some(module) = module(name, around.module) else {
        return Vec::new();
    };

    of_type(module.value(), false, "", around)
}

/// The types that a file shares, for a place where a type stands: `user: users.`.
fn shared_types(name: &str, around: &Around) -> Vec<Suggestion> {
    module(name, around.module)
        .map(|module| {
            module
                .type_names()
                .map(|name| suggestion(name, Kind::Type, "type"))
                .collect()
        })
        .unwrap_or_default()
}

fn of_type(value: &Type, calls: bool, source: &str, around: &Around) -> Vec<Suggestion> {
    let mut found = Vec::new();

    for part in &value.parts {
        match part {
            Part::Named(class) => found.extend(
                crate::infer::class_members(class)
                    .chain(record_fields(source, class, around.module))
                    .map(|(name, value)| typed(&name, &value)),
            ),
            Part::Namespace(path) => found.extend(
                completions(around.entries, &format!("{path}."))
                    .into_iter()
                    .map(from_entry),
            ),
            Part::Shape(fields) => {
                found.extend(fields.iter().map(|(name, value)| typed(name, value)));
            }
            Part::Library(name) => found.extend(members(name).map(from_entry)),
            Part::String if calls => found.extend(library_methods("string")),
            _ => {}
        }

        if calls
            && matches!(
                part,
                Part::List(_) | Part::Map(..) | Part::Shape(_) | Part::Table
            )
        {
            found.extend(library_methods("table"));
        }
    }

    if calls {
        found.retain(|item| matches!(item.kind, Kind::Method | Kind::Function));
    }

    found
}

fn library_methods(library: &str) -> impl Iterator<Item = Suggestion> {
    methods(library).map(|entry| Suggestion {
        kind: Kind::Method,
        ..from_entry(entry)
    })
}

/// The file that the name before `end` holds, where a type stands: `user: users.`.
fn typed_module(source: &Source, text: &str, end: usize) -> Option<String> {
    let name = end.checked_sub(1)?;
    let is_type = name > 0 && source.slice(name - 1) == ":";
    let analysis = is_type.then(|| analyse(text))?;
    let symbol = analysis.symbol_at(source.tokens[name].start)?;

    analysis.module_of(symbol).map(str::to_owned)
}

/// The members of what stands before the `.` or `:` that starts at `separator`.
/// The choices that `.` offers where a value starts: names that mean the same in every enum.
fn short_choices(around: &Around) -> Vec<Suggestion> {
    let mut choices: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();

    for (path, entry) in around.entries {
        if let Some((owner, member)) = path.rsplit_once('.')
            && owner != PERMISSIONS
            && around
                .entries
                .get(owner)
                .is_some_and(|entry| entry.kind == "enum")
        {
            choices
                .entry(member)
                .or_default()
                .push((owner, &entry.detail));
        }
    }

    choices
        .into_iter()
        .filter(|(_, meanings)| meanings.iter().all(|(_, value)| *value == meanings[0].1))
        .map(|(member, meanings)| {
            let owners: Vec<&str> = meanings.into_iter().map(|(owner, _)| owner).collect();
            suggestion(member, Kind::Value, owners.join(", "))
        })
        .collect()
}

fn after_separator(
    source: &Source,
    separator: Token,
    rest: usize,
    around: &Around,
) -> Vec<Suggestion> {
    let text = source.text;
    let calls = text[separator.start..separator.end].ends_with(':');
    let without = format!("{}{}", &text[..separator.start], &text[rest..]);
    let receiver = without[..separator.start].trim_end().len();
    let mut found = type_at(&without, around.module, receiver)
        .map(|value| of_type(&value, calls, &without, around))
        .unwrap_or_default();
    let last = source.before(separator.start);

    if let Some(module) = typed_module(source, &without, last) {
        return shared_types(&module, around);
    }

    let Some(name) = last
        .checked_sub(1)
        .filter(|last| source.path_start(*last) == Some(*last))
    else {
        return found;
    };

    let analysis = analyse(&without);

    if let Some(symbol) = analysis.symbol_at(source.tokens[name].start) {
        found.extend(assigned(&analysis, symbol));

        if let Some(module) = analysis.module_of(symbol) {
            found.extend(of_module(module, around));
        }
    }

    found
}

/// Where a scope starts and ends, or no end for one that isn't closed yet.
fn range_of(scope: Node) -> (usize, Option<usize>) {
    let from = scope.start_byte();

    if scope.kind() == "chunk" {
        return (0, None);
    }

    if scope.kind() == "block" {
        let Some(holder) = scope.parent().filter(|holder| holder.kind() != "chunk") else {
            return (0, None);
        };

        let after = holder
            .children()
            .find(|child| child.start_byte() >= scope.end_byte() && !child.is_missing());

        return (from, after.map(|after| after.start_byte()));
    }

    let is_open = scope
        .children()
        .last()
        .is_some_and(|last| last.is_missing());

    (from, (!is_open).then_some(scope.end_byte()))
}

fn scope_of(tree: Node, definition: usize) -> Option<(usize, Option<usize>)> {
    let mut node = deepest(tree, definition)?;

    if node.field_name() == Some("name")
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == "function_declaration")
    {
        node = node.parent()?;
    }

    while let Some(parent) = node.parent() {
        if SCOPES.contains(&parent.kind()) {
            return Some(range_of(parent));
        }

        node = parent;
    }

    None
}

fn deepest(node: Node, offset: usize) -> Option<Node> {
    if !(node.start_byte()..node.end_byte()).contains(&offset) {
        return None;
    }

    node.children()
        .find_map(|child| deepest(child, offset))
        .or(Some(node))
}

/// The local names of a file with the code that each can be used in.
pub struct Visible {
    tree: Tree,
    analysis: Analysis,
}

impl Visible {
    pub fn of(text: &str) -> Self {
        Self {
            tree: parse(text),
            analysis: analyse(text),
        }
    }

    /// The symbols that can be used from `start` to `offset`, the last one first.
    fn symbols(&self, start: usize, offset: usize) -> impl Iterator<Item = &Symbol> {
        self.analysis
            .symbols
            .iter()
            .rev()
            .filter(|symbol| !symbol.name.starts_with(['{', '[']))
            .filter(move |symbol| symbol.definition.end < start)
            .filter(move |symbol| {
                scope_of(self.tree.root_node(), symbol.definition.start)
                    .is_some_and(|(from, to)| from <= start && to.is_none_or(|to| offset <= to))
            })
    }

    pub fn names_at(&self, offset: usize) -> Vec<String> {
        self.symbols(offset, offset)
            .map(|symbol| symbol.name.clone())
            .collect()
    }
}

fn locals(text: &str, start: usize, offset: usize) -> Vec<Suggestion> {
    Visible::of(text)
        .symbols(start, offset)
        .map(|symbol| {
            let is_function =
                symbol.kind == SymbolKind::Function || matches!(symbol.value, Value::Function(_));

            let kind = if is_function {
                Kind::Function
            } else if matches!(symbol.value, Value::Module(_)) {
                Kind::Module
            } else {
                Kind::Variable
            };

            let detail = match (&symbol.value, &symbol.hint) {
                (Value::Function(parameters), _) => format!("({})", parameters.join(", ")),
                (_, Some(hint)) => hint.clone(),
                _ => String::new(),
            };

            suggestion(&symbol.name, kind, detail)
        })
        .collect()
}

fn records(text: &str) -> Vec<Suggestion> {
    fn collect(node: Node, text: &str, found: &mut Vec<Suggestion>) {
        let word = match node.kind() {
            "record_declaration" => Some("record"),
            "type_statement" => Some("type"),
            _ => None,
        };

        if let Some(word) = word
            && let Some(name) = node.child_by_field_name("name")
        {
            let name = &text[name.start_byte()..name.end_byte()];
            found.push(suggestion(name, Kind::Type, word));
        }

        for child in node.children() {
            collect(child, text, found);
        }
    }

    let mut found = Vec::new();
    collect(parse(text).root_node(), text, &mut found);
    found
}

fn words(source: &Source, start: usize, offset: usize, around: &Around) -> Vec<Suggestion> {
    let text = source.text;
    let mut found = locals(text, start, offset);
    found.extend(records(text));
    found.extend(around.entries.get("astral").map(from_entry));
    found.extend(
        GLOBALS
            .iter()
            .map(|name| match library::entries().get(*name) {
                Some(entry) => from_entry(entry),
                None => suggestion(name, Kind::Module, "global"),
            }),
    );
    found.extend(
        KEYWORDS
            .iter()
            .map(|word| suggestion(word, Kind::Keyword, "keyword")),
    );

    found
}

fn in_string(source: &Source, string: usize, around: &Around) -> Vec<Suggestion> {
    let opened = string.checked_sub(1).map(|before| {
        if source.slice(before) == "(" {
            before.checked_sub(1)
        } else {
            Some(before)
        }
    });

    let Some(path) = opened.flatten().and_then(|callee| source.path(callee)) else {
        return Vec::new();
    };

    if path == TRANSLATE {
        return (around.texts)()
            .into_iter()
            .map(|(key, text)| suggestion(&key, Kind::Text, text))
            .collect();
    }

    if path == REQUIRE {
        return (around.modules)()
            .iter()
            .map(|name| suggestion(name, Kind::Module, ""))
            .collect();
    }

    if path
        .strip_prefix(SETTINGS_PREFIX)
        .is_some_and(crate::settings_keys::uses_key)
    {
        return (around.settings)()
            .iter()
            .map(|key| suggestion(key, Kind::Text, "setting"))
            .collect();
    }

    Vec::new()
}

fn word_length(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        .count()
}

/// What can be written at `offset`, also in a line that isn't finished.
pub fn suggestions(text: &str, offset: usize, around: &Around) -> Vec<Suggestion> {
    let source = Source::new(text);

    if source.is_in_comment(offset) {
        return Vec::new();
    }

    let mut end = source.before(offset);

    if let Some(token) = source.tokens.get(end)
        && token.start < offset
        && token.kind != TokenKind::Name
        && token.kind != TokenKind::Keyword
        && token.kind != TokenKind::Symbol
    {
        return if token.kind == TokenKind::QuotedString {
            in_string(&source, end, around)
        } else {
            Vec::new()
        };
    }

    if end > 0
        && source.tokens[end - 1].kind == TokenKind::QuotedString
        && source.tokens[end - 1].end == offset
        && !source.tokens[end - 1].closed
    {
        return in_string(&source, end - 1, around);
    }

    let start = offset
        - text[..offset]
            .bytes()
            .rev()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
    let rest = offset + word_length(&text[offset..]);

    if text[start..].starts_with(|first: char| first.is_ascii_digit()) && start < offset {
        return Vec::new();
    }

    end = source.before(start);

    let Some(last) = end.checked_sub(1) else {
        return unique(words(&source, start, offset, around));
    };

    let previous = source.slice(last);

    if matches!(previous, "." | "?." | ":" | "?:") && source.tokens[last].kind == TokenKind::Symbol
    {
        let dot = source.tokens[last];
        let is_choice = last
            .checked_sub(1)
            .is_some_and(|before| starts_value(text, source.tokens[before], dot));

        return if is_choice {
            short_choices(around)
        } else {
            unique(after_separator(&source, dot, rest, around))
        };
    }

    if NAMES_FOLLOW.contains(&previous) && start < offset || previous == "::" {
        return Vec::new();
    }

    if previous == "is" && last > 0 {
        let names = TYPE_NAMES
            .iter()
            .map(|name| suggestion(name, Kind::Type, "type"));

        return unique(names.chain(records(text)).collect());
    }

    let mut found = Vec::new();

    if let Some(table) = source.open_table(end)
        && let Some(name) = table.checked_sub(1)
        && source.tokens[name].kind == TokenKind::Name
    {
        found.extend(
            record_fields(text, source.slice(name), around.module)
                .map(|(name, value)| typed(&name, &value)),
        );
    }

    if !found.is_empty() {
        return unique(found);
    }

    found.extend(words(&source, start, offset, around));
    unique(found)
}

fn unique(found: Vec<Suggestion>) -> Vec<Suggestion> {
    let mut known: BTreeMap<String, usize> = BTreeMap::new();
    let mut kept: Vec<Suggestion> = Vec::new();

    for item in found {
        match known.get(&item.label) {
            Some(index) if kept[*index].detail.is_empty() && kept[*index].kind == Kind::Field => {
                kept[*index] = item;
            }
            Some(_) => {}
            None => {
                known.insert(item.label.clone(), kept.len());
                kept.push(item);
            }
        }
    }

    kept
}

fn parameters_of(function: &Function) -> Vec<String> {
    function
        .names
        .iter()
        .enumerate()
        .map(
            |(index, name)| match function.parameters.get(index).and_then(Type::label) {
                Some(label) => format!("{name}: {label}"),
                None => name.clone(),
            },
        )
        .collect()
}

fn own_function(text: &str, start: usize) -> Option<Vec<String>> {
    fn find(node: Node, start: usize) -> Option<Node> {
        if node.start_byte() == start && node.child_by_field_name("parameters").is_some() {
            return Some(node);
        }

        node.children()
            .filter(|child| (child.start_byte()..child.end_byte()).contains(&start))
            .find_map(|child| find(child, start))
    }

    let tree = parse(text);
    let parameters = find(tree.root_node(), start)?.child_by_field_name("parameters")?;

    Some(
        parameters
            .named_children()
            .into_iter()
            .map(|parameter| text[parameter.start_byte()..parameter.end_byte()].to_owned())
            .collect(),
    )
}

/// The function or library of Pluto itself that the name at `offset` stands for.
pub fn builtin_at(text: &str, offset: usize) -> Option<&'static ApiEntry> {
    let end = offset + word_length(&text[offset..]);

    type_at(text, &alone, end)?
        .parts
        .iter()
        .find_map(|part| match part {
            Part::Library(path) => library::entries().get(&**path),
            _ => None,
        })
}

fn builtin_help(path: &str, is_method: bool, active: usize) -> Option<Help> {
    let function = builtin(path)?;
    let entry = library::entries().get(path)?;

    Some(Help {
        name: path.to_owned(),
        parameters: parameters_of(&function)
            .into_iter()
            .skip(usize::from(is_method))
            .collect(),
        returns: returns_of(&function),
        doc: entry.doc.clone(),
        active,
    })
}

fn returns_of(function: &Function) -> String {
    function
        .returns
        .iter()
        .filter_map(Type::label)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The parameters of the call around `offset`, and which of them is being written.
pub fn help(
    text: &str,
    offset: usize,
    entries: &BTreeMap<String, ApiEntry>,
    modules: ReadModule,
) -> Option<Help> {
    let source = Source::new(text);
    let (open, active) = source.open_call(source.before(offset))?;
    let callee = open.checked_sub(1)?;
    let end = source.tokens[callee].end;
    let line = text[offset..]
        .find('\n')
        .map_or("", |at| &text[offset + at..]);
    let finished = format!("{}(){line}", &text[..source.tokens[open].start]);
    let value = type_at(&finished, modules, end)?;
    let is_method = callee
        .checked_sub(1)
        .is_some_and(|before| matches!(source.slice(before), ":" | "?:"));
    let written = source
        .path_start(callee)
        .map(|start| text[source.tokens[start].start..end].to_owned())
        .unwrap_or_default();

    value.parts.iter().find_map(|part| match part {
        Part::Function(function) if !function.name.is_empty() => {
            let entry = entries.get(&function.name);

            Some(Help {
                name: function.name.clone(),
                parameters: parameters_of(function),
                returns: returns_of(function),
                doc: entry.map(|entry| entry.doc.clone()).unwrap_or_default(),
                active,
            })
        }
        Part::Library(path) => builtin_help(path, is_method, active),
        Part::Own(start) => Some(Help {
            name: written.clone(),
            parameters: own_function(&finished, *start)?,
            returns: String::new(),
            doc: String::new(),
            active,
        }),
        _ => None,
    })
}
