use crate::handle::Lua;
use core::ffi::c_int;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use regex::{Captures, Match, Regex, RegexBuilder};

use crate::api as lua;
use crate::host::api::Outcome;

pub const REGISTRY_KEY: &str = "astral.regex";
const MAX_PATTERN: usize = 2048;
const MAX_TEXT: usize = 1 << 20;
const MAX_CACHED: usize = 128;
const NEST_LIMIT: u32 = 64;
const MAX_PROGRAM_BYTES: usize = 1 << 20;
const MAX_RESULT: usize = MAX_TEXT * 4;
const BYTES_PER_STEP: usize = 8;
const PATTERN_BYTES_PER_WEIGHT: usize = 32;
const MATCH_STEPS: usize = 32;

pub struct Compiled {
    regex: Regex,
    global: bool,
}

/// Values by name, of which the one unused for longest leaves when another needs its place.
pub struct Recent<T> {
    entries: HashMap<String, (T, u64)>,
    uses: u64,
    most: usize,
}

impl<T: Clone> Recent<T> {
    pub fn holding(most: usize) -> Self {
        Self {
            entries: HashMap::new(),
            uses: 0,
            most,
        }
    }

    pub fn get(&mut self, name: &str) -> Option<T> {
        self.uses += 1;
        let (value, used) = self.entries.get_mut(name)?;
        *used = self.uses;

        Some(value.clone())
    }

    pub fn insert(&mut self, name: &str, value: T) {
        if self.entries.len() >= self.most
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(name, _)| name.clone())
        {
            self.entries.remove(&oldest);
        }

        self.uses += 1;
        self.entries.insert(name.to_owned(), (value, self.uses));
    }
}

thread_local! {
    static CACHE: RefCell<Recent<Rc<Compiled>>> = RefCell::new(Recent::holding(MAX_CACHED));
}

pub fn compile(source: &str) -> Result<Compiled, String> {
    if source.len() > MAX_PATTERN {
        return Err(format!("regex: pattern exceeds {MAX_PATTERN} bytes"));
    }

    let (body, flags) = astral_lint::regex_source::split(source);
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

pub enum CaptureKey<'a> {
    Name(&'a str),
    Index(i64),
}

impl Compiled {
    pub fn captures<'a>(&'a self, text: &str) -> Option<Vec<(CaptureKey<'a>, String)>> {
        let captures = self.regex.captures(text)?;

        Some(
            self.regex
                .capture_names()
                .enumerate()
                .filter_map(|(index, name)| {
                    let found = captures.get(index)?;
                    let key = name.map_or(CaptureKey::Index(index as i64), CaptureKey::Name);
                    Some((key, found.as_str().to_owned()))
                })
                .collect(),
        )
    }

    pub fn search(&self, text: &str, offset: i64) -> Option<(i64, i64)> {
        let start = usize::try_from(offset.max(1) - 1)
            .unwrap_or(0)
            .min(text.len());
        let found = text
            .is_char_boundary(start)
            .then(|| self.regex.find_at(text, start))
            .flatten()?;

        Some((found.start() as i64 + 1, found.end() as i64))
    }
}

pub fn check_text(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_TEXT {
        return Err("regex: text exceeds 1 MiB".into());
    }

    Ok(String::from_utf8_lossy(bytes).into_owned())
}

pub fn rewritten(
    compiled: &Compiled,
    text: &str,
    replacement: &str,
    expand: bool,
) -> Result<String, String> {
    rewrite_matches(compiled, text, replacement, expand, |_| Ok(()))
}

pub fn cached(source: &str) -> Result<Rc<Compiled>, String> {
    if let Some(found) = CACHE.with(|cache| cache.borrow_mut().get(source)) {
        return Ok(found);
    }

    let compiled = Rc::new(compile(source)?);
    CACHE.with(|cache| cache.borrow_mut().insert(source, compiled.clone()));

    Ok(compiled)
}

enum Piece {
    Text(String),
    Numbered(usize),
    Named(String),
}

impl Piece {
    fn text<'a>(&'a self, captures: &Captures<'a>) -> &'a str {
        let found = match self {
            Piece::Text(text) => return text,
            Piece::Numbered(index) => captures.get(*index),
            Piece::Named(name) => captures.name(name),
        };

        found.map_or("", |found| found.as_str())
    }
}

