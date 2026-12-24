use std::collections::HashMap;

use crate::builtin::LINE_INJECTED;
use crate::lexer::{TK_EOS, TK_NAME, TK_STRING, Token};
use crate::report::{Place, Reporter, quoted, quoted_kind};
use crate::strings::{StrId, Strings};
use crate::{Error, Result};

#[derive(Clone, Default)]
pub struct Macro {
    functionlike: bool,
    params: Vec<StrId>,
    sub: Vec<Token>,
}

pub type Macros = HashMap<StrId, Macro>;
pub type Included = Option<(Vec<Token>, Macros)>;
pub type IncludeFile<'a> = &'a mut dyn FnMut(&[u8], &mut Strings) -> Result<Included>;

/// More tokens than any addon has, and few enough that aliases naming each other fail at once.
const MOST_EXPANDED: usize = 1 << 20;

const fn ch(byte: u8) -> i32 {
    byte as i32
}

/// An error at a token. The strings are only read to name that token.
struct Problems<'a> {
    reporter: Reporter<'a>,
}

impl Problems<'_> {
    fn at(&self, tokens: &[Token], at: usize, message: &str) -> Error {
        let Some(token) = tokens.get(at).or(tokens.last()) else {
            return self.reporter.error(message, "", Place::Line(0));
        };

        self.reporter.error(message, "", Place::Token(*token))
    }

    fn near(&self, tokens: &[Token], at: usize, message: &str, strings: &Strings) -> Error {
        let near = tokens
            .get(at)
            .map_or_else(|| quoted_kind(TK_EOS), |token| quoted(token, strings));
        self.at(tokens, at, &format!("{message} near {near}"))
    }
}

fn directive(tokens: &[Token], at: usize, strings: &Strings) -> Option<&'static str> {
    if tokens[at].token != ch(b'$') || tokens.get(at + 1)?.token != TK_NAME {
        return None;
    }

    match strings.get(tokens[at + 1].str()?) {
        b"alias" => Some("alias"),
        b"include" => Some("include"),
        _ => None,
    }
}

pub fn preprocess(
    tokens: &mut Vec<Token>,
    strings: &mut Strings,
    include: IncludeFile<'_>,
    reporter: Reporter<'_>,
) -> Result<Macros> {
    let problems = Problems { reporter };
    let mut macros = Macros::new();
    let mut i = 0;

    while i < tokens.len() {
        match directive(tokens, i, strings) {
            Some("alias") => i = read_alias(tokens, i, &mut macros, strings, &problems)?,
            Some("include") => {
                i = splice_include(tokens, i, strings, &mut macros, include, &problems)?
            }
            _ => i += 1,
        }
    }

    if !macros.is_empty() {
        expand(tokens, &macros, &problems)?;
    }

    Ok(macros)
}

fn read_alias(
    tokens: &mut Vec<Token>,
    begin: usize,
    macros: &mut Macros,
    strings: &Strings,
    problems: &Problems<'_>,
) -> Result<usize> {
    let mut i = begin + 2;

    if tokens[i].token != TK_NAME {
        return Err(problems.near(tokens, i, "expected alias name", strings));
    }

    let name = tokens[i].str().expect("alias name");
    let entry = macros.entry(name).or_default();
    i += 1;

    if tokens[i].token == ch(b'(') {
        entry.functionlike = true;

        loop {
            i += 1;

            if tokens[i].token != TK_NAME {
                return Err(problems.at(
                    tokens,
                    i,
                    "expected parameter name for function-like alias",
                ));
            }

            entry.params.push(tokens[i].str().expect("parameter name"));
            i += 1;

            if tokens[i].token != ch(b',') {
                break;
            }
        }

        if tokens[i].token != ch(b')') {
            return Err(problems.at(
                tokens,
                i,
                "expected ')' after parameter list for function-like alias",
            ));
        }

        i += 1;
    }

    if tokens[i].token != ch(b'=') {
        return Err(problems.at(tokens, i, "expected '=' after $alias <name>"));
    }

    i += 1;

    while tokens[i].line == tokens[i - 1].line || tokens[i - 1].token == ch(b'\\') {
        if tokens[i].token == TK_EOS {
            break;
        }

        if tokens[i].token == ch(b'\\') && tokens[i + 1].line != tokens[i].line {
            i += 1;
            continue;
        }

        entry.sub.push(tokens[i]);
        i += 1;
    }

    tokens.drain(begin..i);
    Ok(begin)
}

