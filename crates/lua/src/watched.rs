//! Reads an expression such as `#waiting` again and again without running any of the plugin's code.

use core::ffi::c_int;

use astral_lint::syntax::concrete::{Token, TokenKind, tokens};

use crate::api as lua;
use crate::debugger::{HIDDEN, value_preview};
use crate::handle::{CallFrame, Lua};
use crate::live_values::is_private;

const MOST_UPVALUES: c_int = 200;
const LONGEST_VALUE: usize = 200;
const HOW_TO_WRITE: &str =
    "Write a name and its fields, such as `state.count`, or `#` before it for its length.";

enum Key {
    Text(String),
    Number(i64),
}

struct Path {
    is_length: bool,
    name: String,
    keys: Vec<Key>,
}

/// A variable that a function of the plugin uses.
struct Place {
    universe: usize,
    function: c_int,
    slot: c_int,
}

pub(crate) struct Watched {
    pub(crate) text: String,
    path: Option<Path>,
    place: Option<Place>,
}

fn key(token: &Token, source: &str) -> Option<Key> {
    let text = &source[token.start..token.end];

    match token.kind {
        TokenKind::Number => text.parse().ok().map(Key::Number),
        TokenKind::QuotedString if !text.contains('\\') => {
            Some(Key::Text(text.get(1..text.len() - 1)?.to_owned()))
        }
        _ => None,
    }
}

impl Path {
    fn read(source: &str) -> Option<Self> {
        let source = source.trim();
        let (is_length, source) = source
            .strip_prefix('#')
            .map_or((false, source), |rest| (true, rest));
        let found: Vec<Token> = tokens(source)
            .into_iter()
            .filter(|token| token.start < token.end)
            .collect();
        let text = |token: &Token| &source[token.start..token.end];
        let (first, mut rest) = found.split_first()?;

        if first.kind != TokenKind::Name {
            return None;
        }

        let mut keys = Vec::new();

        while !rest.is_empty() {
            rest = match rest {
                [dot, name, rest @ ..] if text(dot) == "." && name.kind == TokenKind::Name => {
                    keys.push(Key::Text(text(name).to_owned()));
                    rest
                }
                [open, inside, close, rest @ ..] if text(open) == "[" && text(close) == "]" => {
                    keys.push(key(inside, source)?);
                    rest
                }
                _ => return None,
            };
        }

        Some(Self {
            is_length,
            name: text(first).to_owned(),
            keys,
        })
    }

    fn is_private(&self) -> bool {
        is_private(&self.name)
            || self
                .keys
                .iter()
                .any(|key| matches!(key, Key::Text(text) if is_private(text)))
    }
}

impl Watched {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            path: Path::read(text),
            place: None,
        }
    }

    /// Forgets where the variable was, for a plugin that starts again.
    pub(crate) fn forget(&mut self) {
        self.place = None;
    }

    /// Finds the variable among those the running function uses from around it.
    pub(crate) fn look_in(&mut self, lua: &mut Lua, frame: CallFrame) {
        let Some(path) = self.path.as_ref().filter(|_| self.place.is_none()) else {
            return;
        };

        if !lua.push_frame_function(frame) {
            return;
        }

        let function = lua.top();

        for slot in 1..=MOST_UPVALUES {
            let Some(name) = lua.get_upvalue(function, slot) else {
                break;
            };

            lua.pop(1);

            if name == path.name {
                self.place = Some(Place {
                    universe: lua.address(),
                    function: lua.reference_at(function),
                    slot,
                });
                break;
            }
        }

        lua.pop(1);
    }

    /// What the expression is worth now.
    pub(crate) fn value(&self, lua: &mut Lua) -> Result<String, String> {
        let path = self.path.as_ref().ok_or(HOW_TO_WRITE)?;
        let top = lua.top();
        let value = self.read(lua, path);
        lua.set_top(top);

        value
    }

    fn read(&self, lua: &mut Lua, path: &Path) -> Result<String, String> {
        match &self.place {
            Some(place) if place.universe == lua.address() => {
                lua.push_reference(place.function);
                lua.get_upvalue(-1, place.slot);
            }
            _ => {
                lua.raw_get_index(lua::REGISTRYINDEX, lua::GLOBALS);
                lua.push_str(&path.name);
                lua.raw_get(-2);

                if lua.kind(-1) == lua::Type::Nil {
                    return Err(format!("No function that ran uses {} yet.", path.name));
                }
            }
        }

        for key in &path.keys {
            if !lua.is_table(-1) {
                return Err("One of its fields is not a table.".to_owned());
            }

            match key {
                Key::Text(text) => lua.push_str(text),
                Key::Number(number) => lua.push_integer(*number),
            }

            lua.raw_get(-2);
        }

        if path.is_length {
            return match lua.kind(-1) {
                lua::Type::Table | lua::Type::String => Ok(lua.raw_len(-1).to_string()),
                _ => Err("It has no length.".to_owned()),
            };
        }

        if path.is_private() {
            return Ok(HIDDEN.to_owned());
        }

        Ok(value_preview(lua, -1, LONGEST_VALUE, &is_private))
    }
}
