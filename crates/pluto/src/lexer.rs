use crate::includes::Includes;
use crate::number::{Number, milliseconds, str_to_number};
use crate::preprocessor::{Included, Macros};
use crate::report::{Place, Reporter};
use crate::strings::{StrId, Strings};
use crate::templates::{Braces, Symbol};
use crate::{Error, Result};

pub const FIRST_RESERVED: i32 = 256;
pub const TK_AND: i32 = 256;
pub const TK_BREAK: i32 = 257;
pub const TK_DO: i32 = 258;
pub const TK_ELSE: i32 = 259;
pub const TK_ELSEIF: i32 = 260;
pub const TK_END: i32 = 261;
pub const TK_FALSE: i32 = 262;
pub const TK_FOR: i32 = 263;
pub const TK_FUNCTION: i32 = 264;
pub const TK_GLOBAL: i32 = 265;
pub const TK_GOTO: i32 = 266;
pub const TK_IF: i32 = 267;
pub const TK_IN: i32 = 268;
pub const TK_LOCAL: i32 = 269;
pub const TK_NIL: i32 = 270;
pub const TK_NOT: i32 = 271;
pub const TK_OR: i32 = 272;
pub const TK_CASE: i32 = 273;
pub const TK_DEFAULT: i32 = 274;
pub const TK_AS: i32 = 275;
pub const TK_BEGIN: i32 = 276;
pub const TK_EXTENDS: i32 = 277;
pub const TK_INSTANCEOF: i32 = 278;
pub const TK_PUSE: i32 = 279;
pub const TK_PSWITCH: i32 = 280;
pub const TK_PCONTINUE: i32 = 281;
pub const TK_PENUM: i32 = 282;
pub const TK_PNEW: i32 = 283;
pub const TK_PCLASS: i32 = 284;
pub const TK_PPARENT: i32 = 285;
pub const TK_PEXPORT: i32 = 286;
pub const TK_SWITCH: i32 = 287;
pub const TK_CONTINUE: i32 = 288;
pub const TK_ENUM: i32 = 289;
pub const TK_NEW: i32 = 290;
pub const TK_CLASS: i32 = 291;
pub const TK_PARENT: i32 = 292;
pub const TK_EXPORT: i32 = 293;
pub const TK_REPEAT: i32 = 294;
pub const TK_RETURN: i32 = 295;
pub const TK_THEN: i32 = 296;
pub const TK_TRUE: i32 = 297;
pub const TK_UNTIL: i32 = 298;
pub const TK_WHILE: i32 = 299;
pub const TK_IDIV: i32 = 300;
pub const TK_CONCAT: i32 = 301;
pub const TK_DOTS: i32 = 302;
pub const TK_EQ: i32 = 303;
pub const TK_GE: i32 = 304;
pub const TK_LE: i32 = 305;
pub const TK_NE: i32 = 306;
pub const TK_NE2: i32 = 307;
pub const TK_SPACESHIP: i32 = 308;
pub const TK_SHL: i32 = 309;
pub const TK_SHR: i32 = 310;
pub const TK_DBCOLON: i32 = 311;
pub const TK_EOS: i32 = 312;
pub const TK_FLT: i32 = 313;
pub const TK_INT: i32 = 314;
pub const TK_NAME: i32 = 315;
pub const TK_STRING: i32 = 316;
pub const TK_IPOW: i32 = 317;
pub const TK_COAL: i32 = 318;
pub const TK_WALRUS: i32 = 319;
pub const TK_ARROW: i32 = 320;
pub const TK_PIPE: i32 = 321;
pub const TK_FALLTHROUGH: i32 = 322;
pub const TK_USEANN: i32 = 323;
pub const TK_PLUSPLUS: i32 = 324;
pub const TK_TOTEXT: i32 = 325;

pub const FIRST_COMPAT: i32 = TK_PUSE;
pub const FIRST_NON_COMPAT: i32 = TK_SWITCH;
pub const LAST_RESERVED: i32 = TK_WHILE;
pub const END_COMPAT: i32 = FIRST_NON_COMPAT;
pub const END_NON_COMPAT: i32 = TK_REPEAT;

