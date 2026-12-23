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
        expand(tokens, &mut macros, &problems)?;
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

fn expand(tokens: &mut Vec<Token>, macros: &mut Macros, problems: &Problems<'_>) -> Result<()> {
    let mut i = 0;
    while i < tokens.len() {
        let Some(name) = tokens[i].str().filter(|_| tokens[i].token == TK_NAME) else {
            i += 1;
            continue;
        };
        let Some(definition) = macros.get_mut(&name) else {
            i += 1;
            continue;
        };
        tokens.remove(i);
        let line = tokens.get(i).map_or(0, |token| token.line);
        for token in &mut definition.sub {
            token.line = line;
        }
        let definition = definition.clone();
        if definition.functionlike {
            i = expand_call(tokens, i, &definition, problems)?;
            continue;
        }
        let self_referencing = definition
            .sub
            .iter()
            .any(|token| token.token == TK_NAME && token.str() == Some(name));
        let count = definition.sub.len();
        tokens.splice(i..i, definition.sub);
        if self_referencing {
            i += count;
        }
    }
    Ok(())
}

fn expand_call(
    tokens: &mut Vec<Token>,
    i: usize,
    definition: &Macro,
    problems: &Problems<'_>,
) -> Result<usize> {
    if tokens.get(i).map(|token| token.token) != Some(ch(b'(')) {
        return Err(problems.at(tokens, i, "expected '(' to invoke function-like alias"));
    }
    let mut arguments: HashMap<StrId, Vec<Token>> = HashMap::new();
    for param in &definition.params {
        if i >= tokens.len() {
            break;
        }
        tokens.remove(i);
        let mut collected = Vec::new();
        let (mut parens, mut curlys) = (0, 0);
        while i < tokens.len() {
            let token = tokens[i].token;
            if parens == 0 && curlys == 0 && (token == ch(b',') || token == ch(b')')) {
                break;
            }
            match token {
                t if t == ch(b'(') => parens += 1,
                t if t == ch(b')') => parens -= 1,
                t if t == ch(b'{') => curlys += 1,
                t if t == ch(b'}') => curlys -= 1,
                _ => {}
            }
            collected.push(tokens.remove(i));
        }
        arguments.entry(*param).or_insert(collected);
    }
    if tokens.get(i).map(|token| token.token) != Some(ch(b')')) {
        return Err(problems.at(
            tokens,
            i,
            "expected ')' after argument list for function-like alias",
        ));
    }
    tokens.remove(i);
    let mut replacement = Vec::new();
    for token in &definition.sub {
        let argument = token
            .str()
            .filter(|_| token.token == TK_NAME)
            .and_then(|id| arguments.get(&id));
        match argument {
            Some(argument) => replacement.extend_from_slice(argument),
            None => replacement.push(*token),
        }
    }
    let count = replacement.len();
    tokens.splice(i..i, replacement);
    Ok(i + count)
}
