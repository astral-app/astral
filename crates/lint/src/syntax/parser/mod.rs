mod code;
mod expression;

use astral_pluto::stack_room::is_short;

use code::Extents;

use super::lexer::{Kind, Token, tokenize, tokenize_any};

use super::tree::{
    Binding, Block, Branch, Comment, Expression, Function, FunctionName, Parameter, Statement,
    StatementKind,
};

const BLOCK_ENDS: [&str; 4] = ["end", "else", "elseif", "until"];

pub const COMPOUND_OPERATORS: [&str; 12] = [
    "+=", "-=", "*=", "/=", "//=", "%=", "^=", "..=", "|=", "&=", "<<=", "??=",
];

pub const UNARY_OPERATORS: [&str; 5] = ["not", "-", "#", "~", "!"];
pub const UNARY_PRIORITY: u8 = 12;

const MOST_NESTED: usize = 200;
const TALLEST_TREE: usize = 400;

struct Parser<'s> {
    source: &'s str,
    /// Where statements and values end, for a source with code that has no blocks.
    extents: Option<Extents>,
    tokens: Vec<Token>,
    position: usize,
    orphans: Vec<Comment>,
    previous_end: usize,
    depth: usize,
    height: usize,
    /// The line of the `if` or `elseif` whose block this is.
    branch: Option<usize>,
    prefers_guards: bool,
    met_unclear_guard: bool,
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

impl Parser<'_> {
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
            let name = self.word("a name")?;

            class = Expression::Member {
                object: Box::new(class),
                name,
                safe: false,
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

    fn too_deep(&self) -> String {
        format!("code is nested too deeply on line {}", self.peek().line)
    }

    /// Parses code that can hold more code of its kind, which may only go on for so long.
    fn nested<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.depth >= MOST_NESTED || is_short() {
            return Err(self.too_deep());
        }

        self.depth += 1;
        let beside = std::mem::take(&mut self.height);
        let parsed = parse(self)?;
        self.grow()?;
        self.height = self.height.max(beside);
        self.depth -= 1;

        Ok(parsed)
    }

    /// Notes that another expression goes around the one that was just parsed.
    fn grow(&mut self) -> Result<(), String> {
        self.height += 1;

        if self.height > TALLEST_TREE {
            return Err(self.too_deep());
        }

        Ok(())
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

    fn whole(&mut self) -> Result<Block, String> {
        let block = self.block()?;

        if self.peek().kind != Kind::End {
            return Err(self.error("the end of the file"));
        }

        Ok(block)
    }

    fn block(&mut self) -> Result<Block, String> {
        self.block_of(None)
    }

    fn block_of(&mut self, branch: Option<usize>) -> Result<Block, String> {
        let outer = std::mem::replace(&mut self.branch, branch);
        let block = self.block_body();
        self.branch = outer;
        block
    }

    fn block_body(&mut self) -> Result<Block, String> {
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
        self.nested(Self::any_statement)
    }

    fn any_statement(&mut self) -> Result<Statement, String> {
        let (comments, blank_before, blank_after_comments) = self.take_leading();
        let start = self.peek().start;
        self.orphans.clear();
        let kind = self.statement_or_code()?;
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

        hint.push_str(&self.word("a type")?);

        while self.is("|") {
            self.advance();
            hint.push('|');
            hint.push_str(&self.word("a type")?);
        }

        Ok(Some(hint))
    }

    fn word(&mut self, expected: &str) -> Result<String, String> {
        if matches!(self.peek().kind, Kind::Name | Kind::Keyword) {
            Ok(self.advance().text)
        } else {
            Err(self.error(expected))
        }
    }

    /// Whether the `else` on the line of a local belongs to it. Right in a branch of an `if` it
    /// ends that branch, unless the file only makes sense when the `else` is the local's own.
    fn owns_else(&mut self, declared: usize) -> bool {
        let line = self.peek().line;

        if !self.is("else") || self.tokens[self.position - 1].line != line {
            return false;
        }

        let Some(branch) = self.branch else {
            return true;
        };

        let is_unclear = branch < declared;
        self.met_unclear_guard |= is_unclear;
        is_unclear && self.prefers_guards
    }

    fn local(&mut self) -> Result<StatementKind, String> {
        let line = self.expect("local")?.line;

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

        let otherwise = if self.owns_else(line) {
            self.advance();
            let block = self.block()?;
            self.expect("end")?;
            Some(block)
        } else {
            None
        };

        Ok(StatementKind::Local {
            bindings,
            values,
            otherwise,
        })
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
        let mut line = self.expect("if")?.line;
        let mut branches = Vec::new();

        loop {
            let condition = self.expression()?;
            self.expect("then")?;
            let body = self.block_of(Some(line))?;
            branches.push(Branch { condition, body });
            line = self.peek().line;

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

        if token.kind == Kind::Symbol && COMPOUND_OPERATORS.contains(&token.text.as_str()) {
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
}

fn parser(source: &str, depth: usize) -> Result<Parser<'_>, String> {
    Ok(parser_of(source, tokenize(source)?, depth))
}

fn parser_of(source: &str, tokens: Vec<Token>, depth: usize) -> Parser<'_> {
    Parser {
        source,
        extents: None,
        tokens,
        position: 0,
        orphans: Vec::new(),
        previous_end: 0,
        depth,
        height: 0,
        branch: None,
        prefers_guards: false,
        met_unclear_guard: false,
    }
}

/// Reads a source into statements. What the flow editor has no blocks for stays as code.
pub fn parse(source: &str) -> Result<Block, String> {
    parse_strictly(source).or_else(|error| parse_with_code(source).ok_or(error))
}

fn parse_with_code(source: &str) -> Option<Block> {
    let mut parser = parser_of(source, tokenize_any(source).ok()?, 0);
    parser.extents = Some(Extents::of(source)?);
    parser.whole().ok()
}

fn parse_strictly(source: &str) -> Result<Block, String> {
    let mut first = parser(source, 0)?;

    first.whole().or_else(|error| {
        if !first.met_unclear_guard {
            return Err(error);
        }

        let mut second = parser(source, 0)?;
        second.prefers_guards = true;
        second.whole().map_err(|_| error)
    })
}

pub fn parse_expression(source: &str) -> Result<Expression, String> {
    expression_inside(source, 0)
        .map(|(expression, _)| expression)
        .or_else(|error| expression_with_code(source).ok_or(error))
}

fn expression_with_code(source: &str) -> Option<Expression> {
    let mut statements = parse_with_code(&format!("return {source}"))?.statements;

    match statements.pop()?.kind {
        StatementKind::Return { mut values } if statements.is_empty() && values.len() == 1 => {
            values.pop()
        }
        _ => None,
    }
}

/// An expression that already stands `depth` levels deep, and how deep it goes itself.
fn expression_inside(source: &str, depth: usize) -> Result<(Expression, usize), String> {
    let mut parser = parser(source, depth)?;
    let expression = parser.expression()?;

    if parser.peek().kind != Kind::End {
        return Err(parser.error("the end of the expression"));
    }

    Ok((expression, parser.height))
}