const RESERVED_WORDS: [&str; 44] = [
    "and",
    "break",
    "do",
    "else",
    "elseif",
    "end",
    "false",
    "for",
    "function",
    "global",
    "goto",
    "if",
    "in",
    "local",
    "nil",
    "not",
    "or",
    "case",
    "default",
    "as",
    "begin",
    "extends",
    "instanceof",
    "pluto_use",
    "pluto_switch",
    "pluto_continue",
    "pluto_enum",
    "pluto_new",
    "pluto_class",
    "pluto_parent",
    "pluto_export",
    "switch",
    "continue",
    "enum",
    "new",
    "class",
    "parent",
    "export",
    "repeat",
    "return",
    "then",
    "true",
    "until",
    "while",
];

const SYMBOLS: [&str; 26] = [
    "//",
    "..",
    "...",
    "==",
    ">=",
    "<=",
    "~=",
    "!=",
    "<=>",
    "<<",
    ">>",
    "::",
    "<eof>",
    "<number>",
    "<integer>",
    "<name>",
    "<string>",
    "**",
    "??",
    ":=",
    "->",
    "|>",
    "<fallthrough annotation>",
    "<pluto_use annotation>",
    "++",
    "{",
];

pub fn token_name(token: i32) -> String {
    let named = usize::try_from(token - FIRST_RESERVED).ok();

    if let Some(index) = named {
        return RESERVED_WORDS
            .iter()
            .chain(&SYMBOLS)
            .nth(index)
            .copied()
            .unwrap_or("?")
            .to_owned();
    }

    match u8::try_from(token) {
        Ok(byte) if byte.is_ascii_graphic() || byte == b' ' => char::from(byte).to_string(),
        _ => format!("<\\{token}>"),
    }
}

pub fn reserved_name(token: i32) -> &'static str {
    RESERVED_WORDS[(token - FIRST_RESERVED) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sem {
    Int(i64),
    Float(f64),
    Str(StrId),
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub token: i32,
    pub sem: Sem,
    pub line: i32,
    pub start: u32,
    pub end: u32,
}

impl Token {
    pub fn int(&self) -> i64 {
        match self.sem {
            Sem::Int(value) => value,
            _ => 0,
        }
    }

    pub fn str(&self) -> Option<StrId> {
        match self.sem {
            Sem::Str(id) => Some(id),
            _ => None,
        }
    }

    pub fn name(&self) -> Option<StrId> {
        (self.token == TK_NAME).then(|| self.str()).flatten()
    }

    pub fn string(&self) -> Option<StrId> {
        (self.token == TK_STRING).then(|| self.str()).flatten()
    }

    pub fn is_reserved(&self) -> bool {
        (FIRST_RESERVED..=LAST_RESERVED).contains(&self.token)
    }

    pub fn is_reserved_non_value(&self) -> bool {
        self.is_reserved()
            && !matches!(
                self.token,
                TK_TRUE | TK_FALSE | TK_NIL | TK_PPARENT | TK_PARENT
            )
    }

    pub fn is_narrow(&self) -> bool {
        self.token == TK_IN || (TK_CASE..FIRST_COMPAT).contains(&self.token)
    }

    pub fn is_non_compatible(&self) -> bool {
        (FIRST_NON_COMPAT..END_NON_COMPAT).contains(&self.token)
    }

    pub fn is_template_brace(&self) -> bool {
        self.sem == TEMPLATE_BRACE
    }

    pub fn is_overridable(&self) -> bool {
        self.token == TK_PARENT || self.token == TK_PPARENT
    }
}

const EOZ: i32 = -1;
const TEMPLATE_BRACE: Sem = Sem::Int(1);

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub builtin_operators: crate::builtin::BuiltinOperators,
}

