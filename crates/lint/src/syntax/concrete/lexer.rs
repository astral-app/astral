use astral_pluto::templates::{self, Braces};

use crate::mask::long_bracket_level;

const RESERVED: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

const SYMBOLS: [&str; 59] = [
    "...", "..=", "//=", "<<=", ">>=", "??=", "**=", "<=>", "|>", "++", ":=", "**", "..", "==",
    "~=", "!=", "<=", ">=", "<<", ">>", "//", "::", "->", "??", "?.", "?:", "+=", "-=", "*=", "/=",
    "%=", "^=", "|=", "&=", "+", "-", "*", "/", "%", "^", "#", "&", "~", "|", "<", ">", "=", "(",
    ")", "{", "}", "[", "]", ";", ":", ",", ".", "!", "?",
];

const DIRECTIVES: [&str; 10] = [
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
];

const HEX_ESCAPE_DIGITS: usize = 2;
const DECIMAL_ESCAPE_DIGITS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Name,
    Keyword,
    Directive,
    Number,
    QuotedString,
    BlockString,
    InterpolationStart,
    StringContent,
    Escape,
    InterpolationOpen,
    InterpolationFormat,
    InterpolationClose,
    InterpolationEnd,
    Symbol,
    Comment,
    HashBang,
    Unknown,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
    pub closed: bool,
}

struct Interpolating {
    quote: u8,
    braces: Option<Braces>,
}

struct Lexer<'a> {
    source: &'a str,
    bytes: &'a [u8],
    index: usize,
    tokens: Vec<Token>,
    strings: Vec<Interpolating>,
}

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word)
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

fn is_name_start(byte: u8) -> bool {
    is_name_byte(byte) && !byte.is_ascii_digit()
}

