use super::tree::Comment;
use crate::keywords::is_word_byte;
use crate::mask::long_bracket_level;
use crate::syntax::concrete::escape_end;

const KEYWORDS: [&str; 24] = [
    "and", "break", "continue", "do", "else", "elseif", "end", "false", "fn", "for", "function",
    "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until",
    "while",
];

const SYMBOLS: [&str; 51] = [
    "...", "..=", "//=", "<<=", ">>=", "??=", "..", "==", "~=", "!=", "<=", ">=", "<<", ">>", "//",
    "::", "->", "??", "+=", "-=", "*=", "/=", "%=", "^=", "|=", "&=", "+", "-", "*", "/", "%", "^",
    "#", "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", ".", "!", "?",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Name,
    Keyword,
    Number,
    String,
    Interpolated,
    Symbol,
    End,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub comments: Vec<Comment>,
    pub blank_before: bool,
}

struct Lexer<'a> {
    source: &'a str,
    bytes: &'a [u8],
    index: usize,
    line: usize,
    takes_any: bool,
}

pub fn is_keyword(text: &str) -> bool {
    KEYWORDS.contains(&text)
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

impl Lexer<'_> {
    fn peek(&self, offset: usize) -> u8 {
        self.bytes.get(self.index + offset).copied().unwrap_or(0)
    }

    fn advance_to(&mut self, end: usize) {
        let end = end.min(self.bytes.len());
        self.line += self.bytes[self.index..end]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
        self.index = end;
    }

    fn long_bracket_end(&self, from: usize, level: usize) -> Result<usize, String> {
        let closing = format!("]{}]", "=".repeat(level));

        self.source[from..]
            .find(&closing)
            .map(|offset| from + offset + closing.len())
            .ok_or_else(|| format!("unfinished long string on line {}", self.line))
    }

    fn quoted_end(&self, from: usize, quote: u8) -> Result<usize, String> {
        let mut index = from;

        while index < self.bytes.len() {
            match self.bytes[index] {
                b'\\' => index = escape_end(self.bytes, index),
                b'\n' => break,
                byte if byte == quote => return Ok(index + 1),
                _ => index += 1,
            }
        }

        Err(format!("unfinished string on line {}", self.line))
    }

    fn interpolated_end(&self, from: usize, quote: u8) -> Result<usize, String> {
        let mut index = from;
        let mut depth = 0usize;

        while index < self.bytes.len() {
            let byte = self.bytes[index];

            if depth > 0 && (byte == b'"' || byte == b'\'') {
                index = self.quoted_end(index + 1, byte)?;
                continue;
            }

            match byte {
                b'\\' if depth == 0 => index += 2,
                b'\n' if depth == 0 => break,
                b'{' => {
                    depth += 1;
                    index += 1;
                }
                b'}' if depth > 0 => {
                    depth -= 1;
                    index += 1;
                }
                _ if depth == 0 && byte == quote => return Ok(index + 1),
                _ => index += 1,
            }
        }

        Err(format!(
            "unfinished interpolated string on line {}",
            self.line
        ))
    }

    fn trivia(&mut self) -> Result<(Vec<Comment>, bool), String> {
        let mut comments = Vec::new();
        let mut newlines = 0;
        let mut blank_before = false;

        loop {
            let byte = self.peek(0);

            if byte == b'\n' {
                newlines += 1;

                if newlines >= 2 {
                    blank_before = true;
                }

                self.advance_to(self.index + 1);
            } else if byte.is_ascii_whitespace() && byte != 0 {
                self.advance_to(self.index + 1);
            } else if byte == b'-' && self.peek(1) == b'-' {
                let start = self.index;

                let end = match long_bracket_level(self.bytes, start + 2) {
                    Some(level) => self.long_bracket_end(start + 2, level)?,
                    None => self.source[start..]
                        .find('\n')
                        .map_or(self.bytes.len(), |offset| start + offset),
                };

                let comment_blank =
                    comments.is_empty() && blank_before || !comments.is_empty() && newlines >= 2;
                comments.push(Comment {
                    text: self.source[start..end].trim_end().to_owned(),
                    blank_before: comment_blank,
                    same_line: newlines == 0,
                });
                newlines = 0;
                self.advance_to(end);
            } else {
                break;
            }
        }

        let token_blank = if comments.is_empty() {
            blank_before
        } else {
            newlines >= 2
        };

        Ok((comments, token_blank))
    }

    fn number_end(&self) -> usize {
        let mut index = self.index;
        let hex = self.peek(0) == b'0' && matches!(self.peek(1), b'x' | b'X');
        let exponents: &[u8] = if hex { b"pP" } else { b"eE" };

        while index < self.bytes.len() {
            let byte = self.bytes[index];

            if exponents.contains(&byte) && matches!(self.bytes.get(index + 1), Some(b'+' | b'-')) {
                index += 2;
            } else if is_word_byte(byte) || byte == b'.' && self.bytes.get(index + 1) != Some(&b'.')
            {
                index += 1;
            } else {
                break;
            }
        }

        index
    }

    fn token_end(&self) -> Result<(Kind, usize), String> {
        let byte = self.peek(0);
        let start = self.index;

        if is_name_start(byte) {
            let mut end = start;

            while end < self.bytes.len() && is_word_byte(self.bytes[end]) {
                end += 1;
            }

            let kind = if is_keyword(&self.source[start..end]) {
                Kind::Keyword
            } else {
                Kind::Name
            };

            return Ok((kind, end));
        }

        if byte.is_ascii_digit() || byte == b'.' && self.peek(1).is_ascii_digit() {
            return Ok((Kind::Number, self.number_end()));
        }

        if byte == b'"' || byte == b'\'' {
            return Ok((Kind::String, self.quoted_end(start + 1, byte)?));
        }

        if byte == b'$' && matches!(self.peek(1), b'"' | b'\'') {
            return Ok((
                Kind::Interpolated,
                self.interpolated_end(start + 2, self.peek(1))?,
            ));
        }

        if let Some(level) = long_bracket_level(self.bytes, start) {
            return Ok((Kind::String, self.long_bracket_end(start, level)?));
        }

        let rest = &self.source[start..];

        if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            return Ok((Kind::Symbol, start + symbol.len()));
        }

        let character = rest.chars().next().unwrap_or(' ');

        if self.takes_any {
            Ok((Kind::Symbol, start + character.len_utf8()))
        } else {
            Err(format!(
                "unexpected character {character:?} on line {}",
                self.line
            ))
        }
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    read(source, false)
}

/// The tokens of a source that may hold characters the flow editor has no use for.
pub fn tokenize_any(source: &str) -> Result<Vec<Token>, String> {
    read(source, true)
}

fn read(source: &str, takes_any: bool) -> Result<Vec<Token>, String> {
    let mut lexer = Lexer {
        source,
        bytes: source.as_bytes(),
        index: 0,
        line: 1,
        takes_any,
    };

    if source.starts_with("#!") {
        let end = source.find('\n').unwrap_or(source.len());
        lexer.advance_to(end);
    }

    let mut tokens = Vec::new();

    loop {
        let (comments, blank_before) = lexer.trivia()?;
        let start = lexer.index;
        let line = lexer.line;

        if start >= source.len() {
            tokens.push(Token {
                kind: Kind::End,
                text: String::new(),
                start,
                end: start,
                line,
                comments,
                blank_before,
            });
            return Ok(tokens);
        }

        let (kind, end) = lexer.token_end()?;
        tokens.push(Token {
            kind,
            text: source[start..end].to_owned(),
            start,
            end,
            line,
            comments,
            blank_before,
        });
        lexer.advance_to(end);
    }
}