/// Splits a replacement at `$&`, `$1`, `$<name>` and `$$`.
fn pieces(replacement: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut chars = replacement.chars().peekable();

    while let Some(character) = chars.next() {
        if character != '$' {
            plain.push(character);
            continue;
        }

        let piece = match chars.peek().copied() {
            Some('&') => {
                chars.next();
                Piece::Numbered(0)
            }
            Some(digit) if digit.is_ascii_digit() => {
                let mut group = String::new();

                while group.len() < 2
                    && let Some(next) = chars.peek().copied().filter(char::is_ascii_digit)
                {
                    group.push(next);
                    chars.next();
                }

                Piece::Numbered(group.parse().unwrap_or(usize::MAX))
            }
            Some('<') => {
                chars.next();
                let name: String = chars.by_ref().take_while(|next| *next != '>').collect();
                name.parse().map_or(Piece::Named(name), Piece::Numbered)
            }
            next => {
                if next == Some('$') {
                    chars.next();
                }

                plain.push('$');
                continue;
            }
        };

        pieces.push(Piece::Text(core::mem::take(&mut plain)));
        pieces.push(piece);
    }

    pieces.push(Piece::Text(plain));
    pieces
}

/// Builds the rewritten text, checking its length before anything is added.
struct Rewriter<'a, Charge> {
    text: &'a str,
    copied: usize,
    out: String,
    charge: Charge,
}

impl<Charge: FnMut(usize) -> Result<(), String>> Rewriter<'_, Charge> {
    fn add<'b>(
        &mut self,
        whole: Match,
        parts: impl Iterator<Item = &'b str> + Clone,
    ) -> Result<(), String> {
        let between = &self.text[self.copied..whole.start()];
        let length = between.len() + parts.clone().map(str::len).sum::<usize>();
        self.check(length)?;
        (self.charge)(MATCH_STEPS + parts.clone().count() + length / BYTES_PER_STEP)?;
        self.out.push_str(between);
        self.out.extend(parts);
        self.copied = whole.end();
        Ok(())
    }

    fn check(&self, added: usize) -> Result<(), String> {
        if self.out.len() + added > MAX_RESULT {
            return Err("regex: result exceeds 4 MiB".into());
        }

        Ok(())
    }

    fn finish(mut self) -> Result<String, String> {
        let rest = &self.text[self.copied..];
        self.check(rest.len())?;
        self.out.push_str(rest);
        Ok(self.out)
    }
}

fn rewrite_matches(
    compiled: &Compiled,
    text: &str,
    replacement: &str,
    expand: bool,
    charge: impl FnMut(usize) -> Result<(), String>,
) -> Result<String, String> {
    let limit = if compiled.global { usize::MAX } else { 1 };

    let mut rewriter = Rewriter {
        text,
        copied: 0,
        out: String::new(),
        charge,
    };

    if expand {
        let pieces = pieces(replacement);

        for captures in compiled.regex.captures_iter(text).take(limit) {
            let parts = pieces.iter().map(|piece| piece.text(&captures));
            rewriter.add(captures.get_match(), parts)?;
        }
    } else {
        for found in compiled.regex.find_iter(text).take(limit) {
            rewriter.add(found, core::iter::once(replacement))?;
        }
    }

    rewriter.finish()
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
    check_text(lua.check_bytes(index)?)
}

/// The text to search, paid for by its length and how long the pattern is.
fn searched_text(lua: &mut Lua, compiled: &Compiled) -> Result<String, String> {
    let length = lua.check_bytes(2)?.len();
    let weight = 1 + compiled.regex.as_str().len() / PATTERN_BYTES_PER_WEIGHT;
    lua.charge(length.saturating_mul(weight) / BYTES_PER_STEP)?;

    text_at(lua, 2)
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
    let text = searched_text(lua, &compiled)?;

    let Some(captures) = compiled.captures(&text) else {
        lua.push_nil();
        return Ok(1);
    };

    lua.new_table();

    for (key, found) in captures {
        lua.push_str(&found);

        match key {
            CaptureKey::Name(name) => lua.set_field(-2, name),
            CaptureKey::Index(index) => lua.raw_set_index(-2, index),
        }
    }

    Ok(1)
}

pub fn search(lua: &mut Lua) -> Outcome {
    let compiled = cached(&source_at(lua, 1)?)?;
    let text = searched_text(lua, &compiled)?;

    let offset = if lua.is_none_or_nil(3) {
        1
    } else {
        lua.check_integer(3)?
    };

    let Some((start, end)) = compiled.search(&text, offset) else {
        lua.push_nil();
        return Ok(1);
    };

    lua.push_integer(start);
    lua.push_integer(end);

    Ok(2)
}

fn rewrite(lua: &mut Lua, expand: bool) -> Outcome {
    let compiled = cached(&source_at(lua, 1)?)?;
    let text = searched_text(lua, &compiled)?;
    let replacement = text_at(lua, 3)?;
    let rewritten = rewrite_matches(&compiled, &text, &replacement, expand, |steps| {
        lua.charge(steps)
    })?;

    lua.push_str(&rewritten);

    Ok(1)
}

pub fn replace(lua: &mut Lua) -> Outcome {
    rewrite(lua, false)
}

pub fn substitute_text(lua: &mut Lua) -> Outcome {
    rewrite(lua, true)
}