struct Lexer<'a> {
    source: &'a [u8],
    reporter: Reporter<'a>,
    token_start: usize,
    token_line: i32,
    position: usize,
    current: i32,
    line_start: usize,
    lines: i32,
    buffer: Vec<u8>,
    tokens: Vec<Token>,
    strings: &'a mut Strings,
    builtin_operators: crate::builtin::BuiltinOperators,
    interpolating: usize,
}

fn is_alpha(c: i32) -> bool {
    (0..256).contains(&c) && ((c as u8).is_ascii_alphabetic() || c == b'_' as i32)
}

fn is_alnum(c: i32) -> bool {
    is_alpha(c) || is_digit(c)
}

fn is_digit(c: i32) -> bool {
    (b'0' as i32..=b'9' as i32).contains(&c)
}

fn is_hex_digit(c: i32) -> bool {
    (0..256).contains(&c) && (c as u8).is_ascii_hexdigit()
}

fn is_space(c: i32) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0a | 0x0b | 0x0c | 0x0d)
}

fn is_high_bit(c: i32) -> bool {
    c != EOZ && (c & 0x80) != 0
}

impl<'a> Lexer<'a> {
    fn next(&mut self) {
        self.current = match self.source.get(self.position) {
            Some(&byte) => {
                self.position += 1;
                i32::from(byte)
            }
            None => {
                self.position = self.source.len() + 1;
                EOZ
            }
        };
    }

    fn current_index(&self) -> usize {
        self.position.saturating_sub(1).min(self.source.len())
    }

    fn save(&mut self, c: i32) {
        self.buffer.push(c as u8);
    }

    fn save_and_next(&mut self) {
        self.save(self.current);
        self.next();
    }

    fn check_next1(&mut self, c: u8) -> bool {
        if self.current == i32::from(c) {
            self.next();
            true
        } else {
            false
        }
    }

    fn check_next2(&mut self, set: &[u8; 2]) -> bool {
        if self.current == i32::from(set[0]) || self.current == i32::from(set[1]) {
            self.save_and_next();
            true
        } else {
            false
        }
    }

    fn is_newline(&self) -> bool {
        self.current == b'\n' as i32 || self.current == b'\r' as i32
    }

    fn increment_line(&mut self) {
        let old = self.current;
        self.next();

        if self.is_newline() && self.current != old {
            self.next();
        }

        self.lines += 1;
        self.line_start = self.current_index();
    }

    fn line_text(&self) -> &[u8] {
        let end = self.current_index().max(self.line_start);
        &self.source[self.line_start..end]
    }

    fn line_mentions(&self, needle: &[u8]) -> bool {
        self.line_text()
            .windows(needle.len())
            .any(|window| window == needle)
    }

    fn intern(&mut self, bytes: &[u8]) -> StrId {
        self.strings.intern(bytes)
    }

    fn read_numeral(&mut self) -> Result<(i32, Sem)> {
        let mut exponent = b"Ee";
        let first = self.current;
        self.save_and_next();

        if first == b'0' as i32 && self.check_next2(b"xX") {
            exponent = b"Pp";
        }

        loop {
            if self.check_next2(exponent) {
                self.check_next2(b"-+");
            } else if is_hex_digit(self.current)
                || self.current == b'.' as i32
                || self.current == b'o' as i32
            {
                self.save_and_next();
            } else if self.current == b'_' as i32 {
                self.next();
            } else {
                break;
            }
        }

        if is_alpha(self.current) {
            self.save_and_next();

            if self.buffer.ends_with(b"m") && self.current == b's' as i32 {
                self.save_and_next();
            }
        }

        while is_alnum(self.current) && milliseconds(&self.buffer).is_some() {
            self.save_and_next();
        }

        match str_to_number(&self.buffer).or_else(|| milliseconds(&self.buffer)) {
            Some(Number::Int(value)) => Ok((TK_INT, Sem::Int(value))),
            Some(Number::Float(value)) => Ok((TK_FLT, Sem::Float(value))),
            None => Err(self.error("malformed number", &String::from_utf8_lossy(&self.buffer))),
        }
    }

