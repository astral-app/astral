use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

const MOST_PARTS: usize = 9;
const MOST_SHOWN_FIELDS: usize = 4;
const DEEPEST_SHOWN: usize = 3;

/// The fields of records, by the names of the records.
pub(super) type Records = HashMap<String, BTreeMap<String, Type>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Nil(Option<Rc<str>>),
    True,
    False,
    Integer,
    Number,
    String,
    Thread,
    Table,
    List(Rc<Type>),
    Map(Rc<Type>, Rc<Type>),
    Shape(Rc<BTreeMap<String, Type>>),
    Named(Rc<str>),
    Namespace(Rc<str>),
    Library(Rc<str>),
    Function(Rc<Function>),
    Own(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Function {
    pub name: String,
    pub names: Vec<String>,
    pub parameters: Vec<Type>,
    pub returns: Vec<Type>,
    /// Whether the last of `returns` stands for any number of values.
    pub gives_more: bool,
    /// Whether another file of the addon has it, whose types are checked here.
    pub is_from_file: bool,
}

/// The value of a call that a type stands for until the call is known.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Given {
    /// What a function that starts at an offset gets as one of its parameters.
    Parameter(usize, usize),
    /// A `T` in the notes of a function.
    Named(Rc<str>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Type {
    pub parts: Vec<Part>,
    pub is_open: bool,
    pub(super) given: Option<Given>,
}

impl From<Part> for Type {
    fn from(part: Part) -> Self {
        Self {
            parts: vec![part],
            is_open: false,
            given: None,
        }
    }
}

impl Type {
    pub fn unknown() -> Self {
        Self {
            parts: Vec::new(),
            is_open: true,
            given: None,
        }
    }

    /// The type where one of the two truth values stands for both.
    pub(super) fn with_both_truths(self) -> Self {
        let has_truth = self
            .parts
            .iter()
            .any(|part| matches!(part, Part::True | Part::False));

        if has_truth {
            self.join(&Self::boolean())
        } else {
            self
        }
    }

    /// An unknown value that a call tells more about.
    pub(super) fn standing_for(self, given: Given) -> Self {
        Self {
            given: Some(given),
            ..self
        }
    }

    /// The type without anything that stands for a value of a call.
    pub(super) fn settled(&self) -> Self {
        self.clone().forgetting()
    }

    /// What is left of `given` when another type may stand in the same place.
    fn given_with(&self, other: &Self) -> Option<Given> {
        let is_nil = |value: &Self| {
            !value.is_open && value.given.is_none() && value.parts.iter().all(Part::is_nil)
        };

        let nothing = Self::default();

        match (&self.given, &other.given) {
            (Some(given), Some(others)) if given == others => Some(given.clone()),
            (given, None) if *other == nothing => given.clone(),
            (None, given) if *self == nothing => given.clone(),
            (Some(Given::Named(name)), None) if is_nil(other) => Some(Given::Named(name.clone())),
            (None, Some(Given::Named(name))) if is_nil(self) => Some(Given::Named(name.clone())),
            _ => None,
        }
    }

    /// Puts what a call gives in the place of what stands for it.
    pub(super) fn filled(&self, given: &dyn Fn(&Given) -> Option<Self>) -> Self {
        if let Some(value) = self.given.as_ref().and_then(given) {
            let is_missing = matches!(self.given, Some(Given::Named(_))) && self.has_nil();

            return if is_missing {
                value.join(&self.keep(Part::is_nil).closed())
            } else {
                value
            };
        }

        Self {
            parts: self.parts.iter().map(|part| part.filled(given)).collect(),
            is_open: self.is_open,
            given: self.given.clone(),
        }
    }

    fn forgetting(self) -> Self {
        Self {
            parts: self
                .parts
                .into_iter()
                .map(|part| match part {
                    Part::List(item) => Part::List(Rc::new(item.settled())),
                    Part::Map(key, value) => {
                        Part::Map(Rc::new(key.settled()), Rc::new(value.settled()))
                    }
                    Part::Shape(fields) => Part::Shape(Rc::new(
                        fields
                            .iter()
                            .map(|(name, value)| (name.clone(), value.settled()))
                            .collect(),
                    )),
                    other => other,
                })
                .collect(),
            is_open: self.is_open,
            given: None,
        }
    }

    fn closed(mut self) -> Self {
        self.is_open = false;
        self
    }

    pub fn nil() -> Self {
        Part::Nil(None).into()
    }

    pub fn boolean() -> Self {
        Self::from(Part::True).join(&Part::False.into())
    }

    pub fn is_known(&self) -> bool {
        !self.is_open && !self.parts.is_empty()
    }

    pub fn add(&mut self, part: Part) {
        if self.parts.contains(&part) {
            return;
        }

        if self.parts.len() >= MOST_PARTS {
            self.is_open = true;
        } else {
            self.parts.push(part);
        }
    }

    pub fn join(mut self, other: &Self) -> Self {
        self.given = self.given_with(other);

        for part in &other.parts {
            self.add(part.clone());
        }

        self.is_open |= other.is_open;
        self
    }

    pub fn keep(&self, wanted: impl Fn(&Part) -> bool) -> Self {
        let parts: Vec<Part> = self
            .parts
            .iter()
            .filter(|part| wanted(part))
            .cloned()
            .collect();
        let is_same = !self.is_open && parts.len() == self.parts.len();

        Self {
            parts,
            is_open: self.is_open,
            given: self.given.clone().filter(|_| is_same),
        }
    }

    pub fn without_nil(&self) -> Self {
        self.keep(|part| !matches!(part, Part::Nil(_)))
    }

    pub fn truthy(&self) -> Self {
        self.keep(|part| !matches!(part, Part::Nil(_) | Part::False))
    }

    pub fn has_nil(&self) -> bool {
        self.parts.iter().any(|part| matches!(part, Part::Nil(_)))
    }

    pub fn missing_from(&self) -> Option<&str> {
        self.parts.iter().find_map(|part| match part {
            Part::Nil(origin) => origin.as_deref(),
            _ => None,
        })
    }

    pub fn without_origin(&self) -> Self {
        let kept = Self {
            parts: Vec::new(),
            is_open: self.is_open,
            given: self.given.clone(),
        };

        self.parts.iter().fold(kept, |mut kept, part| {
            kept.add(match part {
                Part::Nil(_) => Part::Nil(None),
                other => other.clone(),
            });
            kept
        })
    }

    pub fn with_origin(&self, origin: &str) -> Self {
        Self {
            parts: self
                .parts
                .iter()
                .map(|part| match part {
                    Part::Nil(None) => Part::Nil(Some(origin.into())),
                    other => other.clone(),
                })
                .collect(),
            is_open: self.is_open,
            given: self.given.clone(),
        }
    }

    pub fn label(&self) -> Option<String> {
        self.shown(0)
    }

    fn shown(&self, depth: usize) -> Option<String> {
        if !self.is_known() || depth > DEEPEST_SHOWN {
            return None;
        }

        let mut names: Vec<String> = Vec::new();

        for part in &self.parts {
            if !matches!(part, Part::Nil(_)) {
                let name = part.shown(depth)?;

                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }

        if let Some(at) = names.iter().position(|name| name == "true")
            && names.iter().any(|name| name == "false")
        {
            names[at] = "boolean".to_owned();
            names.retain(|name| name != "false");
        }

        if names.iter().any(|name| name == "number") {
            names.retain(|name| name != "integer");
        }

        if names.is_empty() {
            return Some("nil".to_owned());
        }

        let joined = names.join("|");

        Some(match (self.has_nil(), names.len()) {
            (false, _) => joined,
            (true, 1) if !joined.starts_with("fun(") => format!("{joined}?"),
            (true, _) => format!("{joined}|nil"),
        })
    }
}

fn wrapped(name: String) -> String {
    if name.contains('|') || name.starts_with("fun(") {
        format!("({name})")
    } else {
        name
    }
}

impl Part {
    pub(super) fn is_nil(&self) -> bool {
        matches!(self, Part::Nil(_))
    }

    fn filled(&self, given: &dyn Fn(&Given) -> Option<Type>) -> Self {
        match self {
            Part::List(item) => Part::List(Rc::new(item.filled(given))),
            Part::Map(key, value) => {
                Part::Map(Rc::new(key.filled(given)), Rc::new(value.filled(given)))
            }
            Part::Shape(fields) => Part::Shape(Rc::new(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), value.filled(given)))
                    .collect(),
            )),
            other => other.clone(),
        }
    }

    fn shown(&self, depth: usize) -> Option<String> {
        Some(match self {
            Part::Nil(_) => "nil".to_owned(),
            Part::True => "true".to_owned(),
            Part::False => "false".to_owned(),
            Part::Integer => "integer".to_owned(),
            Part::Number => "number".to_owned(),
            Part::String => "string".to_owned(),
            Part::Thread => "thread".to_owned(),
            Part::Table => "table".to_owned(),
            Part::List(item) => match item.shown(depth + 1) {
                Some(item) => format!("{}[]", wrapped(item)),
                None => "table".to_owned(),
            },
            Part::Map(key, value) => match (key.shown(depth + 1), value.shown(depth + 1)) {
                (Some(key), Some(value)) => format!("table<{key}, {value}>"),
                _ => "table".to_owned(),
            },
            Part::Shape(fields) => shape(fields, depth),
            Part::Named(name) => name.to_string(),
            Part::Function(_) | Part::Own(_) => "function".to_owned(),
            Part::Namespace(_) | Part::Library(_) => return None,
        })
    }
}

fn shape(fields: &BTreeMap<String, Type>, depth: usize) -> String {
    if fields.is_empty() || fields.len() > MOST_SHOWN_FIELDS {
        return "table".to_owned();
    }

    let shown: Option<Vec<String>> = fields
        .iter()
        .map(|(name, value)| Some(format!("{name}: {}", value.shown(depth + 1)?)))
        .collect();

    shown.map_or_else(
        || "table".to_owned(),
        |shown| format!("{{ {} }}", shown.join(", ")),
    )
}
