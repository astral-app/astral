mod builtin;
mod class;
mod code;
mod constexpr;
mod described;
mod dump;
mod expdesc;
mod expr;
mod func;
pub mod hashes;
pub mod includes;
mod lexer;
mod listing;
mod lists;
mod matching;
mod nesting;
mod number;
mod opcodes;
mod operators;
mod optimize;
mod parser;
mod preprocessor;
mod proto;
mod record;
mod report;
pub mod stack_room;
mod stat;
mod strings;
pub mod templates;
mod trailing;
mod types;
mod verify;
mod warnings;

pub use verify::verify;
pub use warnings::{Warning, WarningKind};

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

pub use expr::METHOD_CALL_IN_TERNARY;
pub use report::chunk_id;

pub type Result<T> = std::result::Result<T, Error>;

fn parser_for<'s>(
    source: &'s [u8],
    chunkname: &'s str,
    strings: &'s mut strings::Strings,
) -> Result<parser::Parser<'s>> {
    let source_name = strings.intern(chunkname.as_bytes());

    let reporter = report::Reporter {
        source,
        chunk: chunkname,
    };

    let lexed = lexer::tokenize(reporter, strings)?;
    let prelude = lexed
        .builtin_operators
        .any()
        .then(|| builtin::prelude(strings, lexed.builtin_operators));
    let mut parser = parser::Parser::new(strings, lexed.tokens, source_name, reporter);
    parser.prelude = prelude;
    Ok(parser)
}

type Prepare<'a> = &'a dyn Fn(&mut parser::Parser<'_>);

struct Attempt {
    strings: strings::Strings,
    warnings: Vec<Warning>,
    main: Result<proto::Proto>,
    met_unclear_guard: bool,
}

fn attempt(source: &[u8], chunkname: &str, prepare: Prepare, guards: bool) -> Result<Attempt> {
    let mut strings = strings::Strings::default();
    let mut parser = parser_for(source, chunkname, &mut strings)?;
    parser.prefers_guards = guards;
    prepare(&mut parser);
    let main = parser.mainfunc();
    let warnings = std::mem::take(&mut parser.warnings);
    let met_unclear_guard = parser.met_unclear_guard;

    Ok(Attempt {
        strings,
        warnings,
        main,
        met_unclear_guard,
    })
}

/// Reads the source as it always was, and once more for a file that only compiles when the `else`
/// behind a local belongs to the local rather than to the `if` around it.
fn parse(
    source: &[u8],
    chunkname: &str,
    prepare: Prepare,
) -> Result<(strings::Strings, Vec<Warning>, proto::Proto)> {
    let first = attempt(source, chunkname, prepare, false)?;

    let error = match first.main {
        Ok(main) => return Ok((first.strings, first.warnings, main)),
        Err(error) => error,
    };

    if !first.met_unclear_guard {
        return Err(error);
    }

    let second = attempt(source, chunkname, prepare, true)?;

    match second.main {
        Ok(main) => Ok((second.strings, second.warnings, main)),
        Err(Error::Syntax(message)) if !message.contains(stat::GUARD_STAYS) => {
            Err(Error::Syntax(message))
        }
        Err(_) => Err(error),
    }
}

fn plain(_: &mut parser::Parser) {}

fn optimized(parser: &mut parser::Parser) {
    parser.optimizer = Some(optimize::Optimizer::new(&parser.tokens));
}

/// Changes whenever the compiler writes different bytecode for the same source.
pub const BYTECODE_VERSION: &str = "Pluto 0.14.1, astral 4";

pub fn compile(source: &[u8], chunkname: &str) -> Result<Vec<u8>> {
    let (strings, _, main) = parse(source, chunkname, &plain)?;
    Ok(dump::dump(&strings, &main))
}

pub fn compile_optimized(source: &[u8], chunkname: &str) -> Result<Vec<u8>> {
    let (strings, _, main) = parse(source, chunkname, &optimized)?;
    Ok(dump::dump(&strings, &main))
}

pub fn listing_optimized(source: &[u8], chunkname: &str) -> Result<String> {
    let (strings, _, main) = parse(source, chunkname, &optimized)?;
    Ok(listing::listing(&strings, &main))
}

pub fn listing(source: &[u8], chunkname: &str) -> Result<String> {
    let (strings, _, main) = parse(source, chunkname, &plain)?;
    Ok(listing::listing(&strings, &main))
}

/// What looks wrong in source that compiles, in source order.
pub fn warnings(source: &[u8], chunkname: &str) -> Result<Vec<Warning>> {
    warnings_with(source, chunkname, None)
}

/// The same, with each use of a global that is not in `globals`.
pub fn warnings_among(source: &[u8], chunkname: &str, globals: &[String]) -> Result<Vec<Warning>> {
    warnings_with(source, chunkname, Some(globals))
}

fn warnings_with(
    source: &[u8],
    chunkname: &str,
    globals: Option<&[String]>,
) -> Result<Vec<Warning>> {
    let prepare = |parser: &mut parser::Parser| {
        parser.known_globals = globals.map(|globals| {
            globals
                .iter()
                .map(|name| parser.intern(name.as_bytes()))
                .collect()
        });
        parser.quiet = false;
    };

    let (_, mut warnings, _) = parse(source, chunkname, &prepare)?;
    warnings.retain(|warning| warning.kind.on_by_default());
    warnings.sort_by_key(|warning| warning.line);
    Ok(warnings)
}