    fn skip_separator(&mut self) -> usize {
        let mut count = 0;
        let delimiter = self.current;
        self.save_and_next();

        while self.current == b'=' as i32 {
            self.save_and_next();
            count += 1;
        }

        if self.current == delimiter {
            count + 2
        } else if count == 0 {
            1
        } else {
            0
        }
    }

    fn read_long_string(&mut self, separator: usize) -> Result<StrId> {
        self.save_and_next();

        if self.is_newline() {
            self.increment_line();
        }

        loop {
            match self.current {
                EOZ => {
                    let message = format!(
                        "unfinished long string (starting at line {})",
                        self.token_line
                    );
                    return Err(self.error(&message, "<eof>"));
                }
                c if c == b']' as i32 => {
                    if self.skip_separator() == separator {
                        self.save_and_next();
                        break;
                    }
                }
                c if c == b'\n' as i32 || c == b'\r' as i32 => {
                    self.save(b'\n' as i32);
                    self.increment_line();
                }
                _ => self.save_and_next(),
            }
        }

        let end = self.buffer.len() - separator;
        let content = self.buffer[1..end].to_vec();
        Ok(self.intern(&content))
    }

    fn hex_digit_value(&mut self) -> Result<u32> {
        self.next();

        if !is_hex_digit(self.current) {
            return Err(self.string_error("hexadecimal digit expected"));
        }

        Ok(char::from(self.current as u8).to_digit(16).unwrap_or(0))
    }

    fn read_utf8_escape(&mut self) -> Result<()> {
        self.next();

        if self.current != b'{' as i32 {
            return Err(self.string_error("missing '{'"));
        }

        let mut value = self.hex_digit_value()?;

        loop {
            self.next();

            if !is_hex_digit(self.current) {
                break;
            }

            if value > (0x7FFF_FFFF >> 4) {
                return Err(self.string_error("UTF-8 value too large"));
            }

            value = (value << 4) + char::from(self.current as u8).to_digit(16).unwrap_or(0);
        }

        if self.current != b'}' as i32 {
            return Err(self.string_error("missing '}'"));
        }

        self.next();
        let mut encoded = [0u8; 8];
        let length = utf8_escape(&mut encoded, value);
        self.buffer.extend_from_slice(&encoded[8 - length..]);
        Ok(())
    }

    fn read_decimal_escape(&mut self) -> Result<i32> {
        let mut value = 0;
        let mut digits = 0;

        while digits < 3 && is_digit(self.current) {
            value = 10 * value + self.current - b'0' as i32;
            self.next();
            digits += 1;
        }

        if value > 255 {
            return Err(self.string_error("decimal escape too large"));
        }

        Ok(value)
    }

    fn process_escape(&mut self) -> Result<()> {
        self.next();

        let decoded = match self.current {
            c if c == b'a' as i32 => 0x07,
            c if c == b'b' as i32 => 0x08,
            c if c == b'f' as i32 => 0x0c,
            c if c == b'n' as i32 => b'\n' as i32,
            c if c == b'r' as i32 => b'\r' as i32,
            c if c == b't' as i32 => b'\t' as i32,
            c if c == b'v' as i32 => 0x0b,
            c if c == b'x' as i32 => {
                let high = self.hex_digit_value()?;
                let low = self.hex_digit_value()?;
                ((high << 4) + low) as i32
            }
            c if c == b'u' as i32 => return self.read_utf8_escape(),
            c if c == b'\n' as i32 || c == b'\r' as i32 => {
                self.increment_line();
                self.save(b'\n' as i32);
                return Ok(());
            }
            c if c == b'\\' as i32 || c == b'"' as i32 || c == b'\'' as i32 || c == b'{' as i32 => {
                c
            }
            EOZ => return Ok(()),
            c if c == b'z' as i32 => {
                self.next();

                while is_space(self.current) {
                    if self.is_newline() {
                        self.increment_line();
                    } else {
                        self.next();
                    }
                }

                return Ok(());
            }
            c if is_digit(c) => {
                let value = self.read_decimal_escape()?;
                self.save(value);
                return Ok(());
            }
            _ => return Err(self.string_error("invalid escape sequence")),
        };

        self.next();
        self.save(decoded);
        Ok(())
    }

