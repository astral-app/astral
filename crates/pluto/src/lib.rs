mod builtin;
mod code;
mod constexpr;
mod dump;
mod expdesc;
mod expr;
mod func;
mod lexer;
mod listing;
mod number;
mod opcodes;
mod parser;
mod proto;
mod stat;
mod strings;
mod types;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Syntax(String),
    Unsupported(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Syntax(message) => write!(f, "syntax error: {message}"),
            Error::Unsupported(feature) => write!(f, "unsupported Pluto feature: {feature}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn parse(source: &[u8], chunkname: &str) -> Result<(strings::Strings, proto::Proto)> {
    let mut strings = strings::Strings::default();
    let source_name = strings.intern(chunkname.as_bytes());
    let lexed = lexer::tokenize(source, &mut strings)?;
    let prelude = lexed
        .builtin_operators
        .any()
        .then(|| builtin::prelude(&mut strings, lexed.builtin_operators));
    let mut parser = parser::Parser::new(&mut strings, lexed.tokens, source_name);
    parser.prelude = prelude;
    let main = parser.mainfunc()?;
    Ok((strings, main))
}

pub fn compile(source: &[u8], chunkname: &str) -> Result<Vec<u8>> {
    let (strings, main) = parse(source, chunkname)?;
    Ok(dump::dump(&strings, &main))
}

pub fn listing(source: &[u8], chunkname: &str) -> Result<String> {
    let (strings, main) = parse(source, chunkname)?;
    Ok(listing::listing(&strings, &main))
}
