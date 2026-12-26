use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::model::{Function, Given, Part, Type};

const DEEPEST_NAME: usize = 8;
const SNOWFLAKE: &str = "astral.Snowflake";

#[derive(Default)]
pub struct Library {
    classes: HashMap<String, BTreeMap<String, Type>>,
    parents: HashMap<String, String>,
    aliases: HashMap<String, Type>,
    values: HashMap<String, Type>,
    enums: HashMap<String, String>,
    /// The enums that have a member with a name.
    choices: HashMap<String, Vec<String>>,
}

struct Reader<'t> {
    rest: &'t str,
}

fn is_name(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '.')
}

impl<'t> Reader<'t> {
    fn eat(&mut self, token: &str) -> bool {
        let trimmed = self.rest.trim_start();

        if let Some(rest) = trimmed.strip_prefix(token) {
            self.rest = rest;
            return true;
        }

        false
    }

    fn name(&mut self) -> &'t str {
        let trimmed = self.rest.trim_start();
        let end = trimmed
            .find(|character| !is_name(character))
            .unwrap_or(trimmed.len());
        let (name, rest) = trimmed.split_at(end);
        self.rest = rest;
        name
    }

    fn union(&mut self) -> Type {
        let mut found = Type::default();

        loop {
            found = found.join(&self.one());

            if !self.eat("|") {
                return found;
            }
        }
    }

    fn one(&mut self) -> Type {
        let mut found = self.plain();

        loop {
            if self.rest.starts_with("[]") {
                self.rest = &self.rest[2..];
                found = Part::List(Rc::new(found)).into();
            } else if self.rest.starts_with('?') {
                self.rest = &self.rest[1..];
                found.add(Part::Nil(None));
            } else {
                return found;
            }
        }
    }

    fn quoted(&mut self, quote: char) -> Type {
        self.rest = self.rest.split_once(quote).map_or("", |(_, rest)| rest);
        Part::String.into()
    }

    fn plain(&mut self) -> Type {
        if self.eat("(") {
            let inner = self.union();
            self.eat(")");
            return inner;
        }

        if self.eat("{") {
            return self.fields();
        }

        if self.eat("\"") {
            return self.quoted('"');
        }

        if self.eat("'") {
            return self.quoted('\'');
        }

        match self.name() {
            "" => Type::unknown(),
            "fun" if self.rest.starts_with('(') => self.function(),
            "table" if self.rest.starts_with('<') => {
                self.eat("<");
                let key = self.union();
                self.eat(",");
                let value = self.union();
                self.eat(">");
                Part::Map(Rc::new(key), Rc::new(value)).into()
            }
            name => named(name),
        }
    }

    fn fields(&mut self) -> Type {
        let mut fields = BTreeMap::new();

        while !self.eat("}") && !self.rest.trim().is_empty() {
            if self.eat("[") {
                let key = self.union();
                self.eat("]");
                self.eat(":");
                let value = self.union();
                self.eat("}");
                return Part::Map(Rc::new(key), Rc::new(value)).into();
            }

            let before = self.rest.len();
            let name = self.name();
            let is_optional = self.eat("?");

            if !self.eat(":") {
                return Part::Table.into();
            }

            let mut value = self.union();

            if is_optional {
                value.add(Part::Nil(None));
            }

            fields.insert(name.to_owned(), value.with_origin(name));
            self.eat(",");

            if self.rest.len() == before {
                return Part::Table.into();
            }
        }

        Part::Shape(Rc::new(fields)).into()
    }

    fn function(&mut self) -> Type {
        let mut names = Vec::new();
        let mut parameters = Vec::new();
        self.eat("(");

        while !self.eat(")") && !self.rest.trim().is_empty() {
            let before = self.rest.len();

            if self.eat("...") {
                if self.eat(":") {
                    self.union();
                }

                self.eat(",");
                continue;
            }

            names.push(self.name().to_owned());
            let is_optional = self.eat("?");

            let mut value = if self.eat(":") {
                self.union()
            } else {
                Type::unknown()
            };

            if is_optional {
                value.add(Part::Nil(None));
            }

            parameters.push(value);
            self.eat(",");

            if self.rest.len() == before {
                break;
            }
        }

        let mut returns = Vec::new();

        if self.eat(":") {
            returns.push(self.union());

            while self.eat(",") {
                returns.push(self.union());
            }
        }

        Part::Function(Rc::new(Function {
            name: String::new(),
            names,
            parameters,
            returns,
            gives_more: false,
            is_from_file: false,
        }))
        .into()
    }
}

