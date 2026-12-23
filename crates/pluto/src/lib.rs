mod builtin;
mod class;
mod code;
mod constexpr;
mod dump;
mod expdesc;
mod expr;
mod func;
pub mod hashes;
mod lexer;
mod listing;
mod number;
mod opcodes;
mod optimize;
mod parser;
mod preprocessor;
mod proto;
mod report;
mod stat;
mod strings;
mod types;
mod verify;

pub use verify::verify;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Syntax(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Syntax(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

pub use report::chunk_id;

pub type Result<T> = std::result::Result<T, Error>;

fn parse(
    source: &[u8],
    chunkname: &str,
    optimize: bool,
) -> Result<(strings::Strings, proto::Proto)> {
    let mut strings = strings::Strings::default();
    let source_name = strings.intern(chunkname.as_bytes());
    let reporter = report::Reporter {
        source,
        chunk: chunkname,
    };
    let lexed = lexer::tokenize(reporter, &mut strings)?;
    let prelude = lexed
        .builtin_operators
        .any()
        .then(|| builtin::prelude(&mut strings, lexed.builtin_operators));
    let mut parser = parser::Parser::new(&mut strings, lexed.tokens, source_name, reporter);
    parser.prelude = prelude;
    if optimize {
        parser.optimizer = Some(optimize::Optimizer::new(&parser.tokens));
    }
    let main = parser.mainfunc()?;
    Ok((strings, main))
}

pub fn compile(source: &[u8], chunkname: &str) -> Result<Vec<u8>> {
    let (strings, main) = parse(source, chunkname, false)?;
    Ok(dump::dump(&strings, &main))
}

pub fn compile_optimized(source: &[u8], chunkname: &str) -> Result<Vec<u8>> {
    let (strings, main) = parse(source, chunkname, true)?;
    Ok(dump::dump(&strings, &main))
}

pub fn listing_optimized(source: &[u8], chunkname: &str) -> Result<String> {
    let (strings, main) = parse(source, chunkname, true)?;
    Ok(listing::listing(&strings, &main))
}

pub fn listing(source: &[u8], chunkname: &str) -> Result<String> {
    let (strings, main) = parse(source, chunkname, false)?;
    Ok(listing::listing(&strings, &main))
}