    fn read_string(&mut self, delimiter: i32) -> Result<StrId> {
        self.next();

        while self.current != delimiter {
            match self.current {
                EOZ => return Err(self.error("unfinished string", "<eof>")),
                c if c == b'\n' as i32 || c == b'\r' as i32 => {
                    return Err(self.string_error("unfinished string"));
                }
                c if c == b'\\' as i32 => self.process_escape()?,
                _ => self.save_and_next(),
            }
        }

        self.next();
        let content = std::mem::take(&mut self.buffer);
        Ok(self.intern(&content))
    }

    fn token(&self, token: i32, sem: Sem) -> Token {
        Token {
            token,
            sem,
            line: self.lines,
            start: u32::try_from(self.token_start).unwrap_or(0),
            end: u32::try_from(self.current_index()).unwrap_or(0),
        }
    }

    fn push(&mut self, token: i32, sem: Sem) {
        self.tokens.push(self.token(token, sem));
    }

    fn error(&self, message: &str, near: &str) -> Error {
        self.reporter.error(
            &format!("{message} near '{near}'"),
            "",
            Place::Token(Token {
                line: self.token_line,
                ..self.token(TK_NAME, Sem::Int(0))
            }),
        )
    }

    fn string_error(&self, message: &str) -> Error {
        self.error(message, "<string>")
    }

    fn read_interpolated(&mut self, delimiter: i32) -> Result<()> {
        self.reporter
            .check_nesting(self.interpolating, || Place::Line(self.lines))?;
        self.interpolating += 1;

        self.push(b'(' as i32, Sem::Int(0));
        let first = self.tokens.len();

        while self.current != delimiter {
            match self.current {
                c if c == b'{' as i32 => {
                    self.push_text(first);
                    self.read_part(first)?;
                }
                EOZ => return Err(self.error("unfinished string", "<eof>")),
                c if c == b'\n' as i32 || c == b'\r' as i32 => {
                    return Err(self.string_error("unfinished string"));
                }
                c if c == b'\\' as i32 => self.process_escape()?,
                _ => self.save_and_next(),
            }
        }

        self.push_text(first);

        if self.tokens.len() == first {
            let nothing = self.intern(b"");
            self.push(TK_STRING, Sem::Str(nothing));
        }

        self.next();
        self.push(b')' as i32, Sem::Int(0));
        self.interpolating -= 1;
        Ok(())
    }

    fn join_part(&mut self, first: usize) {
        if self.tokens.len() > first {
            self.push(TK_CONCAT, Sem::Int(0));
        }
    }

    /// Adds the text that was read since the last part of a template.
    fn push_text(&mut self, first: usize) {
        if self.buffer.is_empty() {
            return;
        }

        self.join_part(first);
        let content = std::mem::take(&mut self.buffer);
        let text = self.intern(&content);
        self.push(TK_STRING, Sem::Str(text));
    }

    /// Reads `{value}` as `tostring((value))` and `{value:.2f}` as `"%.2f":format((value))`.
    fn read_part(&mut self, first: usize) -> Result<()> {
        self.join_part(first);
        self.token_start = self.current_index();
        self.token_line = self.lines;
        self.next();
        let opening = self.token(TK_TOTEXT, Sem::Int(0));
        let start = self.tokens.len();
        let format = self.read_part_value()?;

        if self.tokens.len() == start {
            return Err(self.reporter.error(
                "a text template has nothing in its braces",
                "write a value between '{' and '}', or '\\{' for the character.",
                Place::Token(opening),
            ));
        }

        let bracket = Token {
            token: b'(' as i32,
            sem: TEMPLATE_BRACE,
            ..opening
        };

        let mut conversion = vec![opening];

        if let Some(format) = format {
            let name = self.intern(b"format");
            conversion = [
                (TK_STRING, Sem::Str(format)),
                (b':' as i32, Sem::Int(0)),
                (TK_NAME, Sem::Str(name)),
            ]
            .map(|(token, sem)| Token {
                token,
                sem,
                ..opening
            })
            .to_vec();
        }

        conversion.extend([bracket, bracket]);
        self.tokens.splice(start..start, conversion);
        self.push(b')' as i32, TEMPLATE_BRACE);
        self.push(b')' as i32, TEMPLATE_BRACE);
        self.buffer.clear();
        Ok(())
    }

