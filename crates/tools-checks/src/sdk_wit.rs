use std::collections::BTreeMap;

use astral_tools_build::repo;

const WIT: &str = "packages/sdk/astral.wit";
const LIBRARY: &str = "packages/sdk/library/astral.lua";
const LUA_INTERFACE: &str = "lua";

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Named(String),
    List(Box<Type>),
    Option(Box<Type>),
    Handle(String),
}

#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub kind: Type,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub docs: Vec<String>,
    pub parameters: Vec<Parameter>,
    pub result: Option<Type>,
}

#[derive(Debug, Clone)]
pub enum Definition {
    Record {
        fields: Vec<(String, Type, Vec<String>)>,
    },
    Variant {
        cases: Vec<Option<Type>>,
    },
    Enum {
        cases: Vec<String>,
    },
    Resource {
        call: Option<Function>,
    },
    Alias {
        target: Type,
    },
}

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub docs: Vec<String>,
    pub definition: Definition,
}

#[derive(Debug, Clone, Default)]
pub struct Interface {
    pub name: String,
    pub types: Vec<Item>,
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Symbol(&'static str),
    Doc(String),
}

const SYMBOLS: [&str; 13] = [
    "->", "{", "}", "(", ")", "<", ">", ",", ":", ";", "=", ".", "@",
];

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut rest = source;

    while !rest.is_empty() {
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            break;
        }
        rest = trimmed;

