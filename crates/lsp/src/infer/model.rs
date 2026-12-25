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
    /// Whether another file of the addon has it, whose types are checked here.
    pub is_from_file: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Type {
    pub parts: Vec<Part>,
    pub is_open: bool,
}

impl From<Part> for Type {
    fn from(part: Part) -> Self {
        Self {
            parts: vec![part],
            is_open: false,
        }
    }
}

impl Type {
    pub fn unknown() -> Self {
        Self {
            parts: Vec::new(),
            is_open: true,
        }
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
        for part in &other.parts {
            self.add(part.clone());
        }

        self.is_open |= other.is_open;
        self
    }

    pub fn keep(&self, wanted: impl Fn(&Part) -> bool) -> Self {
        Self {
            parts: self
                .parts
                .iter()
                .filter(|part| wanted(part))
                .cloned()
                .collect(),
            is_open: self.is_open,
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
