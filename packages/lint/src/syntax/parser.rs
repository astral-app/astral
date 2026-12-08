use super::lexer::{Kind, Token, tokenize};
use super::tree::{
    Binding, Block, Branch, Comment, Expression, Field, FieldKind, Function, FunctionName,
    Parameter, Part, Statement, StatementKind,
};

const BLOCK_ENDS: [&str; 4] = ["end", "else", "elseif", "until"];
const COMPOUND: [&str; 12] = [
    "+=", "-=", "*=", "/=", "//=", "%=", "^=", "..=", "|=", "&=", "<<=", "??=",
];
const UNARY: [&str; 5] = ["not", "-", "#", "~", "!"];
const UNARY_PRIORITY: u8 = 12;

struct Parser {
    tokens: Vec<Token>,
    position: usize,
    orphans: Vec<Comment>,
    previous_end: usize,
}

fn binary_priority(operator: &str) -> Option<(u8, u8)> {
    Some(match operator {
        "or" | "??" => (1, 1),
        "and" => (2, 2),
        "<" | ">" | "<=" | ">=" | "~=" | "!=" | "==" => (3, 3),
        "|" => (4, 4),
        "~" => (5, 5),
        "&" => (6, 6),
        "<<" | ">>" => (7, 7),
        ".." => (9, 8),
        "+" | "-" => (10, 10),
        "*" | "/" | "//" | "%" => (11, 11),
        "^" => (14, 13),
        _ => return None,
    })
}