fn splice_include(
    tokens: &mut Vec<Token>,
    begin: usize,
    strings: &mut Strings,
    macros: &mut Macros,
    include: IncludeFile<'_>,
    problems: &Problems<'_>,
) -> Result<usize> {
    let at = begin + 2;

    if tokens[at].token != TK_STRING {
        return Err(problems.at(tokens, at, "expected string after $include"));
    }

    let path = strings
        .get(tokens[at].str().expect("include path"))
        .to_vec();

    let Some((mut included, included_macros)) = include(&path, strings)? else {
        return Err(problems.at(tokens, at, "cannot open file for $include"));
    };

    if included.last().is_some_and(|token| token.token == TK_EOS) {
        included.pop();
    }

    for token in &mut included {
        token.line = LINE_INJECTED;
    }

    let count = included.len();
    tokens.splice(begin..=at, included);

    for (name, definition) in included_macros {
        macros.entry(name).or_insert(definition);
    }

    Ok(begin + count)
}

fn expand(tokens: &mut Vec<Token>, macros: &Macros, problems: &Problems<'_>) -> Result<()> {
    let mut pending = std::mem::take(tokens);
    pending.reverse();
    let mut allowance = MOST_EXPANDED;

    while let Some(token) = pending.pop() {
        let name = token.str().filter(|_| token.token == TK_NAME);

        let Some((name, definition)) = name.and_then(|name| Some((name, macros.get(&name)?)))
        else {
            tokens.push(token);
            continue;
        };

        let line = pending.last().map_or(0, |next| next.line);
        let sub: Vec<Token> = definition
            .sub
            .iter()
            .map(|token| Token { line, ..*token })
            .collect();

        let replacement = if definition.functionlike {
            expand_call(&mut pending, tokens, definition, &sub, problems)?
        } else {
            sub
        };

        let self_referencing = definition
            .sub
            .iter()
            .any(|token| token.token == TK_NAME && token.str() == Some(name));

        let Some(left) = allowance.checked_sub(replacement.len() + 1) else {
            return Err(problems.at(&[token], 0, "aliases expand to too much code"));
        };

        allowance = left;

        if definition.functionlike || self_referencing {
            tokens.extend(replacement);
        } else {
            pending.extend(replacement.into_iter().rev());
        }
    }

    Ok(())
}

fn expand_call(
    pending: &mut Vec<Token>,
    done: &[Token],
    definition: &Macro,
    sub: &[Token],
    problems: &Problems<'_>,
) -> Result<Vec<Token>> {
    let next_is = |pending: &[Token], wanted: u8| {
        pending
            .last()
            .is_some_and(|token| token.token == ch(wanted))
    };

    let refused = |pending: &[Token], message: &str| {
        let near: Vec<Token> = pending
            .last()
            .or(done.last())
            .copied()
            .into_iter()
            .collect();
        problems.at(&near, 0, message)
    };

    if !next_is(pending, b'(') {
        return Err(refused(
            pending,
            "expected '(' to invoke function-like alias",
        ));
    }

    let mut arguments: HashMap<StrId, Vec<Token>> = HashMap::new();

    for param in &definition.params {
        if pending.pop().is_none() {
            break;
        }

        let mut collected = Vec::new();
        let (mut parens, mut curlys) = (0, 0);

        while let Some(token) = pending.last().copied() {
            let kind = token.token;

            if parens == 0 && curlys == 0 && (kind == ch(b',') || kind == ch(b')')) {
                break;
            }

            match kind {
                t if t == ch(b'(') => parens += 1,
                t if t == ch(b')') => parens -= 1,
                t if t == ch(b'{') => curlys += 1,
                t if t == ch(b'}') => curlys -= 1,
                _ => {}
            }

            collected.push(token);
            pending.pop();
        }

        arguments.entry(*param).or_insert(collected);
    }

    if !next_is(pending, b')') {
        return Err(refused(
            pending,
            "expected ')' after argument list for function-like alias",
        ));
    }

    pending.pop();
    let mut replacement = Vec::new();

    for token in sub {
        let argument = token
            .str()
            .filter(|_| token.token == TK_NAME)
            .and_then(|id| arguments.get(&id));

        match argument {
            Some(argument) => replacement.extend_from_slice(argument),
            None => replacement.push(*token),
        }

        if replacement.len() > MOST_EXPANDED {
            break;
        }
    }

    Ok(replacement)
}