    /// Reads up to the `}` after a value in a template, and returns what formats the value.
    fn read_part_value(&mut self) -> Result<Option<StrId>> {
        let mut braces = Braces::default();

        loop {
            let (token, sem) = self.lex()?;

            if token == TK_EOS {
                return Ok(None);
            }

            let symbol = u8::try_from(token).map_or(Symbol::Code, |symbol| {
                braces.read(symbol, &self.source[self.current_index()..])
            });

            match symbol {
                Symbol::Code => self.push(token, sem),
                Symbol::End => return Ok(None),
                Symbol::Format { length, is_known } => {
                    return self.read_format(length, is_known).map(Some);
                }
            }
        }
    }

    fn read_format(&mut self, length: usize, is_known: bool) -> Result<StrId> {
        let mut format = b"%".to_vec();
        self.token_start = self.current_index();

        for _ in 0..length {
            format.push(self.current as u8);
            self.next();
        }

        if !is_known {
            let end = u32::try_from(self.current_index() + 1).unwrap_or(0);
            let written = String::from_utf8_lossy(&format[1..]).into_owned();

            return Err(self.reporter.error(
                &format!("unknown format '{written}' in a text template"),
                "write one such as ':.2f', ':02d', ':x' or ':8s'.",
                Place::Token(Token {
                    end,
                    ..self.token(TK_STRING, Sem::Int(0))
                }),
            ));
        }

        self.next();
        Ok(self.intern(&format))
    }

    fn compound(&mut self, operator: i32, plain: i32) -> (i32, Sem) {
        if self.check_next1(b'=') {
            (b'=' as i32, Sem::Int(i64::from(operator)))
        } else {
            (plain, Sem::Int(0))
        }
    }

    fn read_name(&mut self) -> (i32, Sem) {
        loop {
            self.save_and_next();

            if !(is_alnum(self.current) || is_high_bit(self.current)) {
                break;
            }
        }

        let name = std::mem::take(&mut self.buffer);
        let id = self.intern(&name);

        if let Some(index) = RESERVED_WORDS
            .iter()
            .position(|word| word.as_bytes() == name.as_slice())
        {
            let token = FIRST_RESERVED + index as i32;

            match token {
                TK_NEW | TK_PNEW => self.builtin_operators.new = true,
                TK_EXTENDS => self.builtin_operators.extends = true,
                TK_INSTANCEOF => self.builtin_operators.instanceof = true,
                _ => {}
            }

            return (token, Sem::Str(id));
        }

        (TK_NAME, Sem::Str(id))
    }

    fn skip_comment(&mut self) -> Result<bool> {
        if self.current == b'[' as i32 {
            let separator = self.skip_separator();
            self.buffer.clear();

            if separator >= 2 {
                self.read_long_string(separator)?;
                self.buffer.clear();
                return Ok(self.line_mentions(b"@fallthrough"));
            }
        }

        while self.current == b' ' as i32 {
            self.next();
        }

        while !self.is_newline() && self.current != EOZ {
            self.next();
        }

        self.buffer.clear();
        Ok(self.line_mentions(b"@fallthrough"))
    }

