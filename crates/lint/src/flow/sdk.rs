use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Param {
    pub name: String,
    pub kind: String,
    pub optional: bool,
    pub note: String,
    #[serde(skip)]
    pub is_typed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Function {
    pub path: String,
    pub doc: String,
    pub params: Vec<Param>,
    pub returns: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Enum {
    pub path: String,
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Sdk {
    pub functions: BTreeMap<String, Function>,
    pub enums: BTreeMap<String, Enum>,
    pub classes: BTreeMap<String, Vec<Param>>,
}

#[derive(Default)]
struct Pending {
    doc: Vec<String>,
    params: Vec<Param>,
    returns: Option<String>,
    class: Option<String>,
    enumeration: Option<String>,
    overload: Option<Vec<Param>>,
}

#[derive(Default)]
struct Reader {
    sdk: Sdk,
    pending: Pending,
    local_classes: BTreeMap<String, String>,
    local_enums: BTreeMap<String, String>,
    open_enum: Option<String>,
}

impl Sdk {
    pub fn parse(library: &str) -> Self {
        let mut reader = Reader::default();

        for line in library.lines() {
            reader.line(line);
        }

        reader.sdk
    }

    pub fn function(&self, path: &str) -> Option<&Function> {
        self.functions.get(path)
    }

    pub fn method(&self, class: &str, name: &str) -> Option<&Function> {
        self.functions.get(&format!("{class}:{name}"))
    }

    pub fn enumeration(&self, kind: &str) -> Option<&Enum> {
        let name = kind.trim_end_matches('?');
        self.enums
            .get(name)
            .or_else(|| self.enums.values().find(|found| found.path == name))
    }

    pub fn enum_at(&self, path: &str) -> Option<&Enum> {
        self.enums.values().find(|found| found.path == path)
    }

    pub fn class(&self, kind: &str) -> Option<&Vec<Param>> {
        self.classes.get(kind.trim_end_matches('?'))
    }
}

impl Reader {
    fn line(&mut self, line: &str) {
        if let Some(name) = self.open_enum.clone() {
            self.enum_member(&name, line);
            return;
        }

        if let Some(annotation) = line.strip_prefix("---@") {
            self.annotation(annotation);
            return;
        }

        if let Some(doc) = line.strip_prefix("---") {
            self.pending.doc.push(doc.trim().to_owned());
            return;
        }

        if let Some(rest) = line.strip_prefix("function ") {
            self.function(rest);
        } else if let Some(rest) = line.strip_prefix("local ") {
            self.local(rest);
        } else if let Some((path, local)) = alias(line) {
            self.alias(path, local);
        }

        self.pending = Pending::default();
    }

    fn annotation(&mut self, annotation: &str) {
        let (tag, rest) = annotation.split_once(' ').unwrap_or((annotation, ""));

        match tag {
            "param" => {
                if let Some(param) = param(rest) {
                    self.pending.params.push(param);
                }
            }
            "return" => {
                self.pending
                    .returns
                    .get_or_insert_with(|| type_token(rest).0.to_owned());
            }
            "class" => {
                let name = rest.split([' ', ':']).next().unwrap_or_default().to_owned();
                self.sdk.classes.entry(name.clone()).or_default();
                self.pending.class = Some(name);
            }
            "field" => {
                if let (Some(class), Some(field)) = (self.pending.class.clone(), param(rest)) {
                    self.sdk.classes.entry(class).or_default().push(field);
                }
            }
            "enum" => self.pending.enumeration = Some(rest.trim().to_owned()),
            "overload" => self.pending.overload = Some(signature_params(rest)),
            _ => {}
        }
    }

    fn function(&mut self, rest: &str) {
        let Some((name, arguments)) = rest.split_once('(') else {
            return;
        };

        let path = self.function_path(name);
        let names: Vec<&str> = arguments
            .split(')')
            .next()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        let params = names
            .iter()
            .map(|name| {
                self.pending
                    .params
                    .iter()
                    .find(|param| param.name == *name)
                    .cloned()
                    .unwrap_or_else(|| Param {
                        name: (*name).to_owned(),
                        kind: "any".into(),
                        optional: false,
                        note: String::new(),
                        is_typed: false,
                    })
            })
            .collect();
        self.sdk.functions.insert(
            path.clone(),
            Function {
                path,
                doc: self.pending.doc.join(" "),
                params,
                returns: self.pending.returns.clone(),
            },
        );
    }

    fn function_path(&self, name: &str) -> String {
        let split = name.find([':', '.']).unwrap_or(name.len());
        let (head, tail) = name.split_at(split);

        match self.local_classes.get(head) {
            Some(class) => format!("{class}{tail}"),
            None => name.to_owned(),
        }
    }

    fn local(&mut self, rest: &str) {
        let Some((name, value)) = rest.split_once(" = ") else {
            return;
        };

        if value.trim() == "{" {
            if let Some(enumeration) = self.pending.enumeration.take() {
                self.local_enums
                    .insert(name.to_owned(), enumeration.clone());
                self.sdk.enums.insert(
                    enumeration.clone(),
                    Enum {
                        path: enumeration.clone(),
                        members: Vec::new(),
                    },
                );
                self.open_enum = Some(enumeration);
            }

            return;
        }

        if value.trim() != "{}" {
            return;
        }

        let Some(class) = self.pending.class.clone() else {
            return;
        };

        self.local_classes.insert(name.to_owned(), class.clone());

        if let Some(params) = self.pending.overload.take() {
            self.sdk.functions.insert(
                class.clone(),
                Function {
                    path: class.clone(),
                    doc: self.pending.doc.join(" "),
                    params,
                    returns: Some(class.clone()),
                },
            );
        }
    }

    fn enum_member(&mut self, name: &str, line: &str) {
        let trimmed = line.trim();

        if trimmed.starts_with('}') {
            self.open_enum = None;
            return;
        }

        let member = trimmed.split([' ', '=']).next().unwrap_or_default();

        if !member.is_empty()
            && !member.starts_with("--")
            && let Some(found) = self.sdk.enums.get_mut(name)
        {
            found.members.push(member.to_owned());
        }
    }

    fn alias(&mut self, path: &str, local: &str) {
        if let Some(enumeration) = self.local_enums.get(local)
            && let Some(found) = self.sdk.enums.get_mut(enumeration)
        {
            found.path = path.to_owned();
        }

        if let Some(class) = self.local_classes.get(local).cloned()
            && class != path
            && let Some(function) = self.sdk.functions.get(&class).cloned()
        {
            self.sdk.functions.insert(
                path.to_owned(),
                Function {
                    path: path.to_owned(),
                    ..function
                },
            );
        }
    }
}

fn alias(line: &str) -> Option<(&str, &str)> {
    let (path, local) = line.split_once(" = ")?;
    let simple = |text: &str| text.chars().all(|c| c.is_alphanumeric() || c == '_');
    (path.starts_with("astral.") && simple(local) && !local.is_empty()).then_some((path, local))
}

fn param(text: &str) -> Option<Param> {
    let text = text.trim();
    let (name, rest) = text.split_once(' ')?;
    let (kind, note) = type_token(rest);
    let optional = name.ends_with('?') || kind.ends_with('?');
    Some(Param {
        name: name.trim_end_matches('?').to_owned(),
        kind: kind.trim_end_matches('?').to_owned(),
        optional,
        note: note.trim().to_owned(),
        is_typed: true,
    })
}

pub fn type_token(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let mut depth = 0i32;

    for (index, character) in text.char_indices() {
        match character {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' | '}' | '>' | ']' => depth -= 1,
            ' ' if depth == 0 && !text[..index].ends_with(':') && !text[..index].ends_with(',') => {
                let next = text[index..].trim_start();

                if next.starts_with('|') || text[..index].ends_with('|') {
                    continue;
                }

                return (&text[..index], &text[index..]);
            }
            _ => {}
        }
    }

    (text, "")
}

pub fn signature_params(signature: &str) -> Vec<Param> {
    let Some(open) = signature.find('(') else {
        return Vec::new();
    };

    let mut depth = 0i32;
    let mut close = signature.len();

    for (index, character) in signature[open..].char_indices() {
        match character {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' | '}' | '>' | ']' => {
                depth -= 1;

                if depth == 0 {
                    close = open + index;
                    break;
                }
            }
            _ => {}
        }
    }

    split_top(&signature[open + 1..close], ',')
        .into_iter()
        .filter_map(|part| {
            let (name, kind) = part.split_once(':').unwrap_or((part, "any"));
            let name = name.trim();
            (!name.is_empty() && name != "...").then(|| Param {
                name: name.trim_end_matches('?').to_owned(),
                kind: kind.trim().to_owned(),
                optional: name.ends_with('?'),
                note: String::new(),
                is_typed: true,
            })
        })
        .collect()
}

pub fn split_top(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;

    for (index, character) in text.char_indices() {
        match character {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' | '}' | '>' | ']' => depth -= 1,
            _ if character == separator && depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }

    if !text[start..].trim().is_empty() {
        parts.push(text[start..].trim());
    }

    parts
}