fn named(name: &str) -> Type {
    match name {
        "any" | "unknown" => Type::unknown(),
        "T" | "R" | "K" | "V" => Type::unknown().standing_for(Given::Named(name.into())),
        "nil" | "void" => Type::nil(),
        "boolean" | "bool" => Type::boolean(),
        "true" => Part::True.into(),
        "false" => Part::False.into(),
        "integer" | "int" => Part::Integer.into(),
        "number" | "float" => Part::Number.into(),
        "string" => Part::String.into(),
        "thread" => Part::Thread.into(),
        "table" => Part::Table.into(),
        "function" => Part::Function(Rc::default()).into(),
        name if name.parse::<f64>().is_ok() => Part::Number.into(),
        name => Part::Named(name.into()).into(),
    }
}

pub fn annotation(text: &str) -> Type {
    Reader { rest: text }.union()
}

pub fn hint(text: &str) -> Type {
    let text = text.trim();

    match text.strip_prefix('?') {
        Some(rest) => annotation(rest).join(&Type::nil()),
        None => annotation(text),
    }
}

#[derive(Default)]
struct Notes {
    parameters: Vec<(String, Type)>,
    returns: Vec<Type>,
    value: Option<Type>,
    gives_more: bool,
}

fn field(line: &str) -> Option<(String, Type)> {
    let (name, rest) = line.trim().split_once(char::is_whitespace)?;
    let (name, is_optional) = name
        .strip_suffix('?')
        .map_or((name, false), |name| (name, true));
    let mut value = annotation(rest);

    if is_optional {
        value.add(Part::Nil(None));
    }

    Some((name.to_owned(), value))
}

impl Notes {
    fn function(&self, name: String, listed: &str) -> Type {
        let names: Vec<String> = listed
            .split(',')
            .map(str::trim)
            .filter(|listed| !listed.is_empty())
            .map(str::to_owned)
            .collect();
        let parameters = names
            .iter()
            .map(|listed| {
                self.parameters
                    .iter()
                    .find(|(name, _)| name == listed)
                    .map_or_else(Type::unknown, |(_, value)| value.clone())
            })
            .collect();
        let is_single = self.returns.len() == 1;
        let returns = self
            .returns
            .iter()
            .map(|value| {
                if is_single {
                    value.with_origin(&name)
                } else {
                    value.clone()
                }
            })
            .collect();

        Part::Function(Rc::new(Function {
            name,
            names,
            parameters,
            returns,
            gives_more: self.gives_more,
            is_from_file: false,
        }))
        .into()
    }
}

fn assigned_name(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once(" = ")?;
    let name = name.strip_prefix("local ").unwrap_or(name);

    name.chars().all(is_name).then_some((name, value.trim()))
}