        if let Some(doc) = rest.strip_prefix("///") {
            let end = doc.find('\n').unwrap_or(doc.len());
            tokens.push(Token::Doc(doc[..end].trim().to_owned()));
            rest = &doc[end..];
        } else if let Some(comment) = rest.strip_prefix("//") {
            rest = &comment[comment.find('\n').unwrap_or(comment.len())..];
        } else if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            tokens.push(Token::Symbol(symbol));
            rest = &rest[symbol.len()..];
        } else {
            let end = rest
                .find(|character: char| {
                    !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '%'))
                })
                .unwrap_or(rest.len());
            if end == 0 {
                return Err(format!(
                    "unexpected character '{}'",
                    rest.chars().next().unwrap_or(' ')
                ));
            }
            tokens.push(Token::Word(rest[..end].trim_start_matches('%').to_owned()));
            rest = &rest[end..];
        }
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn word(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Word(word)) => Ok(word),
            other => Err(format!("expected a name, found {other:?}")),
        }
    }

    fn expect(&mut self, symbol: &str) -> Result<(), String> {
        match self.next() {
            Some(Token::Symbol(found)) if found == symbol => Ok(()),
            other => Err(format!("expected '{symbol}', found {other:?}")),
        }
    }

    fn eat(&mut self, symbol: &str) -> bool {
        if self.peek() == Some(&Token::Symbol(symbol_static(symbol))) {
            self.at += 1;
            return true;
        }
        false
    }

    fn docs(&mut self) -> Vec<String> {
        let mut docs = Vec::new();
        while let Some(Token::Doc(text)) = self.peek().cloned() {
            docs.push(text);
            self.at += 1;
        }
        docs
    }

    fn skip_to(&mut self, symbol: &str) {
        while let Some(token) = self.next() {
            if token == Token::Symbol(symbol_static(symbol)) {
                break;
            }
        }
    }

    fn kind(&mut self) -> Result<Type, String> {
        let name = self.word()?;
        let wrapped = |parser: &mut Parser| -> Result<Type, String> {
            parser.expect("<")?;
            let inner = parser.kind()?;
            parser.expect(">")?;
            Ok(inner)
        };

        Ok(match name.as_str() {
            "list" => Type::List(Box::new(wrapped(self)?)),
            "option" => Type::Option(Box::new(wrapped(self)?)),
            "borrow" | "own" => match wrapped(self)? {
                Type::Named(resource) => Type::Handle(resource),
                other => return Err(format!("{name}<> takes a resource, found {other:?}")),
            },
            _ => Type::Named(name),
        })
    }

    fn function(&mut self, name: String, docs: Vec<String>) -> Result<Function, String> {
        match self.next() {
            Some(Token::Word(word)) if word == "func" => {}
            other => return Err(format!("{name}: expected func, found {other:?}")),
        }
        self.expect("(")?;
        let mut parameters = Vec::new();
        while !self.eat(")") {
            let name = self.word()?;
            self.expect(":")?;
            parameters.push(Parameter {
                name,
                kind: self.kind()?,
            });
            self.eat(",");
        }
        let result = if self.eat("->") {
            Some(self.kind()?)
        } else {
            None
        };
        self.expect(";")?;

        Ok(Function {
            name,
            docs,
            parameters,
            result,
        })
    }

    fn interface(&mut self) -> Result<Interface, String> {
        let mut interface = Interface {
            name: self.word()?,
            ..Interface::default()
        };
        self.expect("{")?;

        loop {
            let docs = self.docs();
            if self.eat("}") {
                return Ok(interface);
            }
            let keyword = self.word()?;
            match keyword.as_str() {
                "use" => self.skip_to(";"),
                "record" => {
                    let name = self.word()?;
                    self.expect("{")?;
                    let mut fields = Vec::new();
                    loop {
                        let field_docs = self.docs();
                        if self.eat("}") {
                            break;
                        }
                        let field = self.word()?;
                        self.expect(":")?;
                        fields.push((field, self.kind()?, field_docs));
                        self.eat(",");
                    }
                    interface.types.push(Item {
                        name,
                        docs,
                        definition: Definition::Record { fields },
                    });
                }
                "variant" => {
                    let name = self.word()?;
                    self.expect("{")?;
                    let mut cases = Vec::new();
                    while !self.eat("}") {
                        self.docs();
                        self.word()?;
                        let payload = if self.eat("(") {
                            let kind = self.kind()?;
                            self.expect(")")?;
                            Some(kind)
                        } else {
                            None
                        };
                        cases.push(payload);
                        self.eat(",");
                    }
                    interface.types.push(Item {
                        name,
                        docs,
                        definition: Definition::Variant { cases },
                    });
                }
                "enum" => {
                    let name = self.word()?;
                    self.expect("{")?;
                    let mut cases = Vec::new();
                    while !self.eat("}") {
                        self.docs();
                        cases.push(self.word()?);
                        self.eat(",");
                    }
                    interface.types.push(Item {
                        name,
                        docs,
                        definition: Definition::Enum { cases },
                    });
                }
                "resource" => {
                    let name = self.word()?;
                    let mut call = None;
                    if self.eat("{") {
                        loop {
                            let method_docs = self.docs();
                            if self.eat("}") {
                                break;
                            }
                            let method = self.word()?;
                            self.expect(":")?;
                            let function = self.function(method, method_docs)?;
                            if function.name == "call" {
                                call = Some(function);
                            }
                        }
                    } else {
                        self.expect(";")?;
                    }
                    interface.types.push(Item {
                        name,
                        docs,
                        definition: Definition::Resource { call },
                    });
                }
                "type" => {
                    let name = self.word()?;
                    self.expect("=")?;
                    let target = self.kind()?;
                    self.expect(";")?;
                    interface.types.push(Item {
                        name,
                        docs,
                        definition: Definition::Alias { target },
                    });
                }
                name => {
                    self.expect(":")?;
                    let function = self.function(name.to_owned(), docs)?;
                    interface.functions.push(function);
                }
            }
        }
    }
}

fn symbol_static(symbol: &str) -> &'static str {
    SYMBOLS
        .iter()
        .find(|known| **known == symbol)
        .copied()
        .unwrap_or("")
}

pub fn parse(source: &str) -> Result<Vec<Interface>, String> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        at: 0,
    };
    let mut interfaces = Vec::new();

    while parser.peek().is_some() {
        parser.docs();
        match parser.word()?.as_str() {
            "package" => parser.skip_to(";"),
            "interface" => interfaces.push(parser.interface()?),
            other => return Err(format!("expected package or interface, found {other}")),
        }
    }

    Ok(interfaces)
}

