use std::collections::HashMap;

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Param {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub optional: bool,
    pub doc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Return {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub doc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Function {
    pub name: String,
    pub owner: String,
    pub method: bool,
    pub params: Vec<Param>,
    pub returns: Vec<Return>,
    pub generics: Vec<String>,
    pub doc: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Class {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub doc: String,
    pub fields: Vec<Param>,
    pub overloads: Vec<String>,
    pub methods: Vec<Function>,
    pub namespace: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EnumMember {
    pub key: String,
    pub value: String,
    pub doc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Enum {
    pub name: String,
    pub doc: String,
    pub members: Vec<EnumMember>,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Variant {
    pub value: String,
    pub doc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Alias {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub doc: String,
    pub variants: Vec<Variant>,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Namespace {
    pub name: String,
    pub doc: String,
    pub functions: Vec<Function>,
    pub fields: Vec<Param>,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Library {
    pub file: String,
    pub namespaces: Vec<Namespace>,
    pub classes: Vec<Class>,
    pub enums: Vec<Enum>,
    pub aliases: Vec<Alias>,
}

#[derive(Clone, Debug, Default)]
struct Tag {
    tag: String,
    rest: String,
}

#[derive(Clone, Debug, Default)]
struct Block {
    doc: Vec<String>,
    tags: Vec<Tag>,
    line: usize,
}

impl Block {
    fn tag(&self, name: &str) -> Option<&Tag> {
        self.tags.iter().find(|entry| entry.tag == name)
    }

    fn tagged<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Tag> + 'a {
        self.tags.iter().filter(move |entry| entry.tag == name)
    }

    fn doc_text(&self) -> String {
        self.doc.join("\n")
    }
}

/// The namespace of functions that belong to no table.
const GLOBALS: &str = "_G";

const OPENERS: &str = "{([<";
const CLOSERS: &str = "})]>";
const STARTS_BLOCK: [&str; 3] = ["class", "alias", "enum"];

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn is_word_text(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_word)
}

pub fn read_type(text: &str) -> (String, String) {
    let characters: Vec<char> = text.chars().collect();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut index = 0;

    while index < characters.len() {
        let character = characters[index];

        if let Some(open) = quote {
            if character == open {
                quote = None;
            }
        } else if character == '"' || character == '\'' {
            quote = Some(character);
        } else if OPENERS.contains(character) {
            depth += 1;
        } else if CLOSERS.contains(character) {
            depth -= 1;
        } else if character == ' ' && depth == 0 {
            let before = characters[..index]
                .iter()
                .rev()
                .find(|other| !other.is_whitespace())
                .copied();
            let after = characters[index..]
                .iter()
                .find(|other| !other.is_whitespace())
                .copied();

            if !(matches!(before, Some(':' | '|')) || after == Some('|')) {
                break;
            }
        }

        index += 1;
    }

    let kind: String = characters[..index].iter().collect();
    let rest: String = characters[index..].iter().collect();
    (kind.trim().to_owned(), rest.trim().to_owned())
}

fn split_top(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();

    for character in text.chars() {
        if OPENERS.contains(character) {
            depth += 1;
        } else if CLOSERS.contains(character) {
            depth -= 1;
        } else if character == ',' && depth == 0 {
            parts.push(std::mem::take(&mut current));
            continue;
        }

        current.push(character);
    }

    parts.push(current);
    parts
        .into_iter()
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

fn clean_doc(text: &str) -> String {
    text.strip_prefix('#')
        .map_or(text, str::trim_start)
        .trim()
        .to_owned()
}

fn first_word(text: &str) -> &str {
    text.split(char::is_whitespace).next().unwrap_or_default()
}

fn read_named(rest: &str) -> Param {
    let raw_name = first_word(rest);
    let after = rest[raw_name.len()..].trim();
    let (kind, doc) = read_type(after);
    let optional = raw_name.ends_with('?') || kind.ends_with('?');

    Param {
        name: raw_name.strip_suffix('?').unwrap_or(raw_name).to_owned(),
        optional,
        kind,
        doc: clean_doc(&doc),
    }
}

fn lists_several(tail: &str) -> bool {
    if tail.starts_with(',') {
        return true;
    }

    let word_end = tail
        .char_indices()
        .find(|(_, character)| !is_word(*character))
        .map_or(tail.len(), |(index, _)| index);

    word_end > 0 && tail[word_end..].trim_start().starts_with(',')
}

fn read_returns(rest: &str) -> Vec<Return> {
    let (first, tail) = read_type(rest);

    if lists_several(&tail) {
        return split_top(rest)
            .iter()
            .map(|part| {
                let (kind, name) = read_type(part);

                Return {
                    kind,
                    name: (!name.is_empty()).then_some(name),
                    doc: String::new(),
                }
            })
            .collect();
    }

    let mut words = tail.split_whitespace();
    let name = words.next().unwrap_or_default();
    let is_name = name
        .starts_with(|character: char| character.is_ascii_alphabetic() || character == '_')
        && is_word_text(name);

    let doc = if is_name {
        words.collect::<Vec<_>>().join(" ")
    } else {
        tail.clone()
    };

    vec![Return {
        kind: first,
        name: is_name.then(|| name.to_owned()),
        doc: clean_doc(&doc),
    }]
}

fn tag_of(body: &str) -> Option<Tag> {
    if let Some(rest) = body.strip_prefix('@') {
        let name_end = rest
            .char_indices()
            .find(|(_, character)| !is_word(*character))
            .map_or(rest.len(), |(index, _)| index);

        if name_end == 0 {
            return None;
        }

        return Some(Tag {
            tag: rest[..name_end].to_owned(),
            rest: rest[name_end..].trim_start().to_owned(),
        });
    }

    body.strip_prefix('|').map(|rest| Tag {
        tag: "|".to_owned(),
        rest: rest.trim().to_owned(),
    })
}

struct FunctionLine {
    base: String,
    separator: char,
    member: String,
    arguments: String,
}

fn function_line(line: &str) -> Option<FunctionLine> {
    let rest = line.strip_prefix("function")?;

    if !rest.starts_with(char::is_whitespace) {
        return None;
    }

    let rest = rest.trim_start();
    let name_end = rest
        .char_indices()
        .find(|(_, character)| !(is_word(*character) || *character == '.' || *character == ':'))
        .map_or(rest.len(), |(index, _)| index);
    let name = &rest[..name_end];
    let after = rest[name_end..].trim_start();
    let arguments = after.strip_prefix('(')?;
    let close = arguments.find(')')?;

    let Some(split) = name.rfind(['.', ':']) else {
        return is_word_text(name).then(|| FunctionLine {
            base: GLOBALS.to_owned(),
            separator: '.',
            member: name.to_owned(),
            arguments: arguments[..close].to_owned(),
        });
    };

    let base = &name[..split];
    let member = &name[split + 1..];

    if base.is_empty() || base.contains(':') || !is_word_text(member) {
        return None;
    }

    Some(FunctionLine {
        base: base.to_owned(),
        separator: name[split..].chars().next().unwrap_or('.'),
        member: member.to_owned(),
        arguments: arguments[..close].to_owned(),
    })
}

fn local_table(line: &str) -> Option<String> {
    let rest = line.strip_prefix("local")?;

    if !rest.starts_with(char::is_whitespace) {
        return None;
    }

    let rest = rest.trim_start();
    let name_end = rest
        .char_indices()
        .find(|(_, character)| !is_word(*character))
        .map_or(rest.len(), |(index, _)| index);

    if name_end == 0 {
        return None;
    }

    rest[name_end..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .starts_with('{')
        .then(|| rest[..name_end].to_owned())
}

fn enum_member(line: &str) -> Option<EnumMember> {
    let rest = line.trim_start();
    let rest = rest.strip_prefix('[').unwrap_or(rest);
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let key_end = rest
        .char_indices()
        .find(|(_, character)| !is_word(*character))
        .map_or(rest.len(), |(index, _)| index);

    if key_end == 0 {
        return None;
    }

    let key = &rest[..key_end];
    let rest = &rest[key_end..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let rest = rest.strip_prefix(']').unwrap_or(rest);
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();

    for (end, _) in rest.char_indices().skip(1).chain([(rest.len(), ' ')]) {
        let value = &rest[..end];

        if value.contains(',') {
            return None;
        }

        let tail = &rest[end..];
        let tail = tail.strip_prefix(',').unwrap_or(tail).trim_start();

        if tail.is_empty() {
            return Some(EnumMember {
                key: key.to_owned(),
                value: value.trim().to_owned(),
                doc: String::new(),
            });
        }

        if let Some(doc) = tail.strip_prefix("--") {
            return Some(EnumMember {
                key: key.to_owned(),
                value: value.trim().to_owned(),
                doc: doc.trim().to_owned(),
            });
        }
    }

    None
}

fn assignment(line: &str) -> Option<(String, String)> {
    if !line.starts_with(|character: char| character.is_ascii_lowercase()) {
        return None;
    }

    let target_end = line
        .char_indices()
        .find(|(_, character)| !(is_word(*character) || *character == '.'))
        .map_or(line.len(), |(index, _)| index);
    let target = &line[..target_end];

    if target.ends_with('.') || target.contains("..") {
        return None;
    }

    let value = line[target_end..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    Some((target.to_owned(), value.to_owned()))
}

struct Parser {
    library: Library,
    locals: HashMap<String, String>,
    classes: HashMap<String, usize>,
    namespaces: HashMap<String, usize>,
    namespace: String,
    block: Block,
}

impl Parser {
    fn ensure_namespace(&mut self, name: &str, line: usize, doc: &str) -> usize {
        if let Some(&index) = self.namespaces.get(name) {
            let entry = &mut self.library.namespaces[index];

            if !doc.is_empty() && entry.doc.is_empty() {
                entry.doc = doc.to_owned();
            }

            return index;
        }

        self.library.namespaces.push(Namespace {
            name: name.to_owned(),
            doc: doc.to_owned(),
            line,
            ..Namespace::default()
        });
        let index = self.library.namespaces.len() - 1;
        self.namespaces.insert(name.to_owned(), index);
        index
    }

    fn add_class(&mut self, rest: &str, from: &Block) -> String {
        let head = if rest.starts_with('(') {
            rest.find(')')
                .map_or(rest, |close| rest[close + 1..].trim_start())
        } else {
            rest
        };

        let mut parts = head.split(':').map(str::trim);
        let name = parts.next().unwrap_or_default().to_owned();
        let parent = parts
            .next()
            .filter(|parent| !parent.is_empty())
            .map(str::to_owned);

        let index = match self.classes.get(&name) {
            Some(&index) => index,
            None => {
                self.library.classes.push(Class {
                    name: name.clone(),
                    parent,
                    doc: from.doc_text(),
                    namespace: self.namespace.clone(),
                    line: from.line,
                    ..Class::default()
                });
                let index = self.library.classes.len() - 1;
                self.classes.insert(name.clone(), index);
                index
            }
        };

        let entry = &mut self.library.classes[index];
        entry
            .fields
            .extend(from.tagged("field").map(|field| read_named(&field.rest)));
        entry.overloads.extend(
            from.tagged("overload")
                .map(|overload| overload.rest.clone()),
        );
        name
    }

    fn add_alias(&mut self, rest: &str, from: &Block) {
        let (name, kind) = read_type(rest);
        let variants = from
            .tagged("|")
            .map(|variant| {
                let mut parts = variant.rest.splitn(2, '#');

                Variant {
                    value: parts.next().unwrap_or_default().trim().to_owned(),
                    doc: parts.next().unwrap_or_default().trim().to_owned(),
                }
            })
            .collect();

        self.library.aliases.push(Alias {
            name,
            kind,
            doc: from.doc_text(),
            variants,
            line: from.line,
        });
    }

    fn flush_standalone(&mut self) {
        let block = std::mem::take(&mut self.block);

        if let Some(class) = block.tag("class") {
            let rest = class.rest.clone();
            self.add_class(&rest, &block);
        }

        if let Some(alias) = block.tag("alias") {
            let rest = alias.rest.clone();
            self.add_alias(&rest, &block);
        }
    }

    fn doc_line(&mut self, body: &str, number: usize) {
        if body.starts_with("@meta") {
            return;
        }

        if let Some(tag) = tag_of(body) {
            let has_declaration = self
                .block
                .tags
                .iter()
                .any(|entry| STARTS_BLOCK.contains(&entry.tag.as_str()));
            let starts = STARTS_BLOCK.contains(&tag.tag.as_str());
            let function_tag = matches!(tag.tag.as_str(), "param" | "return" | "generic");

            if (starts && !self.block.tags.is_empty()) || (function_tag && has_declaration) {
                self.flush_standalone();
            }

            if self.block.line == 0 {
                self.block.line = number;
            }

            self.block.tags.push(tag);
            return;
        }

        if !self.block.tags.is_empty() {
            self.flush_standalone();
        }

        if self.block.line == 0 {
            self.block.line = number;
        }

        self.block.doc.push(body.trim().to_owned());
    }

    fn function(&mut self, found: FunctionLine, number: usize) {
        let block = std::mem::take(&mut self.block);
        let class_for = self.locals.get(&found.base).cloned();
        let owner = class_for.clone().unwrap_or_else(|| found.base.clone());
        let mut params: Vec<Param> = block
            .tagged("param")
            .map(|tag| read_named(&tag.rest))
            .collect();

        for argument in found
            .arguments
            .split(',')
            .map(str::trim)
            .filter(|argument| !argument.is_empty())
        {
            if !params.iter().any(|param| param.name == argument) {
                params.push(Param {
                    name: argument.to_owned(),
                    kind: "any".to_owned(),
                    optional: false,
                    doc: String::new(),
                });
            }
        }

        let prefix = class_for
            .as_deref()
            .map_or(found.base.as_str(), |class| {
                class.rsplit('.').next().unwrap_or(class)
            })
            .to_owned();

        let name = if found.base == GLOBALS {
            found.member
        } else {
            format!("{prefix}{}{}", found.separator, found.member)
        };

        let entry = Function {
            name,
            owner: owner.clone(),
            method: found.separator == ':',
            params,
            returns: block
                .tagged("return")
                .flat_map(|tag| read_returns(&tag.rest))
                .collect(),
            generics: block
                .tagged("generic")
                .map(|tag| tag.rest.clone())
                .collect(),
            doc: block.doc_text(),
            line: if block.line == 0 { number } else { block.line },
        };

        match class_for.and_then(|class| self.classes.get(&class).copied()) {
            Some(index) => self.library.classes[index].methods.push(entry),
            None => {
                let index = self.ensure_namespace(&owner, number, "");
                self.library.namespaces[index].functions.push(entry);
            }
        }
    }

    fn local(&mut self, name: String, lines: &[&str], index: &mut usize, number: usize) {
        let block = std::mem::take(&mut self.block);

        if let Some(class) = block.tag("class") {
            let rest = class.rest.clone();
            let class_name = self.add_class(&rest, &block);
            self.locals.insert(name, class_name);
        }

        if let Some(enum_tag) = block.tag("enum") {
            let mut members = Vec::new();
            *index += 1;

            while *index < lines.len() && !lines[*index].trim().starts_with('}') {
                members.extend(enum_member(lines[*index]));
                *index += 1;
            }

            self.library.enums.push(Enum {
                name: enum_tag.rest.trim().to_owned(),
                doc: block.doc_text(),
                members,
                line: if block.line == 0 { number } else { block.line },
            });
        }
    }

    fn assign(&mut self, target: String, value: &str, number: usize) {
        let block = std::mem::take(&mut self.block);
        let type_tag = block.tag("type");

        if value == "{}" && type_tag.is_none() {
            self.namespace = target.clone();
            let line = if block.line == 0 { number } else { block.line };
            let index = self.ensure_namespace(&target, line, &block.doc_text());

            if block.tag("class").is_some() {
                let fields: Vec<Param> = block
                    .tagged("field")
                    .map(|field| read_named(&field.rest))
                    .collect();
                self.library.namespaces[index].fields.extend(fields);
            }
        } else if let Some(type_tag) = type_tag
            && let Some(split) = target.rfind('.')
        {
            let owner = target[..split].to_owned();
            let index = self.ensure_namespace(&owner, number, "");
            self.library.namespaces[index].fields.push(Param {
                name: target[split + 1..].to_owned(),
                kind: read_type(&type_tag.rest).0,
                optional: false,
                doc: block.doc_text(),
            });
        }
    }
}

pub fn parse_library(source: &str, file: &str) -> Library {
    let mut parser = Parser {
        library: Library {
            file: file.to_owned(),
            ..Library::default()
        },
        locals: HashMap::new(),
        classes: HashMap::new(),
        namespaces: HashMap::new(),
        namespace: String::new(),
        block: Block::default(),
    };

    let lines: Vec<&str> = source.split('\n').collect();
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index].trim();
        let number = index + 1;

        if let Some(body) = line.strip_prefix("---") {
            parser.doc_line(body, number);
        } else if let Some(found) = function_line(line) {
            parser.function(found, number);
        } else if let Some(name) = local_table(line) {
            parser.local(name, &lines, &mut index, number);
        } else if let Some((target, value)) = assignment(line) {
            parser.assign(target, &value, number);
        } else if line.is_empty() {
            parser.flush_standalone();
        }

        index += 1;
    }

    parser.flush_standalone();
    parser.library
}

pub fn library_json(source: &str, file: &str) -> String {
    serde_json::to_string(&parse_library(source, file)).unwrap_or_else(|_| "{}".to_owned())
}