impl Lexer<'_> {
    fn peek(&self, offset: usize) -> u8 {
        self.bytes.get(self.index + offset).copied().unwrap_or(0)
    }

    fn at_end(&self) -> bool {
        self.index >= self.bytes.len()
    }

    fn push(&mut self, kind: TokenKind, start: usize, closed: bool) {
        self.tokens.push(Token {
            kind,
            start,
            end: self.index,
            closed,
        });
    }

    fn run(&mut self) {
        if self.bytes.starts_with(b"#") {
            self.index = self.line_end();
            self.push(TokenKind::HashBang, 0, true);
        }

        while !self.at_end() {
            if self
                .strings
                .last()
                .is_some_and(|string| string.braces.is_none())
            {
                self.string_text();
                continue;
            }

            self.next_token();
        }

        self.push(TokenKind::End, self.index, true);
    }

    fn line_end(&self) -> usize {
        self.bytes[self.index..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(self.bytes.len(), |offset| self.index + offset)
    }

    fn string_text(&mut self) {
        let quote = self.strings.last().map_or(b'"', |string| string.quote);
        let start = self.index;

        match self.peek(0) {
            byte if byte == quote => {
                self.index += 1;
                self.strings.pop();
                self.push(TokenKind::InterpolationEnd, start, true);
            }
            b'\\' => {
                self.index = escape_end(self.bytes, self.index);
                self.push(TokenKind::Escape, start, true);
            }
            b'{' => {
                self.index += 1;

                if let Some(string) = self.strings.last_mut() {
                    string.braces = Some(Braces::default());
                }

                self.push(TokenKind::InterpolationOpen, start, true);
            }
            b'\n' => {
                self.strings.pop();
                self.push(TokenKind::InterpolationEnd, start, false);
            }
            _ => {
                self.index += 1;

                while !self.at_end()
                    && !matches!(self.peek(0), b'\\' | b'{' | b'\n')
                    && self.peek(0) != quote
                {
                    self.index += 1;
                }

                self.push(TokenKind::StringContent, start, true);
            }
        }
    }

    fn next_token(&mut self) {
        let byte = self.peek(0);

        if byte.is_ascii_whitespace() {
            self.index += 1;
            return;
        }

        let start = self.index;

        if byte == b'-' && self.peek(1) == b'-' {
            self.comment(start);
        } else if byte == b'[' && long_bracket_level(self.bytes, self.index).is_some() {
            let closed = self.long_bracket();
            self.push(TokenKind::BlockString, start, closed);
        } else if byte == b'"' || byte == b'\'' {
            let closed = self.quoted(byte);
            self.push(TokenKind::QuotedString, start, closed);
        } else if byte == b'$' && matches!(self.peek(1), b'"' | b'\'') {
            self.strings.push(Interpolating {
                quote: self.peek(1),
                braces: None,
            });
            self.index += 2;
            self.push(TokenKind::InterpolationStart, start, true);
        } else if byte == b'$' && is_name_start(self.peek(1)) {
            self.directive(start);
        } else if byte.is_ascii_digit() || byte == b'.' && self.peek(1).is_ascii_digit() {
            self.number();
            self.push(TokenKind::Number, start, true);
        } else if is_name_start(byte) {
            self.word(start);
        } else {
            self.symbol(start);
        }
    }

    fn comment(&mut self, start: usize) {
        self.index += 2;

        let closed = if long_bracket_level(self.bytes, self.index).is_some() {
            self.long_bracket()
        } else {
            self.index = self.line_end();
            true
        };

        self.push(TokenKind::Comment, start, closed);
    }

    fn long_bracket(&mut self) -> bool {
        let level = long_bracket_level(self.bytes, self.index).unwrap_or(0);
        let closing = format!("]{}]", "=".repeat(level));
        let body = self.index + level + 2;

        match self.source[body.min(self.source.len())..].find(&closing) {
            Some(offset) => {
                self.index = body + offset + closing.len();
                true
            }
            None => {
                self.index = self.bytes.len();
                false
            }
        }
    }

    fn quoted(&mut self, quote: u8) -> bool {
        self.index += 1;

        while !self.at_end() {
            match self.peek(0) {
                b'\n' => return false,
                b'\\' => self.index = escape_end(self.bytes, self.index),
                byte if byte == quote => {
                    self.index += 1;
                    return true;
                }
                _ => self.index += 1,
            }
        }

        false
    }

    fn directive(&mut self, start: usize) {
        self.index += 1;

        while is_name_byte(self.peek(0)) {
            self.index += 1;
        }

        if DIRECTIVES.contains(&&self.source[start..self.index]) {
            self.push(TokenKind::Directive, start, true);
        } else {
            self.index = start + 1;
            self.push(TokenKind::Symbol, start, true);
        }
    }

    fn number(&mut self) {
        let radix_prefix = self.peek(0) == b'0' && matches!(self.peek(1) | 0x20, b'x' | b'b');
        let hex = radix_prefix && self.peek(1) | 0x20 == b'x';

        if radix_prefix {
            self.index += 2;
        }

        loop {
            let byte = self.peek(0);
            let exponent = if hex { b'p' } else { b'e' };

            if byte.is_ascii_alphanumeric() || byte == b'_' {
                self.index += 1;

                if byte | 0x20 == exponent && matches!(self.peek(0), b'+' | b'-') {
                    self.index += 1;
                }
            } else if byte == b'.' && self.peek(1) != b'.' {
                self.index += 1;
            } else {
                break;
            }
        }
    }

    fn word(&mut self, start: usize) {
        while is_name_byte(self.peek(0)) {
            self.index += 1;
        }

        let kind = if is_reserved(&self.source[start..self.index]) {
            TokenKind::Keyword
        } else {
            TokenKind::Name
        };

        self.push(kind, start, true);
    }

    fn in_template(&mut self, symbol: &str) -> templates::Symbol {
        let after = &self.bytes[self.index..];
        let braces = self
            .strings
            .last_mut()
            .and_then(|string| string.braces.as_mut());

        match (braces, symbol.as_bytes()) {
            (Some(braces), [symbol]) => braces.read(*symbol, after),
            _ => templates::Symbol::Code,
        }
    }

    fn symbol(&mut self, start: usize) {
        let rest = &self.source[self.index..];

        let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) else {
            self.index += rest.chars().next().map_or(1, char::len_utf8);
            self.push(TokenKind::Unknown, start, true);
            return;
        };

        self.index += symbol.len();

        match self.in_template(symbol) {
            templates::Symbol::Code => self.push(TokenKind::Symbol, start, true),
            templates::Symbol::End => {
                if let Some(string) = self.strings.last_mut() {
                    string.braces = None;
                }

                self.push(TokenKind::InterpolationClose, start, true);
            }
            templates::Symbol::Format { length, is_known } => {
                self.index += length;
                self.push(TokenKind::InterpolationFormat, start, is_known);
            }
        }
    }
}

pub(in crate::syntax) fn escape_end(bytes: &[u8], backslash: usize) -> usize {
    let next = backslash + 1;

    match bytes.get(next).copied() {
        None => next,
        Some(b'z') => {
            let mut end = next + 1;

            while bytes.get(end).is_some_and(u8::is_ascii_whitespace) {
                end += 1;
            }

            end
        }
        Some(b'x') => digits_end(bytes, next + 1, HEX_ESCAPE_DIGITS, u8::is_ascii_hexdigit),
        Some(b'u') if bytes.get(next + 1) == Some(&b'{') => bytes[next..]
            .iter()
            .position(|&byte| byte == b'}')
            .map_or(bytes.len(), |offset| next + offset + 1),
        Some(digit) if digit.is_ascii_digit() => {
            digits_end(bytes, next, DECIMAL_ESCAPE_DIGITS, u8::is_ascii_digit)
        }
        Some(byte) => next + utf8_width(byte),
    }
}

fn digits_end(bytes: &[u8], start: usize, most: usize, is_digit: fn(&u8) -> bool) -> usize {
    start
        + bytes[start..]
            .iter()
            .take(most)
            .take_while(|byte| is_digit(byte))
            .count()
}

fn utf8_width(lead: u8) -> usize {
    match lead {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    }
}

pub fn tokens(source: &str) -> Vec<Token> {
    let mut lexer = Lexer {
        source,
        bytes: source.as_bytes(),
        index: 0,
        tokens: Vec::new(),
        strings: Vec::new(),
    };

    lexer.run();
    lexer.tokens
}