    fn lex(&mut self) -> Result<(i32, Sem)> {
        self.buffer.clear();

        loop {
            self.token_start = self.current_index();
            self.token_line = self.lines;
            let c = self.current;

            match c {
                EOZ => return Ok((TK_EOS, Sem::Int(0))),
                0x0a | 0x0d => self.increment_line(),
                0x20 | 0x0c | 0x09 | 0x0b => self.next(),
                0x2d => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((b'=' as i32, Sem::Int(i64::from(b'-'))));
                    }

                    if self.check_next1(b'>') {
                        return Ok((TK_ARROW, Sem::Int(0)));
                    }

                    if self.current != b'-' as i32 {
                        return Ok((b'-' as i32, Sem::Int(0)));
                    }

                    self.next();

                    if self.skip_comment()? {
                        return Ok((TK_FALLTHROUGH, Sem::Int(0)));
                    }
                }
                0x5b => {
                    let separator = self.skip_separator();
                    self.buffer.clear();

                    if separator >= 2 {
                        let text = self.read_long_string(separator)?;
                        return Ok((TK_STRING, Sem::Str(text)));
                    }

                    if separator == 0 {
                        return Err(self.string_error("invalid long string delimiter"));
                    }

                    return Ok((b'[' as i32, Sem::Int(0)));
                }
                0x3d => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((TK_EQ, Sem::Int(0)));
                    }

                    return Ok((b'=' as i32, Sem::Int(0)));
                }
                0x3c => {
                    self.next();

                    if self.check_next1(b'=') {
                        if self.check_next1(b'>') {
                            self.builtin_operators.spaceship = true;
                            return Ok((TK_SPACESHIP, Sem::Int(0)));
                        }

                        return Ok((TK_LE, Sem::Int(0)));
                    }

                    if self.check_next1(b'<') {
                        return Ok(self.compound(TK_SHL, TK_SHL));
                    }

                    return Ok((b'<' as i32, Sem::Int(0)));
                }
                0x3e => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((TK_GE, Sem::Int(0)));
                    }

                    if self.check_next1(b'>') {
                        return Ok(self.compound(TK_SHR, TK_SHR));
                    }

                    return Ok((b'>' as i32, Sem::Int(0)));
                }
                0x2f => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((b'=' as i32, Sem::Int(i64::from(b'/'))));
                    }

                    if self.check_next1(b'/') {
                        return Ok(self.compound(TK_IDIV, TK_IDIV));
                    }

                    return Ok((b'/' as i32, Sem::Int(0)));
                }
                0x3a => {
                    self.next();

                    if self.check_next1(b':') {
                        return Ok((TK_DBCOLON, Sem::Int(0)));
                    }

                    if self.check_next1(b'=') {
                        return Ok((TK_WALRUS, Sem::Int(0)));
                    }

                    return Ok((b':' as i32, Sem::Int(0)));
                }
                0x22 | 0x27 => {
                    let text = self.read_string(c)?;
                    return Ok((TK_STRING, Sem::Str(text)));
                }
                0x24 => {
                    self.next();
                    let delimiter = self.current;

                    if !self.check_next1(b'"') && !self.check_next1(b'\'') {
                        return Ok((b'$' as i32, Sem::Int(0)));
                    }

                    self.read_interpolated(delimiter)?;
                }
                0x2e => {
                    self.save_and_next();

                    if self.check_next1(b'.') {
                        if self.check_next1(b'.') {
                            return Ok((TK_DOTS, Sem::Int(0)));
                        }

                        return Ok(self.compound(TK_CONCAT, TK_CONCAT));
                    }

                    if !is_digit(self.current) {
                        return Ok((b'.' as i32, Sem::Int(0)));
                    }

                    return self.read_numeral();
                }
                0x30..=0x39 => return self.read_numeral(),
                0x7e => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((TK_NE, Sem::Int(0)));
                    }

                    return Ok((b'~' as i32, Sem::Int(0)));
                }
                0x21 => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((TK_NE2, Sem::Int(0)));
                    }

                    let bang = self.intern(b"!");
                    return Ok((TK_NOT, Sem::Str(bang)));
                }
                0x3f => {
                    self.next();

                    if self.check_next1(b'?') {
                        return Ok(self.compound(TK_COAL, TK_COAL));
                    }

                    return Ok((b'?' as i32, Sem::Int(0)));
                }
                0x2a => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((b'=' as i32, Sem::Int(i64::from(b'*'))));
                    }

                    if self.check_next1(b'*') {
                        self.builtin_operators.ipow = true;
                        return Ok(self.compound(TK_IPOW, TK_IPOW));
                    }

                    return Ok((b'*' as i32, Sem::Int(0)));
                }
                0x7c => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((b'=' as i32, Sem::Int(i64::from(c))));
                    }

                    if self.check_next1(b'>') {
                        return Ok((TK_PIPE, Sem::Int(0)));
                    }

                    return Ok((c, Sem::Int(0)));
                }
                0x2b => {
                    self.next();

                    if self.check_next1(b'=') {
                        return Ok((b'=' as i32, Sem::Int(i64::from(c))));
                    }

                    if self.check_next1(b'+') {
                        return Ok((TK_PLUSPLUS, Sem::Int(0)));
                    }

                    return Ok((c, Sem::Int(0)));
                }
                0x5e | 0x25 | 0x26 => {
                    self.next();
                    return Ok(self.compound(c, c));
                }
                _ => {
                    if is_alpha(c) || is_high_bit(c) {
                        return Ok(self.read_name());
                    }

                    self.next();
                    return Ok((c, Sem::Int(0)));
                }
            }
        }
    }
}

