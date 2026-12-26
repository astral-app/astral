use std::collections::HashSet;

use astral_pluto::stack_room::is_short;

use super::lexer::{Token, TokenKind, escape_end, tokens};
use super::{NodeData, Tree};

const WORDS: &[&str] = &[
    "and",
    "break",
    "do",
    "else",
    "elseif",
    "end",
    "false",
    "for",
    "function",
    "goto",
    "if",
    "in",
    "local",
    "nil",
    "not",
    "or",
    "repeat",
    "return",
    "then",
    "true",
    "until",
    "while",
    "fn",
    "case",
    "class",
    "switch",
    "enum",
    "export",
    "new",
    "extends",
    "static",
    "begin",
    "continue",
    "as",
    "public",
    "private",
    "protected",
    "global",
    "defer",
    "try",
    "record",
    "is",
    "match",
    "default",
    "$if",
    "$elseif",
    "$else",
    "$end",
    "$alias",
    "$declare",
    "$define",
    "$haltcompiler",
    "$include",
    "$type",
    "$",
    "instanceof",
    "use",
    "**=",
    "<=>",
    "|>",
    "++",
    ":=",
    "**",
    "...",
    "..=",
    "//=",
    "<<=",
    ">>=",
    "??=",
    "..",
    "==",
    "~=",
    "!=",
    "<=",
    ">=",
    "<<",
    ">>",
    "//",
    "::",
    "->",
    "??",
    "?.",
    "?:",
    "+=",
    "-=",
    "*=",
    "/=",
    "%=",
    "^=",
    "|=",
    "&=",
    "+",
    "-",
    "*",
    "/",
    "%",
    "^",
    "#",
    "&",
    "~",
    "|",
    "<",
    ">",
    "=",
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    ";",
    ":",
    ",",
    ".",
    "!",
    "?",
    "$\"",
];

const COMPOUND: [&str; 15] = [
    "**=", "~=", "+=", "-=", "*=", "/=", "//=", "%=", "^=", "|=", "&=", "<<=", ">>=", "..=", "??=",
];

const BLOCK_ENDS: [&str; 7] = ["end", "else", "elseif", "until", "$else", "$elseif", "$end"];

const UNARY: [&str; 7] = ["not", "!", "#", "-", "~", "+", "++"];

const STATEMENT_VALUES: [&str; 7] = [
    "constant_call",
    "function_call",
    "increment_expression",
    "new_expression",
    "pipe_expression",
    "try_expression",
    "unary_expression",
];

const MODIFIERS: [&str; 4] = ["static", "public", "private", "protected"];

const PREFIXED: &str = "pluto_";

const PREFIXABLE: [&str; 8] = [
    "class", "continue", "enum", "export", "new", "parent", "switch", "use",
];

const MOST_NESTED: usize = 200;
const TALLEST_TREE: usize = 1000;

const TERNARY: u8 = 1;
const UNARY_LEVEL: u8 = 13;
const ABOVE_COMPARISON: u8 = 6;
const ABOVE_BAR: u8 = 7;

fn word(text: &str) -> &'static str {
    WORDS
        .iter()
        .find(|known| **known == text)
        .copied()
        .unwrap_or("?")
}

/// `switch` for `pluto_switch`, which means the same.
fn without_prefix(name: &str) -> &str {
    name.strip_prefix(PREFIXED)
        .filter(|word| PREFIXABLE.contains(word))
        .unwrap_or(name)
}

fn binary_level(text: &str) -> Option<(u8, bool)> {
    Some(match text {
        "??" | "or" => (3, false),
        "and" => (4, false),
        "<" | "<=" | "==" | "~=" | "!=" | ">=" | ">" | "<=>" | "instanceof" => (5, false),
        "|" => (6, false),
        "~" => (7, false),
        "&" => (8, false),
        "<<" | ">>" => (9, false),
        ".." => (10, true),
        "+" | "-" => (11, false),
        "*" | "/" | "//" | "%" => (12, false),
        "^" | "**" => (14, true),
        _ => return None,
    })
}