pub fn priority_of(operator: &str) -> u8 {
    binary_priority(operator).map_or(0, |(left, _)| left)
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn peek_at(&self, offset: usize) -> &Token {
        let index = (self.position + offset).min(self.tokens.len() - 1);
        &self.tokens[index]
    }

    fn is(&self, text: &str) -> bool {
        let token = self.peek();
        matches!(token.kind, Kind::Symbol | Kind::Keyword) && token.text == text
    }

    fn is_name(&self) -> bool {
        self.peek().kind == Kind::Name
    }

    fn is_word(&self, offset: usize, text: &str) -> bool {
        let token = self.peek_at(offset);
        token.kind == Kind::Name && token.text == text
    }

    fn class_follows(&self, offset: usize) -> bool {
        self.is_word(offset, "class") && self.peek_at(offset + 1).kind == Kind::Name
    }

    fn class(&mut self, local: bool) -> Result<StatementKind, String> {
        self.advance();
        let name = self.name()?;
        let parent = if self.is_word(0, "extends") {
            self.advance();
            Some(self.suffixed()?)
        } else {
            None
        };
        let body = self.block()?;
        self.expect("end")?;
        Ok(StatementKind::Class {
            local,
            name,
            parent,
            body,
        })
    }

    fn new_expression(&mut self) -> Result<Expression, String> {
        self.advance();
        let mut class = Expression::Name { name: self.name()? };
        while self.is(".") {
            self.advance();
            let name = self.member_name()?;
            class = Expression::Member {
                object: Box::new(class),
                name,
            };
        }
        let arguments = if self.is("(") {
            self.arguments()?.0
        } else {
            Vec::new()
        };
        Ok(Expression::New {
            class: Box::new(class),
            arguments,
        })
    }

    fn advance(&mut self) -> Token {
        let mut token = self.tokens[self.position].clone();
        self.orphans
            .append(&mut self.tokens[self.position].comments);
        token.comments.clear();
        if token.kind != Kind::End {
            self.position += 1;
            self.previous_end = token.end;
        }
        token
    }

    fn error(&self, expected: &str) -> String {
        let token = self.peek();
        let found = if token.kind == Kind::End {
            "the end of the file".to_owned()
        } else {
            format!("'{}'", token.text)
        };
        format!("expected {expected} near {found} on line {}", token.line)
    }

    fn expect(&mut self, text: &str) -> Result<Token, String> {
        if self.is(text) {
            Ok(self.advance())
        } else {
            Err(self.error(&format!("'{text}'")))
        }
    }

    fn accept(&mut self, text: &str) -> bool {
        let found = self.is(text);
        if found {
            self.advance();
        }
        found
    }

    fn name(&mut self) -> Result<String, String> {
        if self.is_name() {
            Ok(self.advance().text)
        } else {
            Err(self.error("a name"))
        }
    }

    fn take_leading(&mut self) -> (Vec<Comment>, bool, bool) {
        let token = &mut self.tokens[self.position];
        let comments = std::mem::take(&mut token.comments);
        let blank = comments
            .first()
            .map_or(token.blank_before, |first| first.blank_before);
        let blank_after_comments = !comments.is_empty() && token.blank_before;
        (comments, blank, blank_after_comments)
    }

    fn take_trailing(&mut self) -> Option<Comment> {
        let token = &mut self.tokens[self.position];
        if token
            .comments
            .first()
            .is_some_and(|comment| comment.same_line)
        {
            let mut comment = token.comments.remove(0);
            if let Some(next) = token.comments.first_mut() {
                next.blank_before = false;
            }
            comment.same_line = false;
            Some(comment)
        } else {
            None
        }
    }

    fn at_block_end(&self) -> bool {
        let token = self.peek();
        token.kind == Kind::End
            || token.kind == Kind::Keyword && BLOCK_ENDS.contains(&token.text.as_str())
    }

    fn block(&mut self) -> Result<Block, String> {
        let mut statements = Vec::new();
        loop {
            while self.is(";") {
                self.advance();
            }
            if self.at_block_end() {
                break;
            }
            let last = self.is("return");
            statements.push(self.statement()?);
            if last {
                while self.is(";") {
                    self.advance();
                }
                if !self.at_block_end() {
                    return Err(self.error("the block to end after return"));
                }
            }
        }
        let comments_after = std::mem::take(&mut self.tokens[self.position].comments);
        Ok(Block {
            statements,
            comments_after,
        })
    }

    fn statement(&mut self) -> Result<Statement, String> {
        let (comments, blank_before, blank_after_comments) = self.take_leading();
        let start = self.peek().start;
        self.orphans.clear();
        let kind = self.statement_kind()?;
        let end = self.previous_end;
        let inner_comments = std::mem::take(&mut self.orphans);
        let trailing = self.take_trailing();
        Ok(Statement {
            kind,
            comments,
            inner_comments,
            trailing,
            blank_before,
            blank_after_comments,
            span: Some([start, end]),
        })
    }

    fn statement_kind(&mut self) -> Result<StatementKind, String> {
        let token = self.peek().clone();
        if token.kind == Kind::Keyword {
            match token.text.as_str() {
                "local" => return self.local(),
                "fn" | "function" => return self.function_statement(),
                "if" => return self.if_statement(),
                "while" => {
                    self.advance();
                    let condition = self.expression()?;
                    self.expect("do")?;
                    let body = self.block()?;
                    self.expect("end")?;
                    return Ok(StatementKind::While { condition, body });
                }
                "do" => {
                    self.advance();
                    let body = self.block()?;
                    self.expect("end")?;
                    return Ok(StatementKind::Do { body });
                }
                "repeat" => {
                    self.advance();
                    let body = self.block()?;
                    self.expect("until")?;
                    let condition = self.expression()?;
                    return Ok(StatementKind::Repeat { body, condition });
                }
                "for" => return self.for_statement(),
                "return" => {
                    self.advance();
                    let values = if self.at_block_end() || self.is(";") {
                        Vec::new()
                    } else {
                        self.expression_list()?
                    };
                    return Ok(StatementKind::Return { values });
                }
                "break" => {
                    self.advance();
                    return Ok(StatementKind::Break);
                }
                "continue" => {
                    self.advance();
                    return Ok(StatementKind::Continue);
                }
                "goto" => {
                    self.advance();
                    let label = self.name()?;
                    return Ok(StatementKind::Goto { label });
                }
                _ => {}
            }
        }
        if self.class_follows(0) {
            return self.class(false);
        }
        if self.is("::") {
            self.advance();
            let label = self.name()?;
            self.expect("::")?;
            return Ok(StatementKind::Label { label });
        }
        self.expression_statement()
    }

    fn hint(&mut self) -> Result<Option<String>, String> {
        if !self.accept(":") {
            return Ok(None);
        }
        let mut hint = String::new();
        if self.accept("?") {
            hint.push('?');
        }
        hint.push_str(&self.type_name()?);
        while self.is("|") {
            self.advance();
            hint.push('|');
            hint.push_str(&self.type_name()?);
        }
        Ok(Some(hint))
    }

    fn type_name(&mut self) -> Result<String, String> {
        let token = self.peek().clone();
        if token.kind == Kind::Name || token.kind == Kind::Keyword {
            self.advance();
            Ok(token.text)
        } else {
            Err(self.error("a type"))
        }
    }

    fn local(&mut self) -> Result<StatementKind, String> {
        self.expect("local")?;
        if self.class_follows(0) {
            return self.class(true);
        }
        if self.is("fn") || self.is("function") {
            self.advance();
            let name = self.name()?;
            let function = self.function_body()?;
            return Ok(StatementKind::LocalFunction { name, function });
        }
        let mut bindings = Vec::new();
        loop {
            let name = self.name()?;
            let attribute = if self.is("<") {
                self.advance();
                let attribute = self.name()?;
                self.expect(">")?;
                Some(attribute)
            } else {
                None
            };
            let hint = self.hint()?;
            bindings.push(Binding {
                name,
                attribute,
                hint,
            });
            if !self.accept(",") {
                break;
            }
        }
        let values = if self.accept("=") {
            self.expression_list()?
        } else {
            Vec::new()
        };
        Ok(StatementKind::Local { bindings, values })
    }

    fn function_statement(&mut self) -> Result<StatementKind, String> {
        self.advance();
        let mut path = vec![self.name()?];
        while self.accept(".") {
            path.push(self.name()?);
        }
        let method = if self.accept(":") {
            Some(self.name()?)
        } else {
            None
        };
        let function = self.function_body()?;
        Ok(StatementKind::Function {
            name: FunctionName { path, method },
            function,
        })
    }

    fn function_body(&mut self) -> Result<Function, String> {
        self.expect("(")?;
        let mut parameters = Vec::new();
        let mut vararg = false;
        if !self.is(")") {
            loop {
                if self.accept("...") {
                    vararg = true;
                    break;
                }
                let name = self.name()?;
                let hint = self.hint()?;
                let default = if self.accept("=") {
                    Some(self.expression()?)
                } else {
                    None
                };
                parameters.push(Parameter {
                    name,
                    hint,
                    default,
                });
                if !self.accept(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        let returns = self.hint()?;
        let body = self.block()?;
        self.expect("end")?;
        Ok(Function {
            parameters,
            vararg,
            returns,
            body,
        })
    }

    fn if_statement(&mut self) -> Result<StatementKind, String> {
        self.expect("if")?;
        let mut branches = Vec::new();
        loop {
            let condition = self.expression()?;
            self.expect("then")?;
            let body = self.block()?;
            branches.push(Branch { condition, body });
            if !self.accept("elseif") {
                break;
            }
        }
        let otherwise = if self.accept("else") {
            Some(self.block()?)
        } else {
            None
        };
        self.expect("end")?;
        Ok(StatementKind::If {
            branches,
            otherwise,
        })
    }

    fn for_statement(&mut self) -> Result<StatementKind, String> {
        self.expect("for")?;
        let classic = self.is_name() && matches!(self.peek_at(1).text.as_str(), "=" | "," | "in");
        if !classic && let Some(statement) = self.as_for()? {
            return Ok(statement);
        }
        let first = self.name()?;
        if self.accept("=") {
            let start = self.expression()?;
            self.expect(",")?;
            let finish = self.expression()?;
            let step = if self.accept(",") {
                Some(self.expression()?)
            } else {
                None
            };
            self.expect("do")?;
            let body = self.block()?;
            self.expect("end")?;
            return Ok(StatementKind::NumericFor {
                variable: first,
                start,
                finish,
                step,
                body,
            });
        }
        let mut names = vec![first];
        while self.accept(",") {
            names.push(self.name()?);
        }
        self.expect("in")?;
        let values = self.expression_list()?;
        self.expect("do")?;
        let body = self.block()?;
        self.expect("end")?;
        Ok(StatementKind::GenericFor {
            names,
            values,
            body,
        })
    }

    fn as_for(&mut self) -> Result<Option<StatementKind>, String> {
        let saved = self.position;
        let list = self.expression()?;
        if !(self.is_name() && self.peek().text == "as") {
            self.position = saved;
            return Ok(None);
        }
        self.advance();
        let name = self.name()?;
        self.expect("do")?;
        let body = self.block()?;
        self.expect("end")?;
        Ok(Some(StatementKind::AsFor { list, name, body }))
    }

    fn expression_statement(&mut self) -> Result<StatementKind, String> {
        let first = self.suffixed()?;
        if self.is("=") || self.is(",") {
            let mut targets = vec![first];
            while self.accept(",") {
                targets.push(self.suffixed()?);
            }
            self.expect("=")?;
            let values = self.expression_list()?;
            return Ok(StatementKind::Assign { targets, values });
        }
        let token = self.peek().clone();
        if token.kind == Kind::Symbol && COMPOUND.contains(&token.text.as_str()) {
            self.advance();
            let value = self.expression()?;
            return Ok(StatementKind::Compound {
                operator: token.text,
                target: first,
                value,
            });
        }
        if matches!(first, Expression::Call { .. } | Expression::Method { .. }) {
            Ok(StatementKind::Call { call: first })
        } else {
            Err(self.error("'=' or a call"))
        }
    }

    fn expression_list(&mut self) -> Result<Vec<Expression>, String> {
        let mut values = vec![self.expression()?];
        while self.accept(",") {
            values.push(self.expression()?);
        }
        Ok(values)
    }

    pub fn expression(&mut self) -> Result<Expression, String> {
        self.binary(0)
    }

    fn binary(&mut self, limit: u8) -> Result<Expression, String> {
        let token = self.peek().clone();
        let mut left = if matches!(token.kind, Kind::Symbol | Kind::Keyword)
            && UNARY.contains(&token.text.as_str())
        {
            self.advance();
            let operand = self.binary(UNARY_PRIORITY)?;
            Expression::Unary {
                operator: token.text,
                operand: Box::new(operand),
            }
        } else {
            self.simple()?
        };
        loop {
            let token = self.peek().clone();
            if !matches!(token.kind, Kind::Symbol | Kind::Keyword) {
                break;
            }
            let Some((left_priority, right_priority)) = binary_priority(&token.text) else {
                break;
            };
            if left_priority <= limit {
                break;
            }
            self.advance();
            let right = self.binary(right_priority)?;
            left = Expression::Binary {
                operator: token.text,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn simple(&mut self) -> Result<Expression, String> {
        let token = self.peek().clone();
        match token.kind {
            Kind::Number => {
                self.advance();
                Ok(Expression::Number { text: token.text })
            }
            Kind::String => {
                self.advance();
                Ok(Expression::String { text: token.text })
            }
            Kind::Interpolated => {
                self.advance();
                interpolated(&token.text)
            }
            Kind::Keyword => match token.text.as_str() {
                "nil" => {
                    self.advance();
                    Ok(Expression::Nil)
                }
                "true" => {
                    self.advance();
                    Ok(Expression::True)
                }
                "false" => {
                    self.advance();
                    Ok(Expression::False)
                }
                "fn" | "function" => {
                    self.advance();
                    Ok(Expression::Function {
                        function: Box::new(self.function_body()?),
                    })
                }
                _ => self.suffixed(),
            },
            Kind::Symbol => match token.text.as_str() {
                "..." => {
                    self.advance();
                    Ok(Expression::Vararg)
                }
                "{" => self.table(),
                "|" => self.lambda(),
                _ => self.suffixed(),
            },
            _ => self.suffixed(),
        }
    }

    fn lambda(&mut self) -> Result<Expression, String> {
        self.expect("|")?;
        let mut parameters = Vec::new();
        if !self.is("|") {
            loop {
                parameters.push(if self.accept("...") {
                    "...".to_owned()
                } else {
                    self.name()?
                });
                if !self.accept(",") {
                    break;
                }
            }
        }
        self.expect("|")?;
        self.expect("->")?;
        let body = self.expression()?;
        Ok(Expression::Lambda {
            parameters,
            body: Box::new(body),
        })
    }

    fn primary(&mut self) -> Result<Expression, String> {
        if self.is_word(0, "new") && self.peek_at(1).kind == Kind::Name {
            return self.new_expression();
        }
        if self.is_name() {
            return Ok(Expression::Name {
                name: self.advance().text,
            });
        }
        if self.accept("(") {
            let inner = self.expression()?;
            self.expect(")")?;
            return Ok(Expression::Paren {
                inner: Box::new(inner),
            });
        }
        Err(self.error("an expression"))
    }

    fn suffixed(&mut self) -> Result<Expression, String> {
        let mut expression = self.primary()?;
        loop {
            let token = self.peek().clone();
            match (token.kind.clone(), token.text.as_str()) {
                (Kind::Symbol, ".") => {
                    self.advance();
                    let name = self.member_name()?;
                    expression = Expression::Member {
                        object: Box::new(expression),
                        name,
                    };
                }
                (Kind::Symbol, "[") => {
                    self.advance();
                    let key = self.expression()?;
                    self.expect("]")?;
                    expression = Expression::Index {
                        object: Box::new(expression),
                        key: Box::new(key),
                    };
                }
                (Kind::Symbol, ":")
                    if matches!(self.peek_at(1).kind, Kind::Name | Kind::Keyword)
                        && self.call_follows(2) =>
                {
                    self.advance();
                    let name = self.member_name()?;
                    let (arguments, style) = self.arguments()?;
                    expression = Expression::Method {
                        object: Box::new(expression),
                        name,
                        arguments,
                        style,
                    };
                }
                (Kind::Symbol, "(" | "{") | (Kind::String, _) => {
                    let (arguments, style) = self.arguments()?;
                    expression = Expression::Call {
                        callee: Box::new(expression),
                        arguments,
                        style,
                    };
                }
                _ => break,
            }
        }
        Ok(expression)
    }

    fn call_follows(&self, offset: usize) -> bool {
        let token = self.peek_at(offset);
        token.kind == Kind::String
            || token.kind == Kind::Symbol && (token.text == "(" || token.text == "{")
    }

    fn member_name(&mut self) -> Result<String, String> {
        let token = self.peek().clone();
        if token.kind == Kind::Name || token.kind == Kind::Keyword {
            self.advance();
            Ok(token.text)
        } else {
            Err(self.error("a name"))
        }
    }

    fn arguments(&mut self) -> Result<(Vec<Expression>, Option<String>), String> {
        let token = self.peek().clone();
        if token.kind == Kind::String {
            self.advance();
            return Ok((
                vec![Expression::String { text: token.text }],
                Some("string".to_owned()),
            ));
        }
        if self.is("{") {
            return Ok((vec![self.table()?], Some("table".to_owned())));
        }
        self.expect("(")?;
        let arguments = if self.is(")") {
            Vec::new()
        } else {
            self.expression_list()?
        };
        self.expect(")")?;
        Ok((arguments, None))
    }

    fn table(&mut self) -> Result<Expression, String> {
        let open = self.expect("{")?;
        let mut fields = Vec::new();
        let mut saw_comment = false;
        loop {
            if self.is("}") {
                break;
            }
            let (comments, blank_before, blank_after_comments) = self.take_leading();
            saw_comment |= !comments.is_empty();
            let orphans = std::mem::take(&mut self.orphans);
            let kind = self.field()?;
            let mut inner = std::mem::replace(&mut self.orphans, orphans);
            let mut comments = comments;
            comments.append(&mut inner);
            let separated = self.accept(",") || self.accept(";");
            let trailing = self.take_trailing();
            saw_comment |= trailing.is_some();
            fields.push(Field {
                kind,
                comments,
                trailing,
                blank_before,
                blank_after_comments,
            });
            if !separated {
                break;
            }
        }
        let closing_comments = std::mem::take(&mut self.tokens[self.position].comments);
        saw_comment |= !closing_comments.is_empty();
        if let Some(last) = fields.last_mut() {
            last.comments
                .extend(closing_comments.into_iter().map(|mut comment| {
                    comment.same_line = false;
                    comment
                }));
        }
        let close = self.expect("}")?;
        Ok(Expression::Table {
            fields,
            multiline: close.line != open.line || saw_comment,
        })
    }

    fn field(&mut self) -> Result<FieldKind, String> {
        if self.is("[") {
            self.advance();
            let key = self.expression()?;
            self.expect("]")?;
            self.expect("=")?;
            let value = self.expression()?;
            return Ok(FieldKind::Keyed { key, value });
        }
        let next = self.peek_at(1);
        let named = matches!(self.peek().kind, Kind::Name | Kind::Keyword)
            && next.kind == Kind::Symbol
            && next.text == "="
            && !matches!(self.peek().text.as_str(), "nil" | "true" | "false" | "not");
        if named {
            let name = self.advance().text;
            self.expect("=")?;
            let value = self.expression()?;
            return Ok(FieldKind::Named { name, value });
        }
        Ok(FieldKind::Positional {
            value: self.expression()?,
        })
    }
}

fn interpolated(raw: &str) -> Result<Expression, String> {
    let quote = raw[1..2].to_owned();
    let inner = &raw[2..raw.len() - 1];
    let bytes = inner.as_bytes();
    let mut parts = Vec::new();
    let mut text_start = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'{' => {
                if index > text_start {
                    parts.push(Part::Text {
                        text: inner[text_start..index].to_owned(),
                    });
                }
                let end = matching_brace(bytes, index + 1);
                let value = parse_expression(&inner[index + 1..end])?;
                parts.push(Part::Value { value });
                index = end + 1;
                text_start = index;
            }
            _ => index += 1,
        }
    }
    if text_start < inner.len() {
        parts.push(Part::Text {
            text: inner[text_start..].to_owned(),
        });
    }
    Ok(Expression::Interpolated { quote, parts })
}

fn matching_brace(bytes: &[u8], from: usize) -> usize {
    let mut depth = 0usize;
    let mut index = from;
    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'"' | b'\'') => {
                index += 1;
                while index < bytes.len() && bytes[index] != quote {
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' => depth += 1,
            b'}' if depth == 0 => return index,
            b'}' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    bytes.len()
}

fn parser(source: &str) -> Result<Parser, String> {
    Ok(Parser {
        tokens: tokenize(source)?,
        position: 0,
        orphans: Vec::new(),
        previous_end: 0,
    })
}

pub fn parse(source: &str) -> Result<Block, String> {
    let mut parser = parser(source)?;
    let block = parser.block()?;
    if parser.peek().kind != Kind::End {
        return Err(parser.error("the end of the file"));
    }
    Ok(block)
}

pub fn parse_expression(source: &str) -> Result<Expression, String> {
    let mut parser = parser(source)?;
    let expression = parser.expression()?;
    if parser.peek().kind != Kind::End {
        return Err(parser.error("the end of the expression"));
    }
    Ok(expression)
}