fn snake(name: &str) -> String {
    name.replace('-', "_")
}

fn pascal(name: &str) -> String {
    name.split('-')
        .map(|part| {
            let mut letters = part.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

struct Types<'a> {
    by_name: BTreeMap<&'a str, (&'a str, &'a Item)>,
}

impl<'a> Types<'a> {
    fn new(interfaces: &'a [Interface]) -> Self {
        let by_name = interfaces
            .iter()
            .flat_map(|interface| {
                interface
                    .types
                    .iter()
                    .map(move |item| (item.name.as_str(), (interface.name.as_str(), item)))
            })
            .collect();
        Types { by_name }
    }

    fn lua(&self, kind: &Type) -> String {
        match kind {
            Type::List(inner) => format!("{}[]", self.wrapped(inner)),
            Type::Option(inner) => format!("{}?", self.wrapped(inner)),
            Type::Handle(name) | Type::Named(name) => self.named(name),
        }
    }

    fn wrapped(&self, kind: &Type) -> String {
        let shown = self.lua(kind);
        if shown.contains('|') || shown.starts_with("fun(") {
            format!("({shown})")
        } else {
            shown
        }
    }

    fn named(&self, name: &str) -> String {
        match name {
            "s8" | "s16" | "s32" | "s64" | "u8" | "u16" | "u32" | "u64" => return "integer".into(),
            "f32" | "f64" => return "number".into(),
            "string" | "char" => return "string".into(),
            "bool" => return "boolean".into(),
            _ => {}
        }

        match self.by_name.get(name) {
            Some((LUA_INTERFACE, _)) => name.to_owned(),
            Some((
                _,
                Item {
                    definition: Definition::Resource { call: Some(call) },
                    ..
                },
            )) => {
                let parameters: Vec<String> = call
                    .parameters
                    .iter()
                    .map(|parameter| {
                        format!("{}: {}", snake(&parameter.name), self.lua(&parameter.kind))
                    })
                    .collect();
                let result = call
                    .result
                    .as_ref()
                    .map(|result| format!(": {}", self.lua(result)))
                    .unwrap_or_default();
                format!("fun({}){result}", parameters.join(", "))
            }
            _ => format!("astral.{}", pascal(name)),
        }
    }
}

fn namespace(interface: &str) -> String {
    format!("astral.{}", interface.replace('-', "."))
}

fn type_lines(types: &Types, item: &Item, lines: &mut Vec<String>) {
    let name = format!("astral.{}", pascal(&item.name));
    let docs = item.docs.join(" ");
    let described = if docs.is_empty() {
        String::new()
    } else {
        format!(" {docs}")
    };

    match &item.definition {
        Definition::Record { fields } => {
            lines.push(format!("---@class {name}{described}"));
            for (field, kind, field_docs) in fields {
                let (marker, shown) = match kind {
                    Type::Option(inner) => ("?", types.lua(inner)),
                    other => ("", types.lua(other)),
                };
                let tail = if field_docs.is_empty() {
                    String::new()
                } else {
                    format!(" {}", field_docs.join(" "))
                };
                lines.push(format!("---@field {}{marker} {shown}{tail}", snake(field)));
            }
        }
        Definition::Variant { cases } => {
            let shown: Vec<String> = cases.iter().flatten().map(|kind| types.lua(kind)).collect();
            lines.push(format!("---@alias {name} {}", shown.join("|")));
        }
        Definition::Enum { cases } => {
            let shown: Vec<String> = cases
                .iter()
                .map(|case| format!("\"{}\"", snake(case)))
                .collect();
            lines.push(format!("---@alias {name} {}", shown.join("|")));
        }
        Definition::Alias { target } => {
            lines.push(format!("---@alias {name} {}", types.lua(target)))
        }
        Definition::Resource { .. } => {}
    }
}

fn function_lines(types: &Types, owner: &str, function: &Function, lines: &mut Vec<String>) {
    for doc in &function.docs {
        lines.push(format!("---{doc}"));
    }
    for parameter in &function.parameters {
        let (marker, shown) = match &parameter.kind {
            Type::Option(inner) => ("?", types.lua(inner)),
            other => ("", types.lua(other)),
        };
        lines.push(format!(
            "---@param {}{marker} {shown}",
            snake(&parameter.name)
        ));
    }
    if let Some(result) = &function.result {
        lines.push(format!("---@return {}", types.lua(result)));
    }
    let names: Vec<String> = function
        .parameters
        .iter()
        .map(|parameter| snake(&parameter.name))
        .collect();
    lines.push(format!(
        "function {owner}.{}({}) end",
        snake(&function.name),
        names.join(", ")
    ));
}

pub fn blocks(interfaces: &[Interface]) -> BTreeMap<String, String> {
    let types = Types::new(interfaces);
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for interface in interfaces
        .iter()
        .filter(|interface| !interface.functions.is_empty())
    {
        let top = interface
            .name
            .split('-')
            .next()
            .unwrap_or_default()
            .to_owned();
        let owner = namespace(&interface.name);
        let lines = grouped.entry(top).or_default();
        lines.push(format!("{owner} = {{}}"));
        for item in &interface.types {
            type_lines(&types, item, lines);
        }
        for function in &interface.functions {
            function_lines(&types, &owner, function, lines);
        }
    }

    grouped
        .into_iter()
        .map(|(top, lines)| (top, lines.join("\n")))
        .collect()
}

pub fn apply(library: &str, blocks: &BTreeMap<String, String>) -> Result<String, String> {
    let mut lines: Vec<String> = library.lines().map(str::to_owned).collect();

    for (top, block) in blocks {
        let opener = format!("astral.{top} = {{}}");
        let start = lines
            .iter()
            .position(|line| *line == opener)
            .ok_or_else(|| format!("{LIBRARY} has no `{opener}` block for astral.wit to fill"))?;
        let end = lines[start..]
            .iter()
            .position(|line| line.trim().is_empty())
            .map_or(lines.len(), |offset| start + offset);
        lines.splice(start..end, block.lines().map(str::to_owned));
    }

    let mut written = lines.join("\n");
    written.push('\n');
    Ok(written)
}

pub fn stray_definitions(library: &str, blocks: &BTreeMap<String, String>) -> Vec<String> {
    let generated: std::collections::BTreeSet<&str> = blocks
        .values()
        .flat_map(|block| block.lines())
        .filter(|line| line.starts_with("function "))
        .collect();
    let owners: Vec<String> = blocks
        .values()
        .flat_map(|block| block.lines())
        .filter_map(|line| line.strip_suffix(" = {}"))
        .map(|owner| format!("function {owner}."))
        .collect();

    library
        .lines()
        .filter(|line| {
            owners.iter().any(|owner| line.starts_with(owner.as_str())) && !generated.contains(line)
        })
        .map(str::to_owned)
        .collect()
}

pub fn run(check: bool) -> Result<(), String> {
    let interfaces =
        parse(&repo::read(&repo::path(&[WIT]))?).map_err(|error| format!("{WIT}: {error}"))?;
    let blocks = blocks(&interfaces);
    let path = repo::path(&[LIBRARY]);
    let current = repo::read(&path)?;
    let written = apply(&current, &blocks)?;
    let strays = stray_definitions(&written, &blocks);

    if !strays.is_empty() {
        return Err(format!(
            "{LIBRARY} defines functions astral.wit owns outside their block; describe them in {WIT}:\n{}",
            strays.join("\n")
        ));
    }

    if written == current {
        return Ok(());
    }

    if check {
        return Err(format!(
            "{LIBRARY} is out of date with {WIT}; run `whizzler astral sdk wit`"
        ));
    }

    std::fs::write(&path, written).map_err(|error| format!("Failed to write {LIBRARY}: {error}"))
}