#[derive(Default)]
struct Kids(Vec<(Option<&'static str>, usize)>);

impl Kids {
    fn add(&mut self, child: usize) -> &mut Self {
        self.0.push((None, child));
        self
    }

    fn field(&mut self, field: &'static str, child: usize) -> &mut Self {
        self.0.push((Some(field), child));
        self
    }
}

struct Parser<'s> {
    source: &'s str,
    tokens: Vec<Token>,
    at: usize,
    nodes: Vec<NodeData>,
    speculating: usize,
    failed: bool,
    in_header: bool,
    /// Whether a `:` ends the expression, as behind a `case`, rather than calling a method.
    stops_at_colon: bool,
    depth: usize,
    too_deep: Option<Token>,
    refused: HashSet<(usize, bool, bool)>,
    /// Where the `if` or `elseif` starts whose block this is.
    branch: Option<usize>,
    prefers_guards: bool,
    met_unclear_guard: bool,
}

/// Reads the source as it always was, and once more for a file that only makes sense when the
/// `else` behind a local belongs to the local rather than to the `if` around it.
pub fn parse(source: &str) -> Tree {
    let (tree, met_unclear_guard) = attempt(source, false);

    if !met_unclear_guard || !tree.root_node().has_error() {
        return tree;
    }

    let (guarded, _) = attempt(source, true);
    let mistakes = |tree: &Tree| super::errors_in(tree).len();

    if mistakes(&guarded) < mistakes(&tree) {
        guarded
    } else {
        tree
    }
}

fn attempt(source: &str, prefers_guards: bool) -> (Tree, bool) {
    let mut comments = Vec::new();
    let mut unclosed = Vec::new();
    let mut kept = Vec::new();

    for token in tokens(source) {
        if !token.closed {
            unclosed.push([token.start, token.end]);
        }

        if token.kind == TokenKind::Comment {
            comments.push([token.start, token.end]);
        } else {
            kept.push(token);
        }
    }

    let mut parser = Parser {
        source,
        tokens: kept,
        at: 0,
        nodes: Vec::new(),
        speculating: 0,
        failed: false,
        in_header: false,
        stops_at_colon: false,
        depth: 0,
        too_deep: None,
        refused: HashSet::new(),
        branch: None,
        prefers_guards,
        met_unclear_guard: false,
    };

    let mut root = parser.chunk();

    if let Some(token) = parser.too_deep {
        root = parser.nothing_but_error(token);
    }

    let tree = Tree {
        nodes: parser.nodes,
        root,
        comments,
        unclosed,
    };

    (tree, parser.met_unclear_guard)
}

impl Parser<'_> {
    fn token(&self) -> Token {
        self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn token_at(&self, offset: usize) -> Token {
        self.tokens[(self.at + offset).min(self.tokens.len() - 1)]
    }

    fn text_of(&self, token: Token) -> &str {
        let text = &self.source[token.start..token.end];

        if token.kind == TokenKind::Name {
            without_prefix(text)
        } else {
            text
        }
    }

    fn text(&self) -> &str {
        self.text_of(self.token())
    }

    /// Parses what stands before the `do` of a loop, so that no call in it takes that `do`.
    fn header<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        self.with_header(true, parse)
    }

    /// Parses what stands in brackets or a block, where a call can take a block again.
    fn enclosed<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        self.with_header(false, parse)
    }

    fn with_header<T>(&mut self, is_header: bool, parse: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.in_header, is_header);
        let parsed = self.until_colon(false, parse);
        self.in_header = outer;

        parsed
    }

    fn until_colon<T>(&mut self, stops: bool, parse: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.stops_at_colon, stops);
        let parsed = parse(self);
        self.stops_at_colon = outer;

        parsed
    }

    fn ended(&self) -> bool {
        self.token().kind == TokenKind::End
    }

    fn is(&self, text: &str) -> bool {
        matches!(
            self.token().kind,
            TokenKind::Keyword | TokenKind::Name | TokenKind::Symbol | TokenKind::Directive
        ) && self.text() == text
    }

    fn is_at(&self, offset: usize, text: &str) -> bool {
        let token = self.token_at(offset);

        matches!(
            token.kind,
            TokenKind::Keyword | TokenKind::Name | TokenKind::Symbol | TokenKind::Directive
        ) && self.text_of(token) == text
    }

    fn is_name(&self) -> bool {
        self.token().kind == TokenKind::Name
    }

    fn here(&self) -> usize {
        self.token().start
    }

    fn push(&mut self, kind: &'static str, named: bool, start: usize, end: usize) -> usize {
        self.nodes.push(NodeData {
            kind,
            named,
            field: None,
            start,
            end,
            parent: None,
            children: Vec::new(),
            missing: false,
            height: 1,
        });
        self.nodes.len() - 1
    }

    fn finish(&mut self, kind: &'static str, kids: &Kids) -> usize {
        let start = kids
            .0
            .first()
            .map_or(self.here(), |(_, child)| self.nodes[*child].start);
        let end = kids
            .0
            .last()
            .map_or(start, |(_, child)| self.nodes[*child].end);
        let id = self.push(kind, true, start, end);

        let mut height = 1;

        for (field, child) in &kids.0 {
            if field.is_some() {
                self.nodes[*child].field = *field;
            }

            self.nodes[*child].parent = Some(id);
            height = height.max(self.nodes[*child].height + 1);
        }

        self.nodes[id].height = height;

        if height > TALLEST_TREE {
            self.give_up();
        }

        self.nodes[id].children = kids.0.iter().map(|(_, child)| *child).collect();
        id
    }

    fn leaf(&mut self, kind: &'static str, named: bool) -> usize {
        let token = self.token();
        let id = self.push(kind, named, token.start, token.end);

        self.at += 1;
        id
    }

    fn anonymous(&mut self) -> usize {
        let kind = word(self.text());

        self.leaf(kind, false)
    }

    fn missing(&mut self, kind: &'static str, named: bool) -> usize {
        let at = self.here();
        let id = self.push(kind, named, at, at);

        self.nodes[id].missing = true;
        self.failed = true;
        id
    }

    fn expect(&mut self, text: &'static str) -> usize {
        if self.is(text) {
            self.anonymous()
        } else {
            self.missing(text, false)
        }
    }

    fn identifier(&mut self) -> usize {
        if self.is_name() {
            self.leaf("identifier", true)
        } else {
            self.missing("identifier", true)
        }
    }

    /// A name behind a `.` or a `:`, which may be a word that means something elsewhere.
    fn member_name(&mut self) -> usize {
        let is_joined = self.at > 0 && self.tokens[self.at - 1].end == self.here();

        if is_joined && self.token().kind == TokenKind::Keyword {
            self.leaf("identifier", true)
        } else {
            self.identifier()
        }
    }

    fn error_token(&mut self) -> usize {
        self.failed = true;

        let token = self.leaf("?", false);
        let mut kids = Kids::default();
        kids.add(token);
        self.finish("ERROR", &kids)
    }

    /// Parses code that can hold more code of its kind, which may only go on for so long.
    fn nested(&mut self, parse: impl FnOnce(&mut Self) -> usize) -> usize {
        if self.depth >= MOST_NESTED || is_short() {
            self.give_up();
            return self.missing("expression", true);
        }

        self.depth += 1;
        let node = parse(self);
        self.depth -= 1;

        node
    }

    /// Skips the rest of a source that nests too deeply for code that walks its tree.
    fn give_up(&mut self) {
        if self.too_deep.is_none() {
            self.too_deep = Some(self.token());
            self.at = self.tokens.len() - 1;
        }

        self.failed = true;
    }

    fn nothing_but_error(&mut self, token: Token) -> usize {
        self.nodes.clear();
        let error = self.push("ERROR", true, token.start, token.end);
        let root = self.push("chunk", true, 0, self.source.len());
        self.nodes[error].parent = Some(root);
        self.nodes[root].children.push(error);
        root
    }

    /// Parses what may turn out to be something else. What was refused once in a place is refused
    /// there again, so that attempts inside attempts don't take ever longer.
    fn attempt(&mut self, parse: impl FnOnce(&mut Self) -> usize) -> Option<usize> {
        let place = (self.at, self.in_header, self.stops_at_colon);

        if self.refused.contains(&place) {
            return None;
        }

        let (at, length, failed) = (self.at, self.nodes.len(), self.failed);

        self.speculating += 1;
        self.failed = false;

        let node = parse(self);
        let worked = !self.failed;

        self.speculating -= 1;
        self.failed = failed;

        if worked || self.too_deep.is_some() {
            Some(node)
        } else {
            self.refused.insert(place);
            self.at = at;
            self.nodes.truncate(length);
            None
        }
    }

    fn chunk(&mut self) -> usize {
        let mut kids = Kids::default();

        if self.token().kind == TokenKind::HashBang {
            let line = self.leaf("hash_bang_line", true);
            kids.add(line);
        }

        self.statements(&mut kids, &[]);

        while !self.ended() {
            let stray = self.error_token();
            kids.add(stray);
            self.statements(&mut kids, &[]);
        }

        let id = self.finish("chunk", &kids);
        self.nodes[id].start = 0;
        self.nodes[id].end = self.source.len();
        id
    }

    fn block_ends(&self, ends: &[&str]) -> bool {
        self.ended()
            || BLOCK_ENDS.iter().any(|end| self.is(end))
            || ends.contains(&"case") && self.is("case")
            || ends.contains(&"default") && self.is("default") && self.is_at(1, ":")
    }

    fn statements(&mut self, kids: &mut Kids, ends: &[&str]) {
        while !self.block_ends(ends) {
            if self.is("return") {
                let returned = self.return_statement(ends);
                kids.add(returned);
                return;
            }

            let before = self.at;
            let statement = self.statement();
            kids.add(statement);

            if self.at == before {
                let stray = self.error_token();
                kids.add(stray);
            }
        }
    }

    fn block(&mut self, ends: &[&str]) -> Option<usize> {
        self.block_of(None, ends)
    }

    fn branch_block(&mut self, start: usize) -> Option<usize> {
        self.block_of(Some(start), &[])
    }

    fn block_of(&mut self, branch: Option<usize>, ends: &[&str]) -> Option<usize> {
        let mut kids = Kids::default();
        let outer = std::mem::replace(&mut self.branch, branch);

        self.enclosed(|parser| parser.statements(&mut kids, ends));
        self.branch = outer;
        (!kids.0.is_empty()).then(|| self.finish("block", &kids))
    }

    fn body(&mut self, kids: &mut Kids, ends: &[&str]) {
        if let Some(block) = self.block(ends) {
            kids.field("body", block);
        }
    }

    fn return_statement(&mut self, ends: &[&str]) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);

        if self.starts_expression() && !self.block_ends(ends) {
            let values = self.expression_list(None);
            kids.add(values);
        }

        if self.is(";") {
            let semicolon = self.anonymous();
            kids.add(semicolon);
        }

        self.finish("return_statement", &kids)
    }

    fn statement(&mut self) -> usize {
        self.nested(Self::any_statement)
    }

    fn any_statement(&mut self) -> usize {
        let token = self.token();

        match (token.kind, self.text()) {
            (TokenKind::Symbol, ";") => {
                let semicolon = self.anonymous();
                self.finish("empty_statement", Kids::default().add(semicolon))
            }
            (TokenKind::Symbol, "::") => self.label_statement(),
            (TokenKind::Keyword, "break") => self.leaving("break_statement"),
            (TokenKind::Keyword, "goto") => {
                let keyword = self.anonymous();
                let label = self.label();
                self.finish("goto_statement", Kids::default().add(keyword).add(label))
            }
            (TokenKind::Keyword, "do") => self.do_statement(),
            (TokenKind::Keyword, "while") => self.while_statement(),
            (TokenKind::Keyword, "repeat") => self.repeat_statement(),
            (TokenKind::Keyword, "if") => self.if_statement("if", "elseif_statement"),
            (TokenKind::Directive, "$if") => self.compile_time_if(),
            (TokenKind::Directive, "$define") => self.define_statement(),
            (TokenKind::Directive, "$type") => self.type_statement(),
            (TokenKind::Directive, "$declare") => self.declare_statement(),
            (TokenKind::Directive, "$alias" | "$include" | "$haltcompiler") => {
                self.line_statement()
            }
            (TokenKind::Keyword, "for") => self.for_statement(),
            (TokenKind::Keyword, "local") => self.local_statement(),
            (TokenKind::Keyword, "function") => self.function_declaration(None),
            (TokenKind::Name, _) => self.word_statement(),
            _ => self.expression_statement(),
        }
    }

    fn word_statement(&mut self) -> usize {
        let soft = match self.text() {
            "fn" if self.is_name_at(1) => Some(self.function_declaration(None)),
            "continue" if !self.continues_expression(1) => Some(self.leaving("continue_statement")),
            "use" if self.source[self.here()..].starts_with(PREFIXED) => Some(self.use_statement()),
            "match" if self.opens_match() => Some(self.match_statement()),
            "switch" => self.attempt(Self::switch_statement),
            "class" => self.attempt(|parser| parser.class_declaration(None)),
            "enum" => self.attempt(|parser| parser.enum_declaration(None)),
            "export" => self.attempt(Self::export_statement),
            "global" => self.attempt(Self::global_statement),
            "record" if self.is_name_at(1) => Some(self.record_declaration()),
            "type" if self.is_name_at(1) => Some(self.type_statement()),
            "defer" if self.opens_a_block(1) => Some(self.defer_statement()),
            "try" if self.is_name_on_line(1) => Some(self.try_expression()),
            _ => None,
        };

        soft.unwrap_or_else(|| self.expression_statement())
    }

    /// `break` or `continue`, with the number of loops that it leaves.
    fn leaving(&mut self, kind: &'static str) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);

        if self.token().kind == TokenKind::Number {
            let loops = self.leaf("number", true);
            kids.field("loops", loops);
        }

        self.finish(kind, &kids)
    }

    /// `pluto_use switch = false, class`.
    fn use_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);

        loop {
            let word = match self.token().kind {
                TokenKind::QuotedString | TokenKind::BlockString => self.string(),
                TokenKind::Keyword | TokenKind::Name => self.leaf("used_word", true),
                _ => self.expect("*"),
            };

            kids.field("word", word);

            if self.is("=") {
                let equals = self.anonymous();
                let value = self.simple();
                kids.add(equals).field("value", value);
            }

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        self.finish("use_statement", &kids)
    }

    fn hint_after_colon(&mut self, kids: &mut Kids, field: &'static str) {
        if self.is(":") {
            let colon = self.anonymous();
            let hint = self.type_hint();
            kids.add(colon).field(field, hint);
        }
    }

    /// `$define LIMIT = 5`.
    fn define_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let name = self.identifier();
        kids.add(keyword).field("name", name);
        self.hint_after_colon(&mut kids, "type");
        let equals = self.expect("=");
        let value = self.expression();
        kids.add(equals).field("value", value);
        self.finish("define_statement", &kids)
    }

    /// `type Person = { name: string }`, or the same with `$type`.
    fn type_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let name = self.identifier();
        let equals = self.expect("=");
        let hint = self.type_hint();
        kids.add(keyword)
            .field("name", name)
            .add(equals)
            .field("type", hint);
        self.finish("type_statement", &kids)
    }

    /// `$declare host: string` or `$declare function call(a: number): string`.
    fn declare_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        let is_function = self.is("function") || self.is("fn");

        if is_function {
            let keyword = self.anonymous();
            kids.add(keyword);
        }

        let name = self.identifier();
        kids.field("name", name);

        if is_function {
            let hint = self.function_type();
            kids.field("type", hint);
        } else {
            self.hint_after_colon(&mut kids, "type");
        }

        self.finish("declare_statement", &kids)
    }

    fn function_type(&mut self) -> usize {
        let mut kids = Kids::default();
        self.function_shape(&mut kids);
        self.finish("type", &kids)
    }

    /// A line for the preprocessor, which a `\` at its end carries on.
    fn line_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);

        while !self.ended() {
            let before = self.tokens[self.at - 1];
            let goes_on = &self.source[before.start..before.end] == "\\";

            if !goes_on && self.source[before.end..self.here()].contains('\n') {
                break;
            }

            let part = match self.token().kind {
                TokenKind::QuotedString | TokenKind::BlockString => self.string(),
                TokenKind::InterpolationStart => self.interpolated_string(),
                TokenKind::Number => self.leaf("number", true),
                TokenKind::Name => self.leaf("alias_word", true),
                TokenKind::Unknown => self.leaf("alias_word", true),
                _ => self.anonymous(),
            };

            kids.add(part);
        }

        self.finish("preprocessor_statement", &kids)
    }

    fn label(&mut self) -> usize {
        if self.token().kind == TokenKind::Keyword {
            self.leaf("identifier", true)
        } else {
            self.identifier()
        }
    }

    fn opens_a_block(&self, offset: usize) -> bool {
        let token = self.token_at(offset);

        token.kind == TokenKind::Name
            || token.kind == TokenKind::Keyword
                && !matches!(self.text_of(token), "and" | "or" | "in" | "then" | "else")
    }

    fn defer_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.body(&mut kids, &[]);
        let end = self.expect("end");
        kids.add(end);
        self.finish("defer_statement", &kids)
    }

    fn record_declaration(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let name = self.identifier();
        kids.add(keyword).field("name", name);
        let open = self.expect("{");
        kids.add(open);

        while self.is_name() {
            let field = self.record_field();
            kids.field("field", field);

            if !self.is(",") && !self.is(";") {
                break;
            }

            let separator = self.anonymous();
            kids.add(separator);
        }

        let close = self.expect("}");
        kids.add(close);
        self.finish("record_declaration", &kids)
    }

    fn record_field(&mut self) -> usize {
        let mut kids = Kids::default();
        let name = self.identifier();
        let colon = self.expect(":");
        let hint = self.type_hint();
        kids.field("name", name).add(colon).field("type", hint);
        self.finish("record_field", &kids)
    }

    fn try_expression(&mut self) -> usize {
        let keyword = self.anonymous();
        let call = self.prefix_expression();
        let mut kids = Kids::default();
        kids.add(keyword).field("call", call);
        self.finish("try_expression", &kids)
    }

    fn is_name_on_line(&self, offset: usize) -> bool {
        let (here, next) = (self.token(), self.token_at(offset));

        next.kind == TokenKind::Name && !self.source[here.end..next.start].contains('\n')
    }

    fn is_name_at(&self, offset: usize) -> bool {
        self.token_at(offset).kind == TokenKind::Name
    }

    fn is_string_at(&self, offset: usize) -> bool {
        self.token_at(offset).kind == TokenKind::QuotedString
    }

    fn continues_expression(&self, offset: usize) -> bool {
        let token = self.token_at(offset);
        let text = self.text_of(token);

        matches!(
            token.kind,
            TokenKind::QuotedString | TokenKind::BlockString | TokenKind::InterpolationStart
        ) || token.kind == TokenKind::Symbol
            && (matches!(text, "=" | "." | "[" | "(" | ":" | "," | "?." | "?:" | "{")
                || COMPOUND.contains(&text))
    }

    fn label_statement(&mut self) -> usize {
        let open = self.anonymous();
        let name = self.label();
        let close = self.expect("::");

        self.finish(
            "label_statement",
            Kids::default().add(open).add(name).add(close),
        )
    }

    fn do_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.body(&mut kids, &[]);
        let end = self.expect("end");
        kids.add(end);
        self.finish("do_statement", &kids)
    }

    fn while_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let condition = self.header(Self::condition);
        let doing = self.expect("do");
        kids.add(keyword).field("condition", condition).add(doing);
        self.body(&mut kids, &[]);
        let end = self.expect("end");
        kids.add(end);
        self.finish("while_statement", &kids)
    }

    fn repeat_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.body(&mut kids, &[]);
        let until = self.expect("until");
        let condition = self.expression();
        kids.add(until).field("condition", condition);
        self.finish("repeat_statement", &kids)
    }

    /// The `then` of a condition, or the `do` that can stand there.
    fn opener(&mut self) -> usize {
        if self.is("do") {
            self.anonymous()
        } else {
            self.expect("then")
        }
    }

    fn if_statement(&mut self, opener: &'static str, elseif_kind: &'static str) -> usize {
        let compile_time = opener == "$if";

        let (elseif, other, closer) = if compile_time {
            ("$elseif", "$else", "$end")
        } else {
            ("elseif", "else", "end")
        };

        let mut kids = Kids::default();
        let start = self.here();
        let keyword = self.anonymous();
        let condition = self.header(Self::condition);
        let then = self.opener();
        kids.add(keyword).field("condition", condition).add(then);

        if let Some(block) = self.branch_block(start) {
            kids.field("consequence", block);
        }

        while self.is(elseif) {
            let mut branch = Kids::default();
            let start = self.here();
            let keyword = self.anonymous();
            let condition = self.header(Self::condition);
            let then = self.opener();
            branch.add(keyword).field("condition", condition).add(then);

            if let Some(block) = self.branch_block(start) {
                branch.field("consequence", block);
            }

            let clause = self.finish(elseif_kind, &branch);
            kids.field("alternative", clause);
        }

        if self.is(other) {
            let mut branch = Kids::default();
            let keyword = self.anonymous();
            branch.add(keyword);
            self.body(&mut branch, &[]);

            let kind = if compile_time {
                "compile_time_else_clause"
            } else {
                "else_statement"
            };

            let clause = self.finish(kind, &branch);
            kids.field("alternative", clause);
        }

        let end = self.expect(closer);
        kids.add(end);

        let kind = if compile_time {
            "compile_time_if_statement"
        } else {
            "if_statement"
        };

        self.finish(kind, &kids)
    }

    fn compile_time_if(&mut self) -> usize {
        self.if_statement("$if", "compile_time_elseif_clause")
    }

    fn for_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let clause = self.header(Self::loop_clause);
        let doing = self.expect("do");
        kids.add(keyword).field("clause", clause).add(doing);
        self.body(&mut kids, &[]);
        let end = self.expect("end");
        kids.add(end);
        self.finish("for_statement", &kids)
    }

    fn loop_clause(&mut self) -> usize {
        if self.is_name() && self.is_at(1, "=") {
            self.numeric_clause()
        } else if self.is_name() && (self.is_at(1, ",") || self.is_at(1, "in")) {
            self.generic_clause()
        } else {
            self.as_clause()
        }
    }

    /// `[for user in users if user.bot -> user.name]`.
    fn list_expression(&mut self) -> usize {
        self.enclosed(|parser| {
            let mut kids = Kids::default();
            let open = parser.anonymous();
            let keyword = parser.anonymous();
            let clause = parser.loop_clause();
            kids.add(open).add(keyword).field("clause", clause);

            if parser.is("if") {
                let keyword = parser.anonymous();
                let condition = parser.expression();
                kids.add(keyword).field("condition", condition);
            }

            let arrow = parser.expect("->");
            let value = parser.expression();
            let close = parser.expect("]");
            kids.add(arrow).field("value", value).add(close);
            parser.finish("list_expression", &kids)
        })
    }

    /// The condition of an `if` or a `while`, which can name its values: `line := read()`.
    fn condition(&mut self) -> usize {
        if !self.names_values() {
            return self.expression();
        }

        let names = self.name_list();
        let operator = self.anonymous();
        let value = self.expression();
        let mut kids = Kids::default();
        kids.field("names", names)
            .field("operator", operator)
            .field("value", value);
        self.finish("named_condition", &kids)
    }

    fn names_values(&self) -> bool {
        let mut offset = 0;

        while self.is_name_at(offset) {
            if self.is_at(offset + 1, ":=") {
                return true;
            }

            if !self.is_at(offset + 1, ",") {
                return false;
            }

            offset += 2;
        }

        false
    }

    fn numeric_clause(&mut self) -> usize {
        let mut kids = Kids::default();
        let name = self.identifier();
        let equals = self.anonymous();
        let start = self.expression();
        let comma = self.expect(",");
        let end = self.expression();
        kids.field("name", name)
            .field("operator", equals)
            .field("start", start)
            .add(comma)
            .field("end", end);

        if self.is(",") {
            let comma = self.anonymous();
            let step = self.expression();
            kids.add(comma).field("step", step);
        }

        self.finish("for_numeric_clause", &kids)
    }

    fn name_list(&mut self) -> usize {
        let mut kids = Kids::default();
        let first = self.identifier();
        kids.field("name", first);

        while self.is(",") {
            let comma = self.anonymous();
            let name = self.identifier();
            kids.add(comma).field("name", name);
        }

        self.finish("variable_list", &kids)
    }

    fn generic_clause(&mut self) -> usize {
        let names = self.name_list();
        let within = self.expect("in");
        let values = self.expression_list(None);

        self.finish(
            "for_generic_clause",
            Kids::default().add(names).add(within).add(values),
        )
    }

    fn as_clause(&mut self) -> usize {
        let table = self.expression();
        let keyword = self.expect_word("as");
        let names = self.name_list();
        let mut kids = Kids::default();
        kids.field("table", table).add(keyword).add(names);
        self.finish("for_as_clause", &kids)
    }

    fn expect_word(&mut self, text: &'static str) -> usize {
        if self.is(text) {
            self.anonymous()
        } else {
            self.missing(text, false)
        }
    }

    fn switch_statement(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let value = self.header(Self::expression);
        let doing = self.expect("do");
        kids.add(keyword).field("value", value).add(doing);

        loop {
            if self.is("case") {
                let case = self.case_clause();
                kids.field("case", case);
                continue;
            }

            if !self.is("default") || !self.is_at(1, ":") {
                break;
            }

            let mut clause = Kids::default();
            let keyword = self.anonymous();
            let colon = self.anonymous();
            clause.add(keyword).add(colon);
            self.body(&mut clause, &["case", "default"]);
            let default = self.finish("default_clause", &clause);
            kids.field("default", default);
        }

        let end = self.expect("end");
        kids.add(end);
        self.finish("switch_statement", &kids)
    }

    fn list_length(&self, offset: usize) -> usize {
        let mut depth = 0usize;

        for length in 0.. {
            if self.is_at(offset + length, "[") {
                depth += 1;
            } else if self.is_at(offset + length, "]") {
                depth -= 1;

                if depth == 0 {
                    return length;
                }
            } else if self.token_at(offset + length).kind == TokenKind::End {
                break;
            }
        }

        0
    }

    fn opens_match(&self) -> bool {
        let mut depth = 0usize;
        let mut list_end = 0;

        for offset in 1.. {
            if self.is_at(offset, "[") && self.is_at(offset + 1, "for") && offset > list_end {
                list_end = offset + self.list_length(offset);
            }

            if offset <= list_end {
                continue;
            }

            let token = self.token_at(offset);
            let text = self.text_of(token);
            let is_member = self.is_at(offset - 1, ".") || self.is_at(offset - 1, ":");
            let starts_another = depth == 0
                && text == "match"
                && !is_member
                && self.source[self.here()..token.start].contains('\n');

            match token.kind {
                TokenKind::End => return false,
                _ if starts_another => return false,
                TokenKind::Keyword | TokenKind::Symbol | TokenKind::Name => {}
                _ => continue,
            }

            match text {
                "." | ":" | "," | "?." | "?:" | "[" if offset == 1 => return false,
                "function" | "if" | "repeat" => depth += 1,
                "fn" if self.is_at(offset + 1, "(") => depth += 1,
                "do" if depth == 0 => return self.is_at(offset + 1, "case"),
                "(" | "{" | "[" | "do" => depth += 1,
                ")" | "}" | "]" | "end" | "until" => match depth.checked_sub(1) {
                    Some(outer) => depth = outer,
                    None => return false,
                },
                "local" | "while" | "for" | "return" | "break" | "goto" | "then" | "else"
                | "elseif" | "::" | "=" | ";" | "switch"
                    if depth == 0 =>
                {
                    return false;
                }
                _ => {}
            }
        }

        false
    }

    fn match_statement(&mut self) -> usize {
        self.match_arms("match_statement", Self::arm_statements)
    }

    fn match_expression(&mut self) -> usize {
        self.match_arms("match_expression", Self::arm_value)
    }

    fn match_arms(&mut self, kind: &'static str, result: fn(&mut Self, &mut Kids)) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let value = self.header(Self::expression);
        let doing = self.expect("do");
        kids.add(keyword).field("value", value).add(doing);

        while self.is("case") {
            let arm = self.match_arm(result);
            kids.field("arm", arm);
        }

        let end = self.expect("end");
        kids.add(end);
        self.finish(kind, &kids)
    }

    fn match_arm(&mut self, result: fn(&mut Self, &mut Kids)) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let first = self.pattern();
        kids.add(keyword).field("pattern", first);

        while self.is(",") {
            let comma = self.anonymous();
            let pattern = self.pattern();
            kids.add(comma).field("pattern", pattern);
        }

        if self.is("if") {
            let keyword = self.anonymous();
            let condition = self.expression();
            kids.add(keyword).field("condition", condition);
        }

        result(self, &mut kids);
        self.finish("match_arm", &kids)
    }

    fn arm_statements(&mut self, kids: &mut Kids) {
        let then = self.expect("then");
        kids.add(then);
        self.body(kids, &["case"]);
    }

    fn arm_value(&mut self, kids: &mut Kids) {
        let arrow = self.expect("->");
        let value = self.enclosed(Self::expression);
        kids.add(arrow).field("body", value);
    }

    fn switch_expression(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let value = self.header(Self::expression);
        let doing = self.expect("do");
        kids.add(keyword).field("value", value).add(doing);

        while self.is("case") || self.is("default") {
            let is_default = self.is("default");
            let mut clause = Kids::default();
            let keyword = self.anonymous();
            clause.add(keyword);

            if !is_default {
                self.case_values(&mut clause);
            }

            self.arm_value(&mut clause);

            if is_default {
                let default = self.finish("default_clause", &clause);
                kids.field("default", default);
            } else {
                let case = self.finish("case_clause", &clause);
                kids.field("case", case);
            }
        }

        let end = self.expect("end");
        kids.add(end);
        self.finish("switch_expression", &kids)
    }

    fn case_values(&mut self, kids: &mut Kids) {
        let first = self.expression();
        kids.field("value", first);

        while self.is(",") {
            let comma = self.anonymous();
            let value = self.expression();
            kids.add(comma).field("value", value);
        }
    }

    fn pattern(&mut self) -> usize {
        let ends_after = |parser: &Self| {
            [",", "then", "->", "if"]
                .iter()
                .any(|next| parser.is_at(1, next))
        };

        if self.is("_") && ends_after(self) {
            return self.leaf("wildcard", true);
        }

        if self.is("{") {
            return self.table_pattern();
        }

        if self.is("is") && self.is_type_at(1) {
            let mut kids = Kids::default();
            self.type_test(&mut kids);
            return self.finish("type_pattern", &kids);
        }

        self.expression()
    }

    fn table_pattern(&mut self) -> usize {
        self.nested(Self::fields_pattern)
    }

    fn fields_pattern(&mut self) -> usize {
        let mut kids = Kids::default();
        let open = self.anonymous();
        kids.add(open);

        while self.is_name() || self.token().kind == TokenKind::Keyword && self.is_at(1, "=") {
            let field = self.pattern_field();
            kids.field("field", field);

            if !self.is(",") && !self.is(";") {
                break;
            }

            let separator = self.anonymous();
            kids.add(separator);
        }

        let close = self.expect("}");
        kids.add(close);
        self.finish("table_pattern", &kids)
    }

    fn pattern_field(&mut self) -> usize {
        let mut kids = Kids::default();
        let name = self.leaf("identifier", true);
        kids.field("name", name);

        if self.is("=") {
            let equals = self.anonymous();

            let value = if self.is("{") {
                self.table_pattern()
            } else {
                self.expression()
            };

            kids.add(equals).field("value", value);
        } else if self.is("is") && self.is_type_at(1) {
            self.type_test(&mut kids);
        }

        self.finish("pattern_field", &kids)
    }

    fn case_clause(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.until_colon(true, |parser| parser.case_values(&mut kids));

        let colon = self.expect(":");
        kids.add(colon);
        self.body(&mut kids, &["case", "default"]);
        self.finish("case_clause", &kids)
    }

    fn export_statement(&mut self) -> usize {
        let keyword = self.anonymous();

        let declaration = match self.text() {
            "local" => self.local_statement(),
            "function" | "fn" => self.function_declaration(None),
            "class" => self.class_declaration(None),
            "enum" => self.enum_declaration(None),
            "record" if self.is_name_on_line(1) => self.record_declaration(),
            "type" if self.is_name_on_line(1) => self.type_statement(),
            _ if self.is_name() => {
                self.declared_names("variable_declaration", &mut Kids::default())
            }
            _ => self.missing("function_declaration", true),
        };

        self.finish(
            "export_statement",
            Kids::default().add(keyword).add(declaration),
        )
    }

    fn local_statement(&mut self) -> usize {
        match self.token_at(1) {
            next if matches!(self.text_of(next), "function" | "fn") => {
                let keyword = self.anonymous();
                self.function_declaration(Some(("local_declaration", keyword)))
            }
            next if self.text_of(next) == "class" && self.is_name_at(2) => {
                let keyword = self.anonymous();
                self.class_declaration(Some(keyword))
            }
            next if self.text_of(next) == "enum" && self.is_name_at(2) => {
                let keyword = self.anonymous();
                self.enum_declaration(Some(keyword))
            }
            _ if self.is_at(1, "{") || self.is_at(1, "[") => self.destructuring(),
            _ => self.guarded_declaration(),
        }
    }

    /// `local { name, who = author } = message` or `local [first, second] = list`.
    fn destructuring(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.destructured_fields(&mut kids);
        let equals = self.expect("=");
        let value = self.expression();
        kids.add(equals).field("value", value);
        self.finish("destructuring_declaration", &kids)
    }

    fn destructured_fields(&mut self, kids: &mut Kids) {
        let by_name = self.is("{");
        let open = self.anonymous();
        kids.add(open);

        while self.is_name() {
            let field = self.destructured_field(by_name);
            kids.field("field", field);

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        let close = self.expect(if by_name { "}" } else { "]" });
        kids.add(close);
    }

    fn unpacks(&self) -> bool {
        self.is("{") || self.is("[")
    }

    /// The name of a parameter, or `{ name, who = author }` in its place.
    fn parameter_name(&mut self) -> usize {
        if !self.unpacks() {
            return self.identifier();
        }

        let mut kids = Kids::default();
        self.destructured_fields(&mut kids);
        self.finish("destructured_parameter", &kids)
    }

    fn destructured_field(&mut self, by_name: bool) -> usize {
        let mut kids = Kids::default();
        let name = self.identifier();
        kids.field("name", name);

        if by_name && self.is("=") {
            let equals = self.anonymous();
            kids.add(equals);

            if self.is("[") {
                let open = self.anonymous();
                let key = self.expression();
                let close = self.expect("]");
                kids.add(open).field("key", key).add(close);
            } else {
                let key = self.identifier();
                kids.field("key", key);
            }
        } else if by_name {
            let key = self.same_name(name);
            kids.field("key", key);
        }

        self.finish("destructured_field", &kids)
    }

    /// A local, with the `else` that runs when its value is missing.
    fn guarded_declaration(&mut self) -> usize {
        let line_start = self.token().start;
        let declaration = self.variable_declaration("variable_declaration");

        if !self.is("else") || !self.owns_else(line_start) {
            return declaration;
        }

        let mut branch = Kids::default();
        let keyword = self.anonymous();
        branch.add(keyword);
        self.body(&mut branch, &[]);
        let end = self.expect("end");
        branch.add(end);
        let guard = self.finish("guard", &branch);

        self.nodes[guard].parent = Some(declaration);
        self.nodes[guard].field = Some("guard");
        self.nodes[declaration].end = self.nodes[guard].end;
        self.nodes[declaration].height = self.nodes[declaration]
            .height
            .max(self.nodes[guard].height + 1);
        self.nodes[declaration].children.push(guard);
        declaration
    }

    /// Whether the `else` on the line of a local belongs to it. Right in a branch of an `if` it
    /// ends that branch, unless the file only makes sense when the `else` is the local's own.
    fn owns_else(&mut self, declared: usize) -> bool {
        if self.source[self.tokens[self.at - 1].end..self.here()].contains('\n') {
            return false;
        }

        let Some(branch) = self.branch else {
            return true;
        };

        let is_unclear = self.source[branch..declared].contains('\n');
        self.met_unclear_guard |= is_unclear;
        is_unclear && self.prefers_guards
    }

    fn global_statement(&mut self) -> usize {
        if self.is_at(1, "function") || self.is_at(1, "fn") {
            let keyword = self.anonymous();
            return self.function_declaration(Some(("global_declaration", keyword)));
        }

        if self.is_at(1, "*") || self.is_at(1, "<") && self.is_at(4, "*") {
            let mut kids = Kids::default();
            let keyword = self.anonymous();
            kids.add(keyword);

            if self.is("<") {
                let attribute = self.attribute();
                kids.field("attribute", attribute);
            }

            let star = self.expect("*");
            kids.add(star);
            return self.finish("implicit_variable_declaration", &kids);
        }

        if !self.is_name_at(1) && !self.is_at(1, "<") {
            self.failed = true;
        }

        self.variable_declaration("variable_declaration")
    }

    fn variable_declaration(&mut self, kind: &'static str) -> usize {
        let keyword = self.anonymous();
        self.declared_names(kind, Kids::default().add(keyword))
    }

    fn declared_names(&mut self, kind: &'static str, kids: &mut Kids) -> usize {
        let names = self.attributed_names();

        if self.is("=") {
            let equals = self.anonymous();
            let values = self.expression_list(Some("value"));
            let mut assignment = Kids::default();
            assignment.add(names).field("operator", equals).add(values);
            let assigned = self.finish("assignment_statement", &assignment);
            kids.add(assigned);
        } else {
            kids.add(names);
        }

        self.finish(kind, kids)
    }

    fn attribute(&mut self) -> usize {
        let open = self.anonymous();
        let name = self.identifier();
        let close = self.expect(">");

        self.finish("attribute", Kids::default().add(open).add(name).add(close))
    }

    fn attributed_names(&mut self) -> usize {
        let mut kids = Kids::default();

        if self.is("<") {
            let attribute = self.attribute();
            kids.field("attribute", attribute);
        }

        loop {
            let name = self.identifier();
            kids.field("name", name);

            if self.is("<") {
                let attribute = self.attribute();
                kids.field("attribute", attribute);
            }

            if self.is(":") {
                let colon = self.anonymous();
                let hint = self.type_hint();
                kids.add(colon).field("type", hint);

                if self.is("<") {
                    let attribute = self.attribute();
                    kids.field("attribute", attribute);
                }
            }

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        self.finish("variable_list", &kids)
    }

    fn type_hint(&mut self) -> usize {
        self.nested(Self::any_type)
    }

    fn starts_type_at(&self, offset: usize) -> bool {
        self.is_name_at(offset)
            || self.is_string_at(offset)
            || ["{", "(", "function", "nil"]
                .iter()
                .any(|start| self.is_at(offset, start))
    }

    fn any_type(&mut self) -> usize {
        let mut kids = Kids::default();

        if self.is("?") {
            let optional = self.anonymous();
            kids.add(optional);
        }

        self.one_type(&mut kids);

        while self.is("|") && self.starts_type_at(1) {
            let bar = self.anonymous();
            kids.add(bar);
            self.one_type(&mut kids);
        }

        if self.is("?") {
            let optional = self.anonymous();
            kids.add(optional);
        }

        self.finish("type", &kids)
    }

    fn one_type(&mut self, kids: &mut Kids) {
        if self.is("(") {
            let open = self.anonymous();
            let inner = self.type_hint();
            let close = self.expect(")");
            kids.add(open).add(inner).add(close);
        } else if self.is_string_at(0) {
            let choice = self.string();
            kids.add(choice);
        } else if self.is("{") {
            self.table_shape(kids);
        } else if self.is("nil") {
            let name = self.leaf("identifier", true);
            kids.add(name);
        } else if self.is("function") {
            let name = self.leaf("identifier", true);
            kids.add(name);

            if self.is("(") {
                self.function_shape(kids);
            }
        } else {
            let name = self.identifier();
            kids.add(name);

            while self.is(".") && self.is_name_at(1) {
                let dot = self.anonymous();
                let name = self.identifier();
                kids.add(dot).add(name);
            }
        }

        self.list_marks(kids);
    }

    /// `[]` after a type, once for every list around it.
    fn list_marks(&mut self, kids: &mut Kids) {
        while self.is("[") && self.is_at(1, "]") {
            let open = self.anonymous();
            let close = self.anonymous();
            kids.add(open).add(close);
        }
    }

    /// `{ name: string, age: number }`.
    fn table_shape(&mut self, kids: &mut Kids) {
        let open = self.anonymous();
        kids.add(open);

        while !self.is("}") && self.is_at(1, ":") {
            let mut field = Kids::default();
            let name = self.leaf("identifier", true);
            field.field("name", name);
            self.hint_after_colon(&mut field, "type");
            let field = self.finish("shape_field", &field);
            kids.add(field);

            if self.is(",") || self.is(";") {
                let separator = self.anonymous();
                kids.add(separator);
            }
        }

        let close = self.expect("}");
        kids.add(close);
    }

    /// `(name: string, ...): number`.
    fn function_shape(&mut self, kids: &mut Kids) {
        let open = self.expect("(");
        kids.add(open);

        while !self.is(")") && !self.ended() {
            let parameter = if self.is("...") {
                self.leaf("vararg_expression", true)
            } else if self.is_name() && self.is_at(1, ":") {
                let mut parameter = Kids::default();
                let name = self.identifier();
                parameter.field("name", name);
                self.hint_after_colon(&mut parameter, "type");
                self.finish("shape_field", &parameter)
            } else {
                self.type_hint()
            };

            kids.add(parameter);

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        let close = self.expect(")");
        kids.add(close);

        if self.is(":") {
            let colon = self.anonymous();
            let returns = self.return_type();
            kids.add(colon).add(returns);
        }
    }

    /// The type that a function returns, or several in brackets.
    fn return_type(&mut self) -> usize {
        if !self.is("(") {
            return self.type_hint();
        }

        let mut kids = Kids::default();

        loop {
            let separator = self.anonymous();
            let hint = self.type_hint();
            kids.add(separator).add(hint);

            if !self.is(",") {
                break;
            }
        }

        let close = self.expect(")");
        kids.add(close);
        self.finish("type", &kids)
    }

    fn return_hint(&mut self, kids: &mut Kids) {
        if self.is(":") {
            let colon = self.anonymous();
            let returns = self.return_type();
            kids.add(colon).field("return_type", returns);
        }

        if self.is("<") && self.is_name_at(1) && self.is_at(2, ">") {
            let attribute = self.attribute();
            kids.field("attribute", attribute);
        }
    }

    fn function_keyword(&mut self) -> usize {
        if self.is("function") || self.is("fn") {
            self.anonymous()
        } else {
            self.missing("function", false)
        }
    }

    fn function_declaration(&mut self, scope: Option<(&'static str, usize)>) -> usize {
        let mut kids = Kids::default();

        if let Some((_, keyword)) = scope {
            kids.add(keyword);
        }

        let keyword = self.function_keyword();
        kids.add(keyword);

        let name = if scope.is_some() {
            self.identifier()
        } else {
            self.function_name()
        };

        kids.field("name", name);
        self.function_body(&mut kids);
        let id = self.finish("function_declaration", &kids);

        if let Some((field, _)) = scope {
            self.nodes[id].field = Some(field);
        }

        id
    }

    fn function_name(&mut self) -> usize {
        let mut name = self.identifier();

        loop {
            if self.is(".") {
                let dot = self.anonymous();
                let field = self.member_name();
                let mut kids = Kids::default();
                kids.field("table", name).add(dot).field("field", field);
                name = self.finish("dot_index_expression", &kids);
            } else if self.is(":") {
                let colon = self.anonymous();
                let method = self.member_name();
                let mut kids = Kids::default();
                kids.field("table", name).add(colon).field("method", method);
                return self.finish("method_index_expression", &kids);
            } else {
                return name;
            }
        }
    }

    fn function_body(&mut self, kids: &mut Kids) {
        let parameters = self.parameters();
        kids.field("parameters", parameters);

        self.return_hint(kids);
        self.body(kids, &[]);
        let end = self.expect("end");
        kids.add(end);
    }

    fn parameters(&mut self) -> usize {
        let mut kids = Kids::default();
        let open = self.expect("(");
        kids.add(open);

        while !self.is(")") && !self.ended() {
            if self.is("...") {
                let vararg = self.leaf("vararg_expression", true);
                kids.add(vararg);

                if self.is_name() {
                    let name = self.identifier();
                    kids.field("name", name);
                }
            } else if self.is_name() || self.unpacks() {
                let parameter = self.parameter();
                kids.add(parameter);
            } else {
                break;
            }

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        let close = self.expect(")");
        kids.add(close);
        self.finish("parameters", &kids)
    }

    fn parameter(&mut self) -> usize {
        let mut kids = Kids::default();

        if MODIFIERS.iter().any(|modifier| self.is(modifier)) && self.is_name_at(1) {
            let modifier = self.leaf("modifier", true);
            kids.field("modifier", modifier);
        }

        let name = self.parameter_name();
        kids.field("name", name);
        self.hint_after_colon(&mut kids, "type");

        if self.is("=") {
            let equals = self.anonymous();
            let default = self.expression();
            kids.add(equals).field("default", default);
        }

        self.finish("parameter", &kids)
    }

    fn class_declaration(&mut self, local: Option<usize>) -> usize {
        let mut kids = Kids::default();

        if let Some(keyword) = local {
            kids.add(keyword);
        }

        let keyword = self.expect_word("class");
        let name = self.dotted_name();
        kids.add(keyword).field("name", name);
        self.class_body(&mut kids);
        self.finish("class_declaration", &kids)
    }

    /// `class size = 1 end` where a value stands.
    fn class_expression(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.class_body(&mut kids);
        self.finish("class_expression", &kids)
    }

    fn dotted_name(&mut self) -> usize {
        let mut name = self.identifier();

        while self.is(".") {
            let dot = self.anonymous();
            let field = self.member_name();
            let mut kids = Kids::default();
            kids.field("table", name).add(dot).field("field", field);
            name = self.finish("dot_index_expression", &kids);
        }

        name
    }

    fn class_body(&mut self, kids: &mut Kids) {
        if self.is("extends") {
            let extends = self.anonymous();
            let parent = self.dotted_name();
            kids.add(extends).field("parent", parent);
        }

        if self.is("do") || self.is("begin") && !self.is_at(1, "=") && !self.is_at(1, ":") {
            let begin = self.anonymous();
            kids.add(begin);
        }

        while !self.is("end") && !self.ended() {
            let before = self.at;
            let member = self.class_member();
            kids.field("member", member);

            if self.at == before {
                let stray = self.error_token();
                kids.add(stray);
            }
        }

        let end = self.expect("end");
        kids.add(end);
    }

    fn class_member(&mut self) -> usize {
        if self.is(";") || self.is(",") {
            let separator = self.anonymous();
            return self.finish("empty_statement", Kids::default().add(separator));
        }

        let mut kids = Kids::default();

        if MODIFIERS.iter().any(|modifier| self.is(modifier)) && !self.is_at(1, "=") {
            let modifier = self.leaf("modifier", true);
            kids.field("modifier", modifier);
        }

        if self.is("function") || self.is("fn") && self.is_name_at(1) {
            let keyword = self.anonymous();
            let name = self.identifier();
            kids.add(keyword).field("name", name);
            self.function_body(&mut kids);
            return self.finish("method_declaration", &kids);
        }

        if self.is("[") {
            let open = self.anonymous();
            let key = self.enclosed(Self::expression);
            let close = self.expect("]");
            kids.add(open).field("key", key).add(close);
        } else {
            let name = self.field_name();
            kids.field("name", name);
        }

        self.hint_after_colon(&mut kids, "type");

        if self.is("=") {
            let equals = self.anonymous();
            let value = self.expression();
            kids.add(equals).field("value", value);
        }

        self.finish("field_declaration", &kids)
    }

    fn enum_declaration(&mut self, local: Option<usize>) -> usize {
        let mut kids = Kids::default();

        if let Some(keyword) = local {
            kids.add(keyword);
        }

        let keyword = self.expect_word("enum");
        kids.add(keyword);

        if self.is("class") {
            let class = self.anonymous();
            kids.add(class);
        }

        if self.is_name() && !self.is("begin") {
            let name = self.identifier();
            kids.field("name", name);
        }

        let begin = if self.is("do") {
            self.anonymous()
        } else {
            self.expect_word("begin")
        };

        kids.add(begin);

        while self.is_name() {
            let mut member = Kids::default();
            let name = self.identifier();
            member.field("name", name);

            if self.is("=") {
                let equals = self.anonymous();
                let value = self.expression();
                member.add(equals).field("value", value);
            }

            let member = self.finish("enum_member", &member);
            kids.field("member", member);

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        let end = self.expect("end");
        kids.add(end);
        self.finish("enum_declaration", &kids)
    }

    fn expression_statement(&mut self) -> usize {
        let first = if self.is("++") {
            self.unary()
        } else if self.starts_prefix() || self.is_text() || self.is("$") {
            self.simple()
        } else {
            return self.error_token();
        };

        if self.is(",") || self.is("=") {
            let mut names = Kids::default();
            names.field("name", first);

            while self.is(",") {
                let comma = self.anonymous();
                let name = self.prefix_expression();
                names.add(comma).field("name", name);
            }

            let list = self.finish("variable_list", &names);
            let equals = self.expect("=");
            let values = self.expression_list(Some("value"));
            let mut kids = Kids::default();
            kids.add(list).field("operator", equals).add(values);
            return self.finish("assignment_statement", &kids);
        }

        if COMPOUND.iter().any(|operator| self.is(operator)) {
            let operator = self.anonymous();
            let value = self.expression();
            let mut kids = Kids::default();
            kids.field("name", first)
                .field("operator", operator)
                .field("value", value);
            return self.finish("compound_assignment_statement", &kids);
        }

        if !STATEMENT_VALUES.contains(&self.nodes[first].kind) {
            self.failed = true;
            let mut kids = Kids::default();
            kids.add(first);
            return self.finish("ERROR", &kids);
        }

        first
    }

    fn expression_list(&mut self, field: Option<&'static str>) -> usize {
        let mut kids = Kids::default();

        loop {
            let value = self.expression();

            match field {
                Some(name) => kids.field(name, value),
                None => kids.add(value),
            };

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            kids.add(comma);
        }

        self.finish("expression_list", &kids)
    }

    fn starts_prefix(&self) -> bool {
        self.is_name() || self.is("(")
    }

    fn is_text(&self) -> bool {
        matches!(
            self.token().kind,
            TokenKind::QuotedString | TokenKind::BlockString | TokenKind::InterpolationStart
        )
    }

    fn is_choice(&self) -> bool {
        self.at.checked_sub(1).is_some_and(|before| {
            crate::choices::starts_choice(
                self.source,
                self.tokens[before],
                self.token(),
                self.token_at(1),
            )
        })
    }

    /// `.Text`, a choice without the name of its enum.
    fn choice(&mut self) -> usize {
        let mut kids = Kids::default();
        let dot = self.anonymous();
        let name = self.leaf("identifier", true);
        kids.add(dot).field("field", name);
        self.finish("choice_expression", &kids)
    }

    fn starts_expression(&self) -> bool {
        if self.is_choice() {
            return true;
        }

        let token = self.token();

        match token.kind {
            TokenKind::Name
            | TokenKind::Number
            | TokenKind::QuotedString
            | TokenKind::BlockString
            | TokenKind::InterpolationStart => true,
            TokenKind::Keyword => {
                matches!(
                    self.text(),
                    "nil" | "true" | "false" | "function" | "not" | "if"
                )
            }
            TokenKind::Symbol => {
                matches!(
                    self.text(),
                    "(" | "{" | "-" | "#" | "~" | "!" | "..." | "|" | "+" | "++" | "$"
                ) || self.starts_list()
            }
            _ => false,
        }
    }

    fn starts_list(&self) -> bool {
        self.is("[") && self.is_at(1, "for")
    }

    fn expression(&mut self) -> usize {
        self.binary(0)
    }

    fn binary(&mut self, lowest: u8) -> usize {
        self.nested(|parser| parser.operands(lowest))
    }

    fn operands(&mut self, lowest: u8) -> usize {
        let mut left = self.unary();

        loop {
            if self.is("?") && lowest <= TERNARY {
                left = self.ternary(left);
                continue;
            }

            let Some((level, right)) = binary_level(self.text()).filter(|_| self.is_operator())
            else {
                return left;
            };

            if level < lowest {
                return left;
            }

            let operator = self.anonymous();

            let above = match self.nodes[operator].kind {
                "**" | "<=>" | "instanceof" => ABOVE_COMPARISON,
                _ if right => level,
                _ => level + 1,
            };

            let rhs = self.binary(above);
            let mut kids = Kids::default();
            kids.field("left", left)
                .field("operator", operator)
                .field("right", rhs);
            left = self.finish("binary_expression", &kids);
        }
    }

    fn is_operator(&self) -> bool {
        match self.token().kind {
            TokenKind::Symbol | TokenKind::Keyword => true,
            TokenKind::Name => !self.continues_expression(1) || self.is_at(1, "("),
            _ => false,
        }
    }

    fn ternary(&mut self, condition: usize) -> usize {
        let question = self.anonymous();
        let consequence = self.until_colon(true, |parser| parser.binary(TERNARY + 1));
        let colon = self.expect(":");
        let alternative = self.binary(TERNARY);
        let mut kids = Kids::default();
        kids.field("condition", condition)
            .add(question)
            .field("consequence", consequence)
            .add(colon)
            .field("alternative", alternative);
        self.finish("ternary_expression", &kids)
    }

    fn unary(&mut self) -> usize {
        if self.is("if") {
            return self.if_expression();
        }

        if UNARY.iter().any(|operator| self.is(operator)) {
            let operator = self.anonymous();
            let operand = self.binary(UNARY_LEVEL);
            let mut kids = Kids::default();
            kids.field("operator", operator).field("operand", operand);
            return self.finish("unary_expression", &kids);
        }

        let value = self.simple();

        if self.is("in") {
            return self.membership(value);
        }

        if self.is("is") && self.is_type_at(1) {
            return self.record_test(value);
        }

        value
    }

    /// `if ready then 1 else 2 end` where a value stands.
    fn if_expression(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        let condition = self.enclosed(Self::expression);
        let then = self.expect("then");
        let consequence = self.enclosed(Self::expression);
        let other = self.expect("else");
        let alternative = self.enclosed(Self::expression);
        let end = self.expect("end");
        kids.add(keyword)
            .field("condition", condition)
            .add(then)
            .field("consequence", consequence)
            .add(other)
            .field("alternative", alternative)
            .add(end);
        self.finish("if_expression", &kids)
    }

    /// `name in names`.
    fn membership(&mut self, value: usize) -> usize {
        let operator = self.anonymous();
        let collection = self.simple();
        let mut kids = Kids::default();
        kids.field("value", value)
            .field("operator", operator)
            .field("collection", collection);
        self.finish("membership_expression", &kids)
    }

    fn is_type_at(&self, offset: usize) -> bool {
        self.is_name_at(offset) || self.is_at(offset, "nil") || self.is_at(offset, "function")
    }

    fn type_test(&mut self, kids: &mut Kids) {
        let keyword = self.anonymous();
        let record = self.leaf("identifier", true);
        kids.add(keyword).field("record", record);
        self.list_marks(kids);
    }

    fn record_test(&mut self, value: usize) -> usize {
        let mut kids = Kids::default();
        kids.field("value", value);
        self.type_test(&mut kids);
        self.finish("record_test", &kids)
    }

    fn simple(&mut self) -> usize {
        let value = self.plain_value();

        match self.nodes[value].kind {
            "string" | "interpolated_string"
                if [":", "[", "|>"].iter().any(|next| self.is(next)) =>
            {
                self.suffixes(value, false)
            }
            "table_constructor" | "list_expression"
                if [":", "[", ".", "|>"].iter().any(|next| self.is(next)) =>
            {
                self.suffixes(value, false)
            }
            "vararg_expression" | "new_expression" | "constant_call" => self.suffixes(value, false),
            _ => value,
        }
    }

    fn plain_value(&mut self) -> usize {
        let token = self.token();

        match (token.kind, self.text()) {
            (TokenKind::Keyword, "nil") => self.leaf("nil", true),
            (TokenKind::Keyword, "true") => self.leaf("true", true),
            (TokenKind::Keyword, "false") => self.leaf("false", true),
            (TokenKind::Number, _) => self.leaf("number", true),
            (TokenKind::QuotedString | TokenKind::BlockString, _) => self.string(),
            (TokenKind::InterpolationStart, _) => self.interpolated_string(),
            (TokenKind::Symbol, "...") => self.leaf("vararg_expression", true),
            (TokenKind::Symbol, "{") => self.table_constructor(),
            (TokenKind::Symbol, "[") if self.is_at(1, "for") => self.list_expression(),
            (TokenKind::Symbol, "|") => self.lambda(),
            (TokenKind::Keyword, "function") => self.function_definition(),
            (TokenKind::Name, "fn") if self.is_at(1, "(") => self.function_definition(),
            (TokenKind::Symbol, "$") => self.constant_call(),
            (TokenKind::Name, "class") if !self.continues_expression(1) => self
                .attempt(Self::class_expression)
                .unwrap_or_else(|| self.prefix_expression()),
            (TokenKind::Name, "new") if self.is_name_at(1) || self.is_at(1, "(") => self
                .attempt(Self::new_expression)
                .unwrap_or_else(|| self.prefix_expression()),
            (TokenKind::Name, "match") if self.opens_match() => self.match_expression(),
            (TokenKind::Name, "switch") => self
                .attempt(Self::switch_expression)
                .unwrap_or_else(|| self.prefix_expression()),
            (TokenKind::Name, "try") if self.is_name_on_line(1) => self.try_expression(),
            _ if self.starts_prefix() => self.prefix_expression(),
            _ if self.is_choice() => self.choice(),
            _ => self.missing("expression", true),
        }
    }

    fn function_definition(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.function_body(&mut kids);
        self.finish("function_definition", &kids)
    }

    fn lambda(&mut self) -> usize {
        let mut kids = Kids::default();
        let open = self.anonymous();
        kids.add(open);

        if self.is_name() || self.is("...") || self.unpacks() {
            let parameters = self.lambda_parameters();
            kids.field("parameters", parameters);
        }

        let close = self.expect("|");
        kids.add(close);
        self.return_hint(&mut kids);
        let arrow = self.expect("->");
        kids.add(arrow);

        if self.is("do") {
            let keyword = self.anonymous();
            kids.add(keyword);
            self.body(&mut kids, &[]);
            let end = self.expect("end");
            kids.add(end);
        } else {
            let body = self.expression();
            kids.field("body", body);
        }

        self.finish("lambda_expression", &kids)
    }

    fn lambda_parameters(&mut self) -> usize {
        let mut names = Kids::default();

        loop {
            if self.is("...") {
                let vararg = self.leaf("vararg_expression", true);
                names.add(vararg);

                if self.is_name() {
                    let name = self.identifier();
                    names.field("name", name);
                }
            } else {
                let name = self.parameter_name();
                names.field("name", name);
                self.hint_after_colon(&mut names, "type");
            }

            if self.is("=") {
                let equals = self.anonymous();
                let default = self.binary(ABOVE_BAR);
                names.add(equals).field("default", default);
            }

            if !self.is(",") {
                break;
            }

            let comma = self.anonymous();
            names.add(comma);
        }

        self.finish("lambda_parameters", &names)
    }

    /// `$tostring(1)`, which the compiler works out.
    fn constant_call(&mut self) -> usize {
        let mut kids = Kids::default();
        let dollar = self.anonymous();
        let start = self.here();

        while self.is_name() && self.is_at(1, ".") {
            self.at += 2;
        }

        let name = if self.is_name() {
            self.leaf("constant_name", true)
        } else {
            self.missing("constant_name", true)
        };

        self.nodes[name].start = start;
        let arguments = self.arguments();
        kids.add(dollar)
            .field("name", name)
            .field("arguments", arguments);
        self.finish("constant_call", &kids)
    }

    fn new_expression(&mut self) -> usize {
        let keyword = self.anonymous();

        let class = if self.is("(") {
            self.brackets()
        } else {
            self.dotted_name()
        };

        let arguments = self.arguments();
        let mut kids = Kids::default();
        kids.add(keyword)
            .field("class", class)
            .field("arguments", arguments);
        self.finish("new_expression", &kids)
    }

    fn string(&mut self) -> usize {
        let token = self.token();
        let text = self.text_of(token).to_owned();

        let level = if token.kind == TokenKind::BlockString {
            text[1..].bytes().take_while(|&byte| byte == b'=').count() + 2
        } else {
            1
        };

        let content_end = if token.closed {
            token.end - level
        } else {
            token.end
        };

        let opening = self.push(
            if level == 1 { word_quote(&text) } else { "[[" },
            false,
            token.start,
            token.start + level,
        );
        let mut kids = Kids::default();
        kids.field("start", opening);

        if content_end > token.start + level {
            let content = self.push("string_content", true, token.start + level, content_end);

            if level == 1 {
                self.escapes(content);
            }

            kids.field("content", content);
        }

        if token.closed {
            let closing = self.push(
                if level == 1 { word_quote(&text) } else { "]]" },
                false,
                content_end,
                token.end,
            );
            kids.field("end", closing);
        }

        self.at += 1;
        self.finish("string", &kids)
    }

    fn escapes(&mut self, content: usize) {
        let (start, end) = (self.nodes[content].start, self.nodes[content].end);
        let bytes = self.source.as_bytes();
        let mut index = start;
        let mut found = Vec::new();

        while index < end {
            if bytes[index] == b'\\' {
                let finish = escape_end(bytes, index).min(end);
                found.push(self.push("escape_sequence", true, index, finish));
                index = finish;
            } else {
                index += 1;
            }
        }

        for escape in &found {
            self.nodes[*escape].parent = Some(content);
        }

        self.nodes[content].children = found;
    }

    fn interpolated_string(&mut self) -> usize {
        let mut kids = Kids::default();
        let opening = self.leaf("$\"", false);
        kids.add(opening);

        loop {
            match self.token().kind {
                TokenKind::StringContent => {
                    let content = self.leaf("string_content", true);
                    kids.add(content);
                }
                TokenKind::Escape => {
                    let escape = self.leaf("escape_sequence", true);
                    kids.add(escape);
                }
                TokenKind::InterpolationOpen => {
                    let open = self.leaf("{", false);
                    let value = self.expression();
                    let format = (self.token().kind == TokenKind::InterpolationFormat)
                        .then(|| self.leaf("interpolation_format", true));

                    let close = if self.token().kind == TokenKind::InterpolationClose {
                        self.leaf("}", false)
                    } else {
                        self.missing("}", false)
                    };

                    let mut part = Kids::default();
                    part.add(open).field("value", value);

                    if let Some(format) = format {
                        part.field("format", format);
                    }

                    part.add(close);
                    let interpolation = self.finish("interpolation", &part);
                    kids.add(interpolation);
                }
                TokenKind::InterpolationEnd => {
                    let closing = self.leaf("\"", false);
                    kids.add(closing);
                    break;
                }
                _ => {
                    let closing = self.missing("\"", false);
                    kids.add(closing);
                    break;
                }
            }
        }

        self.finish("interpolated_string", &kids)
    }

    fn table_constructor(&mut self) -> usize {
        let mut kids = Kids::default();
        let open = self.anonymous();
        kids.add(open);

        while !self.is("}") && !self.ended() {
            let before = self.at;

            let field = if kids.0.len() == 1 && self.is("..") {
                self.record_copy()
            } else {
                self.enclosed(Self::table_field)
            };

            kids.add(field);

            if self.is(",") || self.is(";") {
                let separator = self.anonymous();
                kids.add(separator);
            } else if self.at == before || !self.is("}") {
                break;
            }
        }

        let close = self.expect("}");
        kids.add(close);
        self.finish("table_constructor", &kids)
    }

    /// `..old` at the start of a record.
    fn record_copy(&mut self) -> usize {
        let mut kids = Kids::default();
        let dots = self.anonymous();
        let value = self.enclosed(Self::expression);
        kids.add(dots).field("value", value);
        self.finish("record_copy", &kids)
    }

    /// Whether a field stops after its `=`, as in `{ title= }`, which takes the variable `title`.
    fn ends_field(&self) -> bool {
        self.is(",") || self.is(";") || self.is("}")
    }

    /// The other thing that a name written once stands for.
    fn same_name(&mut self, name: usize) -> usize {
        let (start, end) = (self.nodes[name].start, self.nodes[name].end);
        self.push("identifier", true, start, end)
    }

    /// A name before a `=`, which may be a word that means something elsewhere.
    fn field_name(&mut self) -> usize {
        if self.token().kind == TokenKind::Keyword && self.is_at(1, "=") {
            self.leaf("identifier", true)
        } else {
            self.identifier()
        }
    }

    fn names_function(&self) -> bool {
        let offset = usize::from(self.is("static"));

        self.is_at(offset, "function") && self.is_name_at(offset + 1)
            || self.is_at(offset, "fn")
                && self.is_name_at(offset + 1)
                && self.is_at(offset + 2, "(")
    }

    fn table_field(&mut self) -> usize {
        if self.names_function() {
            return self.class_member();
        }

        let mut kids = Kids::default();

        if self.is("[") && !self.starts_list() {
            let open = self.anonymous();
            let key = self.expression();
            let close = self.expect("]");
            let equals = self.expect("=");
            let value = self.expression();
            kids.add(open)
                .field("name", key)
                .add(close)
                .field("operator", equals)
                .field("value", value);
        } else if matches!(self.token().kind, TokenKind::Name | TokenKind::Keyword)
            && self.is_at(1, "=")
        {
            let name = self.field_name();
            let equals = self.anonymous();

            if self.ends_field() {
                let value = self.same_name(name);
                kids.field("name", name).field("value", value).add(equals);
            } else {
                let value = self.expression();
                kids.field("name", name).add(equals).field("value", value);
            }
        } else {
            let value = self.expression();
            kids.field("value", value);
        }

        self.finish("field", &kids)
    }

    fn starts_arguments(&self) -> bool {
        matches!(
            self.token().kind,
            TokenKind::QuotedString | TokenKind::BlockString
        ) || self.is("(")
            || self.is("{")
    }

    fn arguments(&mut self) -> usize {
        let mut kids = Kids::default();

        if self.is("{") {
            let table = self.table_constructor();
            kids.add(table);
        } else if matches!(
            self.token().kind,
            TokenKind::QuotedString | TokenKind::BlockString
        ) {
            let text = self.string();
            kids.add(text);
        } else {
            let open = self.expect("(");
            kids.add(open);

            if !self.is(")") {
                loop {
                    let value = if self.is_name() && self.is_at(1, "=") {
                        self.named_argument()
                    } else {
                        self.enclosed(Self::expression)
                    };

                    kids.add(value);

                    if !self.is(",") {
                        break;
                    }

                    let comma = self.anonymous();
                    kids.add(comma);
                }
            }

            let close = self.expect(")");
            kids.add(close);

            if self.is_trailing_block() {
                let block = self.trailing_block();
                kids.add(block);
            }
        }

        self.finish("arguments", &kids)
    }

    /// `name = value` in a call, for the parameter with that name.
    fn named_argument(&mut self) -> usize {
        let mut kids = Kids::default();
        let name = self.identifier();
        let equals = self.anonymous();
        let value = self.enclosed(Self::expression);
        kids.field("name", name).add(equals).field("value", value);
        self.finish("named_argument", &kids)
    }

    fn is_trailing_block(&self) -> bool {
        !self.in_header
            && self.at > 0
            && self.is("do")
            && !self.source[self.tokens[self.at - 1].end..self.here()].contains('\n')
    }

    /// `f(500) do ... end`: the block is the call's last argument, a function without parameters.
    fn trailing_block(&mut self) -> usize {
        let mut kids = Kids::default();
        let keyword = self.anonymous();
        kids.add(keyword);
        self.body(&mut kids, &[]);
        let end = self.expect("end");
        kids.add(end);
        self.finish("function_definition", &kids)
    }

    fn brackets(&mut self) -> usize {
        let open = self.anonymous();
        let inner = self.enclosed(Self::condition);
        let close = self.expect(")");
        self.finish(
            "parenthesized_expression",
            Kids::default().add(open).add(inner).add(close),
        )
    }

    fn primary(&mut self) -> usize {
        if self.is("(") {
            self.brackets()
        } else {
            self.identifier()
        }
    }

    fn prefix_expression(&mut self) -> usize {
        let node = self.primary();

        self.suffixes(node, false)
    }

    /// `value |> string.rep|3|`.
    fn pipe(&mut self, value: usize) -> usize {
        let mut kids = Kids::default();
        let operator = self.anonymous();
        let function = self.piped_function();
        kids.field("value", value)
            .field("operator", operator)
            .field("function", function);

        if self.is("|") {
            let mut arguments = Kids::default();

            loop {
                let separator = self.anonymous();
                let argument = self.binary(ABOVE_BAR);
                arguments.add(separator).add(argument);

                if !self.is(",") {
                    break;
                }
            }

            let close = self.expect("|");
            arguments.add(close);
            let arguments = self.finish("pipe_arguments", &arguments);
            kids.field("arguments", arguments);
        }

        self.finish("pipe_expression", &kids)
    }

    fn piped_function(&mut self) -> usize {
        if !self.stops_at_colon && self.is_name() && self.is_at(1, ":") {
            let table = self.identifier();
            let colon = self.anonymous();
            let method = self.member_name();
            let mut kids = Kids::default();
            kids.field("table", table)
                .add(colon)
                .field("method", method);
            return self.finish("method_index_expression", &kids);
        }

        if self.starts_prefix() && !self.is("fn") {
            let function = self.primary();
            self.suffixes(function, true)
        } else {
            self.simple()
        }
    }

    fn ends_pipe(&self) -> bool {
        self.is("(") || self.is("|>")
    }

    fn suffixes(&mut self, mut node: usize, is_piped: bool) -> usize {
        loop {
            if is_piped && self.ends_pipe() {
                return node;
            }

            if self.is("|>") {
                node = self.pipe(node);

                if self.starts_arguments() {
                    return node;
                }
            } else if self.is("++")
                && matches!(self.nodes[node].kind, "identifier" | "dot_index_expression")
            {
                let operator = self.anonymous();
                let mut kids = Kids::default();
                kids.field("operand", node).field("operator", operator);
                node = self.finish("increment_expression", &kids);
            } else if self.is(".") || self.is("?.") {
                let kind = if self.is(".") {
                    "dot_index_expression"
                } else {
                    "safe_index_expression"
                };

                let dot = self.anonymous();
                let field = self.member_name();
                let mut kids = Kids::default();
                kids.field("table", node).add(dot).field("field", field);
                node = self.finish(kind, &kids);
            } else if self.is("[") && self.is_at(1, "]") {
                let open = self.anonymous();
                let close = self.anonymous();
                let mut kids = Kids::default();
                kids.field("table", node).add(open).add(close);
                self.failed |= !self.is("=");
                return self.finish("append_expression", &kids);
            } else if self.is("[") || self.is("?") && self.is_at(1, "[") {
                let mut kids = Kids::default();
                kids.field("table", node);

                if self.is("?") {
                    let optional = self.anonymous();
                    kids.add(optional);
                }

                let open = self.anonymous();
                let key = self.enclosed(Self::expression);
                let close = self.expect("]");
                kids.add(open).field("field", key).add(close);
                node = self.finish("bracket_index_expression", &kids);
            } else if (self.is(":") || self.is("?:"))
                && !self.stops_at_colon
                && self.is_word_at(1)
                && self.calls_method_at(2)
            {
                let colon = self.anonymous();
                let method = self.member_name();
                let mut index = Kids::default();
                index
                    .field("table", node)
                    .add(colon)
                    .field("method", method);
                let name = self.finish("method_index_expression", &index);
                let mut kids = Kids::default();
                kids.field("name", name);

                if self.is("?") {
                    let optional = self.anonymous();
                    kids.add(optional);
                }

                let arguments = self.arguments();
                kids.field("arguments", arguments);
                node = self.finish("function_call", &kids);
            } else if self.starts_arguments() {
                let arguments = self.arguments();
                let mut kids = Kids::default();
                kids.field("name", node).field("arguments", arguments);
                node = self.finish("function_call", &kids);
            } else {
                return node;
            }
        }
    }

    fn is_word_at(&self, offset: usize) -> bool {
        matches!(
            self.token_at(offset).kind,
            TokenKind::Name | TokenKind::Keyword
        )
    }

    /// Whether a method is called there, as in `value:name()` or `value:name?()`.
    fn calls_method_at(&self, offset: usize) -> bool {
        let is_joined =
            |offset: usize| self.token_at(offset - 1).end == self.token_at(offset).start;

        self.calls_at(offset)
            || self.is_at(offset, "?")
                && is_joined(offset)
                && is_joined(offset + 1)
                && self.calls_at(offset + 1)
    }

    fn calls_at(&self, offset: usize) -> bool {
        let token = self.token_at(offset);

        matches!(token.kind, TokenKind::QuotedString | TokenKind::BlockString)
            || self.is_at(offset, "(")
            || self.is_at(offset, "{")
    }
}

fn word_quote(text: &str) -> &'static str {
    if text.starts_with('\'') { "'" } else { "\"" }
}