fn utf8_escape(buffer: &mut [u8; 8], mut value: u32) -> usize {
    let mut count = 1;

    if value < 0x80 {
        buffer[7] = value as u8;
    } else {
        let mut first_byte_max: u32 = 0x3f;

        loop {
            buffer[8 - count] = (0x80 | (value & 0x3f)) as u8;
            count += 1;
            value >>= 6;
            first_byte_max >>= 1;

            if value <= first_byte_max {
                break;
            }
        }

        buffer[8 - count] = ((!first_byte_max << 1) | value) as u8;
    }

    count
}

pub fn tokenize(reporter: Reporter<'_>, strings: &mut Strings) -> Result<Lexed> {
    tokenize_with_macros(reporter, strings, &mut Includes::new()).map(|(lexed, _)| lexed)
}

fn include_file(path: &[u8], strings: &mut Strings, includes: &mut Includes) -> Result<Included> {
    let source = match includes.open(path) {
        Ok(source) => source,
        Err(refused) => return Ok(Err(refused)),
    };

    let chunk = format!("@{}", String::from_utf8_lossy(path));

    let reporter = Reporter {
        source: &source,
        chunk: &chunk,
    };

    let (mut lexed, macros) = tokenize_with_macros(reporter, strings, includes)?;
    includes.close();

    for token in &mut lexed.tokens {
        (token.start, token.end) = (0, 0);
    }

    Ok(Ok((lexed.tokens, macros)))
}

fn tokenize_with_macros(
    reporter: Reporter<'_>,
    strings: &mut Strings,
    includes: &mut Includes,
) -> Result<(Lexed, Macros)> {
    let mut lexer = Lexer {
        source: reporter.source,
        reporter,
        token_start: 0,
        token_line: 1,
        position: 0,
        current: EOZ,
        line_start: 0,
        lines: 1,
        buffer: Vec::new(),
        tokens: Vec::new(),
        strings,
        builtin_operators: crate::builtin::BuiltinOperators::default(),
        interpolating: 0,
    };

    lexer.next();

    loop {
        let (token, sem) = lexer.lex()?;
        lexer.push(token, sem);

        if token == TK_EOS {
            break;
        }
    }

    let builtin_operators = lexer.builtin_operators;
    let mut tokens = lexer.tokens;
    let macros = crate::preprocessor::preprocess(
        &mut tokens,
        lexer.strings,
        &mut |path, strings| include_file(path, strings, includes),
        reporter,
    )?;
    Ok((
        Lexed {
            tokens,
            builtin_operators,
        },
        macros,
    ))
}