impl Library {
    pub fn read(sources: &[&str]) -> Self {
        let mut library = Self::default();
        let mut notes = Notes::default();
        let mut class: Option<String> = None;
        let mut listing: Option<String> = None;
        let mut alias: Option<String> = None;
        let mut locals: HashMap<String, String> = HashMap::new();

        for line in sources.iter().flat_map(|source| source.lines()) {
            if let Some(rest) = line.strip_prefix("---@class ") {
                let (name, parent) = rest
                    .split_once(':')
                    .map_or((rest, None), |(name, parent)| (name, Some(parent)));
                let name = name.split_whitespace().next().unwrap_or_default();

                if let Some(parent) = parent {
                    library
                        .parents
                        .insert(name.to_owned(), parent.trim().to_owned());
                }

                library.classes.entry(name.to_owned()).or_default();
                class = Some(name.to_owned());
            } else if let Some(rest) = line.strip_prefix("---@enum ") {
                library.aliases.insert(
                    rest.trim().to_owned(),
                    Type::from(Part::String).join(&Part::Integer.into()),
                );
                class = Some(rest.trim().to_owned());
            } else if let Some(rest) = line.strip_prefix("---@alias ") {
                let (name, value) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));

                let value = if value.is_empty() {
                    Type::default()
                } else {
                    annotation(value)
                };

                library.aliases.insert(name.to_owned(), value);
                alias = Some(name.to_owned());
            } else if let Some(rest) = line.strip_prefix("---|") {
                if let Some(known) = alias
                    .as_ref()
                    .and_then(|name| library.aliases.get_mut(name))
                {
                    *known = std::mem::take(known).join(&annotation(rest));
                }
            } else if let Some(rest) = line.strip_prefix("---@field ") {
                if let (Some(class), Some((name, value))) = (&class, field(rest)) {
                    let value = value.with_origin(&format!("{class}.{name}"));
                    library
                        .classes
                        .entry(class.clone())
                        .or_default()
                        .insert(name, value);
                }
            } else if let Some(rest) = line.strip_prefix("---@param ") {
                notes.parameters.extend(field(rest));
            } else if let Some(rest) = line.strip_prefix("---@return ") {
                let mut reader = Reader { rest };
                notes.returns.push(reader.union());

                while reader.rest.starts_with(',') {
                    reader.eat(",");
                    notes.returns.push(reader.union());
                }

                notes.gives_more = reader.rest.trim_start().starts_with("...");
            } else if let Some(rest) = line.strip_prefix("---@type ") {
                notes.value = Some(annotation(rest));
            } else if let Some((name, _)) = line
                .strip_prefix('\t')
                .filter(|_| listing.is_some())
                .and_then(|rest| rest.split_once(" = "))
            {
                let owner = listing.clone().unwrap_or_default();
                library
                    .choices
                    .entry(name.to_owned())
                    .or_default()
                    .push(owner);
            } else if !line.starts_with("---") {
                listing = class
                    .clone()
                    .filter(|class| library.aliases.contains_key(class));
                library.declared(line, &notes, class.as_ref(), &mut locals);
                notes = Notes::default();
                class = None;
                alias = None;
            }
        }

        library
    }

    fn declared(
        &mut self,
        line: &str,
        notes: &Notes,
        class: Option<&String>,
        locals: &mut HashMap<String, String>,
    ) {
        if let Some((path, listed)) = line
            .strip_prefix("function ")
            .and_then(|rest| rest.split_once('('))
        {
            let listed = listed.split(')').next().unwrap_or_default();
            let split = path.rfind(['.', ':']).unwrap_or_default();
            let (table, name) = path.split_at(split);
            let name = name.trim_start_matches(['.', ':']);

            if let Some(class) = locals.get(table) {
                let shown = format!("{class}{}", &path[split..]);
                self.classes
                    .entry(class.clone())
                    .or_default()
                    .insert(name.to_owned(), notes.function(shown, listed));
            } else {
                self.values
                    .insert(path.to_owned(), notes.function(path.to_owned(), listed));
            }

            return;
        }

        let Some((name, value)) = assigned_name(line) else {
            return;
        };

        if line.starts_with("local ") {
            if let Some(class) = class {
                locals.insert(name.to_owned(), class.clone());
            }
        } else if let Some(class) = locals.get(value) {
            let value = if self.classes.contains_key(class) {
                Part::Named(class.as_str().into()).into()
            } else {
                self.enums.insert(name.to_owned(), class.clone());
                Part::Namespace(name.into()).into()
            };

            self.values.insert(name.to_owned(), value);
        } else if let Some(value) = &notes.value {
            self.values.insert(name.to_owned(), value.clone());
        } else if value.starts_with('"') {
            self.values.insert(name.to_owned(), Part::String.into());
        } else if value.parse::<i64>().is_ok() {
            self.values.insert(name.to_owned(), Part::Integer.into());
        }
    }

    pub fn value(&self, path: &str) -> Type {
        self.values
            .get(path)
            .cloned()
            .or_else(|| {
                let (table, _) = path.rsplit_once('.')?;
                self.enums
                    .contains_key(table)
                    .then(|| Part::Named(self.enums[table].as_str().into()).into())
            })
            .unwrap_or_else(|| Part::Namespace(path.into()).into())
    }

    /// What `.Text` gives: a value of its enum, or of any enum when several have the name.
    pub fn choice(&self, name: &str) -> Type {
        match self.choices.get(name).map(Vec::as_slice) {
            Some([owner]) => Part::Named(owner.as_str().into()).into(),
            Some(_) => Type::from(Part::String).join(&Part::Integer.into()),
            None => Type::unknown(),
        }
    }

    /// What Pluto itself has under `path`.
    pub fn builtin_value(&self, path: &str) -> Type {
        self.values
            .get(path)
            .filter(|_| self.builtin(path).is_none())
            .cloned()
            .unwrap_or_else(|| Part::Library(path.into()).into())
    }

    pub fn builtin(&self, path: &str) -> Option<&Rc<Function>> {
        match self.values.get(path)?.parts.as_slice() {
            [Part::Function(function)] => Some(function),
            _ => None,
        }
    }

    pub fn class_field(&self, class: &str, field: &str) -> Option<&Type> {
        let mut class = class;

        for _ in 0..DEEPEST_NAME {
            if let Some(found) = self.classes.get(class)?.get(field) {
                return Some(found);
            }

            class = self.parents.get(class)?;
        }

        None
    }

    /// The fields and methods of `class` and of what it extends.
    pub fn class_members(&self, class: &str) -> Vec<(String, Type)> {
        let mut found = Vec::new();
        let mut class = class;

        for _ in 0..DEEPEST_NAME {
            let Some(own) = self.classes.get(class) else {
                break;
            };

            found.extend(
                own.iter()
                    .map(|(name, value)| (name.clone(), value.clone())),
            );

            let Some(parent) = self.parents.get(class) else {
                break;
            };

            class = parent;
        }

        found
    }

    /// What an ID names, when its type says so, such as `Channel` for `astral.ChannelId`.
    pub fn id_kind(&self, value: &Type) -> Option<String> {
        if value.is_open {
            return None;
        }

        let known = value.without_nil();
        let [Part::Named(name)] = known.parts.as_slice() else {
            return None;
        };

        let is_id = self.aliases.get(&**name).is_some_and(
            |alias| matches!(alias.parts.as_slice(), [Part::Named(of)] if **of == *SNOWFLAKE),
        );

        is_id
            .then(|| name.strip_prefix("astral.")?.strip_suffix("Id"))
            .flatten()
            .map(str::to_owned)
    }

    pub fn is_class(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }

    pub fn opened(&self, value: &Type) -> Type {
        self.opened_to(value, 0)
    }

    fn opened_to(&self, value: &Type, depth: usize) -> Type {
        let mut found = Type {
            parts: Vec::new(),
            is_open: value.is_open,
            given: value.given.clone(),
        };

        for part in &value.parts {
            match part {
                Part::Named(name) if !self.is_class(name) => match self.aliases.get(&**name) {
                    Some(alias) if depth < DEEPEST_NAME => {
                        found = found.join(&self.opened_to(alias, depth + 1));
                    }
                    _ => found.is_open = true,
                },
                _ => found.add(part.clone()),
            }
        }

        found
    }
}
