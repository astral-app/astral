use crate::handle::Lua;
use core::ffi::c_int;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use regex::{NoExpand, Regex, RegexBuilder};

use crate::api as lua;
use crate::host::api::Outcome;

pub const REGISTRY_KEY: &str = "astral.regex";
const MAX_PATTERN: usize = 2048;
const MAX_TEXT: usize = 1 << 20;
const MAX_CACHED: usize = 128;
const NEST_LIMIT: u32 = 64;
const MAX_PROGRAM_BYTES: usize = 1 << 20;

pub struct Compiled {
    regex: Regex,
    global: bool,
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Rc<Compiled>>> = RefCell::new(HashMap::new());
}

fn split_source(source: &str) -> (&str, &str) {
    source
        .strip_prefix('/')
        .and_then(|rest| rest.rsplit_once('/'))
        .filter(|(body, flags)| {
            !body.is_empty() && flags.chars().all(|flag| flag.is_ascii_alphabetic())
        })
        .unwrap_or((source, ""))
}

pub fn compile(source: &str) -> Result<Compiled, String> {
    if source.len() > MAX_PATTERN {
        return Err(format!("regex: pattern exceeds {MAX_PATTERN} bytes"));
    }

    let (body, flags) = split_source(source);
    let mut builder = RegexBuilder::new(body);
    builder.nest_limit(NEST_LIMIT);
    builder.size_limit(MAX_PROGRAM_BYTES);
    let mut global = false;

    for flag in flags.chars() {
        match flag {
            'g' => global = true,
            'i' => _ = builder.case_insensitive(true),
            'm' => _ = builder.multi_line(true),
            's' => _ = builder.dot_matches_new_line(true),
            'u' => {}
            other => return Err(format!("regex: unsupported flag '{other}'")),
        }
    }

    let regex = builder.build().map_err(|error| format!("regex: {error}"))?;

    Ok(Compiled { regex, global })
}

fn cached(source: &str) -> Result<Rc<Compiled>, String> {
    if let Some(found) = CACHE.with(|cache| cache.borrow().get(source).cloned()) {
        return Ok(found);
    }

    let compiled = Rc::new(compile(source)?);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();

        if cache.len() >= MAX_CACHED {
            cache.clear();
        }

        cache.insert(source.to_owned(), compiled.clone());
    });

    Ok(compiled)
}

pub fn expansion(replacement: &str) -> String {
    let mut out = String::with_capacity(replacement.len());
    let mut chars = replacement.chars().peekable();

    while let Some(character) = chars.next() {
        if character != '$' {
            out.push(character);
            continue;
        }

        match chars.peek().copied() {
            Some('$') => {
                chars.next();
                out.push_str("$$");
            }
            Some('&') => {
                chars.next();
                out.push_str("${0}");
            }
            Some(digit) if digit.is_ascii_digit() => {
                let mut group = String::new();

                while group.len() < 2
                    && let Some(next) = chars.peek().copied().filter(char::is_ascii_digit)
                {
                    group.push(next);
                    chars.next();
                }

                out.push_str(&format!("${{{group}}}"));
            }
            Some('<') => {
                chars.next();
                let name: String = chars.by_ref().take_while(|next| *next != '>').collect();
                out.push_str(&format!("${{{name}}}"));
            }
            _ => out.push_str("$$"),
        }
    }

    out
}

pub fn substitute(compiled: &Compiled, text: &str, replacement: &str, expand: bool) -> String {
    let limit = if compiled.global { 0 } else { 1 };

    if expand {
        compiled
            .regex
            .replacen(text, limit, expansion(replacement).as_str())
            .into_owned()
    } else {
        compiled
            .regex
            .replacen(text, limit, NoExpand(replacement))
            .into_owned()
    }
}

fn source_at(lua: &mut Lua, index: c_int) -> Result<String, String> {
    if lua.is_table(index) {
        lua.get_field(index, "source");
        let source = lua.check_text(-1);
        lua.pop(1);
        return source.map_err(|_| "regex: expected a regex made by regex.new".to_owned());
    }

    lua.check_text(index)
}

fn text_at(lua: &Lua, index: c_int) -> Result<String, String> {
    let bytes = lua.check_bytes(index)?;

    if bytes.len() > MAX_TEXT {
        return Err("regex: text exceeds 1 MiB".into());
    }

    Ok(String::from_utf8_lossy(bytes).into_owned())
}

pub fn new(lua: &mut Lua) -> Outcome {
    let source = lua.check_text(1)?;
    cached(&source)?;
    lua.new_table();
    lua.push_str(&source);
    lua.set_field(-2, "source");
    lua.get_field(lua::REGISTRYINDEX, REGISTRY_KEY);
    lua.set_metatable(-2);

    Ok(1)
}

pub fn match_text(lua: &mut Lua) -> Outcome {
    let compiled = cached(&source_at(lua, 1)?)?;
    let text = text_at(lua, 2)?;

    let Some(captures) = compiled.regex.captures(&text) else {
        lua.push_nil();
        return Ok(1);
    };

    lua.new_table();

    for (index, name) in compiled.regex.capture_names().enumerate() {
        let Some(found) = captures.get(index) else {
            continue;
        };

        lua.push_str(found.as_str());

        match name {
            Some(name) => lua.set_field(-2, name),
            None => lua.raw_set_index(-2, index as i64),
        }
    }

    Ok(1)
}

pub fn search(lua: &mut Lua) -> Outcome {
    let compiled = cached(&source_at(lua, 1)?)?;
    let text = text_at(lua, 2)?;

    let offset = if lua.is_none_or_nil(3) {
        1
    } else {
        lua.check_integer(3)?
    };

    let start = usize::try_from(offset.max(1) - 1)
        .unwrap_or(0)
        .min(text.len());
    let found = text
        .is_char_boundary(start)
        .then(|| compiled.regex.find_at(&text, start))
        .flatten();

    let Some(found) = found else {
        lua.push_nil();
        return Ok(1);
    };

    lua.push_integer(found.start() as i64 + 1);
    lua.push_integer(found.end() as i64);

    Ok(2)
}

fn rewrite(lua: &mut Lua, expand: bool) -> Outcome {
    let compiled = cached(&source_at(lua, 1)?)?;
    let text = text_at(lua, 2)?;
    let replacement = text_at(lua, 3)?;
    let rewritten = substitute(&compiled, &text, &replacement, expand);

    if rewritten.len() > MAX_TEXT * 4 {
        return Err("regex: result exceeds 4 MiB".into());
    }

    lua.push_str(&rewritten);

    Ok(1)
}

pub fn replace(lua: &mut Lua) -> Outcome {
    rewrite(lua, false)
}

pub fn substitute_text(lua: &mut Lua) -> Outcome {
    rewrite(lua, true)
}
