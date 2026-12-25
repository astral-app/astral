use astral_pluto::templates::{Braces, Symbol};

use super::{Kind, Parser, UNARY_OPERATORS, UNARY_PRIORITY, binary_priority, expression_inside};
use crate::syntax::tree::{Expression, Field, FieldKind, Part};

impl Parser<'_> {
    pub fn expression(&mut self) -> Result<Expression, String> {
        self.expression_or_code()
    }

    pub(super) fn binary(&mut self, limit: u8) -> Result<Expression, String> {
        self.nested(|parser| parser.operands(limit))
    }

    fn operands(&mut self, limit: u8) -> Result<Expression, String> {
        let token = self.peek().clone();

        let mut left = if matches!(token.kind, Kind::Symbol | Kind::Keyword)
            && UNARY_OPERATORS.contains(&token.text.as_str())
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
            self.grow()?;

            left = Expression::Binary {
                operator: token.text,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    pub(super) fn simple(&mut self) -> Result<Expression, String> {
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
                self.interpolated(&token.text)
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

    pub(super) fn lambda(&mut self) -> Result<Expression, String> {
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

    pub(super) fn primary(&mut self) -> Result<Expression, String> {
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

    pub(super) fn suffixed(&mut self) -> Result<Expression, String> {
        let mut expression = self.primary()?;

        loop {
            let token = self.peek().clone();

            match (token.kind.clone(), token.text.as_str()) {
                (Kind::Symbol, ".") => {
                    self.advance();
                    let name = self.word("a name")?;

                    expression = Expression::Member {
                        object: Box::new(expression),
                        name,
                        safe: false,
                    };
                }
                (Kind::Symbol, "?")
                    if self.peek_at(1).kind == Kind::Symbol && self.peek_at(1).text == "." =>
                {
                    self.advance();
                    self.advance();
                    let name = self.word("a name")?;

                    expression = Expression::Member {
                        object: Box::new(expression),
                        name,
                        safe: true,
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
                    let name = self.word("a name")?;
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

            self.grow()?;
        }

        Ok(expression)
    }

    pub(super) fn call_follows(&self, offset: usize) -> bool {
        let token = self.peek_at(offset);

        token.kind == Kind::String
            || token.kind == Kind::Symbol && (token.text == "(" || token.text == "{")
    }

    pub(super) fn arguments(&mut self) -> Result<(Vec<Expression>, Option<String>), String> {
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

    pub(super) fn table(&mut self) -> Result<Expression, String> {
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

    pub(super) fn field(&mut self) -> Result<FieldKind, String> {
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
            let short = self.is(",") || self.is(";") || self.is("}");

            let value = if short {
                Expression::Name { name: name.clone() }
            } else {
                self.expression()?
            };

            return Ok(FieldKind::Named { name, value, short });
        }

        Ok(FieldKind::Positional {
            value: self.expression()?,
        })
    }

    fn interpolated(&mut self, raw: &str) -> Result<Expression, String> {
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

                    let (value_end, end) = matching_brace(bytes, index + 1);
                    let (value, height) =
                        expression_inside(&inner[index + 1..value_end], self.depth)?;
                    self.height = self.height.max(height);
                    let format = inner
                        .get(value_end + 1..end)
                        .filter(|format| !format.is_empty())
                        .map(str::to_owned);
                    parts.push(Part::Value { value, format });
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
}

/// Where the value after a `{` ends, and where the `}` that closes it stands.
fn matching_brace(bytes: &[u8], from: usize) -> (usize, usize) {
    let mut braces = Braces::default();
    let mut index = from;

    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'"' | b'\'') => {
                index += 1;

                while index < bytes.len() && bytes[index] != quote {
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
            }
            symbol @ (b'?' | b':') if bytes.get(index + 1) == Some(&symbol) => index += 1,
            symbol => match braces.read(symbol, &bytes[index + 1..]) {
                Symbol::Code => {}
                Symbol::End => return (index, index),
                Symbol::Format { length, .. } => return (index, index + 1 + length),
            },
        }

        index += 1;
    }

    (bytes.len(), bytes.len())
}
