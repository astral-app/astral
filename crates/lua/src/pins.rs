//! Keeps one real call of a plugin's function, so the studio can make it again after every edit.

use core::ffi::c_int;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_lint::syntax::concrete::{Node, parse};
use serde::{Deserialize, Serialize};

use crate::api::{self as lua, FrameInfo, Outcome};
use crate::debugger::{HIDDEN, chunk_of};
use crate::handle::{CallFrame, Lua};
use crate::live_values::is_private;
use crate::origins::Insertion;

/// The global a followed plugin keeps the pinned function in.
pub const PINNED: &str = "__astral_pinned_function";

const KEEP: &str = "__astral_pin";
const DEEPEST: usize = 12;
const LONGEST: usize = 64 * 1024;
const LONGEST_STATE: usize = 4 * 1024;
const MOST_UPVALUES: c_int = 200;
const DEEPEST_STATE: usize = 4;

const RESERVED: &[&str] = &[
    "and", "break", "case", "class", "continue", "default", "do", "else", "elseif", "end", "enum",
    "false", "for", "function", "goto", "if", "in", "local", "new", "nil", "not", "or", "repeat",
    "return", "switch", "then", "true", "until", "while",
];

/// A function of a source file that has a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Function {
    pub name: String,
    /// Which of the file's functions of this name it is, from 0.
    pub which: usize,
    pub line: usize,
    pub parameters: Vec<String>,
    /// Whether it also takes any number of further arguments.
    pub takes_more: bool,
}

/// A function, found again after an edit by its name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Target {
    /// The plugin's id for its main.lua, and `id/lib.name` for a module.
    pub chunk: String,
    pub name: String,
    pub which: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Argument {
    pub name: String,
    /// The value as Lua code.
    pub code: String,
    /// The same without anything private.
    pub shared: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub arguments: Vec<Argument>,
    /// The values the function can read besides its arguments, by name.
    pub state: BTreeMap<String, String>,
}

struct Waiting {
    chunk: String,
    line: c_int,
    parameters: Vec<String>,
    caught: Option<Result<Call, String>>,
}

static WAITING: AtomicBool = AtomicBool::new(false);
static WAIT: Mutex<Option<Waiting>> = Mutex::new(None);
static TARGET: Mutex<Option<Target>> = Mutex::new(None);

fn held<T>(lock: &'static Mutex<T>) -> MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Found<'t> {
    function: Function,
    node: Node<'t>,
}

fn is_function(node: &Node) -> bool {
    matches!(node.kind(), "function_definition" | "lambda_expression")
}

fn text<'a>(source: &'a str, node: &Node) -> &'a str {
    &source[node.start_byte()..node.end_byte()]
}

fn parameters(source: &str, node: &Node) -> Vec<String> {
    let Some(list) = node.child_by_field_name("parameters") else {
        return Vec::new();
    };

    let named = if list.kind() == "lambda_parameters" {
        list.children_by_field_name("name")
    } else {
        list.named_children()
    };

    named
        .into_iter()
        .filter(|parameter| parameter.kind() != "vararg_expression")
        .map(|parameter| {
            let name = parameter.child_by_field_name("name").unwrap_or(parameter);

            text(source, &name).to_owned()
        })
        .collect()
}

fn takes_more(node: &Node) -> bool {
    node.child_by_field_name("parameters").is_some_and(|list| {
        list.named_children()
            .iter()
            .any(|parameter| parameter.kind() == "vararg_expression")
    })
}

fn add<'t>(source: &str, name: Node, node: Node<'t>, found: &mut Vec<Found<'t>>) {
    let name = text(source, &name).to_owned();
    let which = found
        .iter()
        .filter(|found| found.function.name == name)
        .count();
    found.push(Found {
        function: Function {
            which,
            line: source[..node.start_byte()].matches('\n').count() + 1,
            parameters: parameters(source, &node),
            takes_more: takes_more(&node),
            name,
        },
        node,
    });
}

fn collect<'t>(source: &str, node: Node<'t>, found: &mut Vec<Found<'t>>) {
    match node.kind() {
        "function_declaration" => {
            if let Some(name) = node
                .child_by_field_name("name")
                .filter(|name| name.kind() != "method_index_expression")
            {
                add(source, name, node, found);
            }
        }
        "assignment_statement" => {
            if let [left, right] = node.named_children().as_slice() {
                let values = right.named_children();

                for (name, value) in left.named_children().into_iter().zip(values) {
                    if is_function(&value) {
                        add(source, name, value, found);
                    }
                }
            }
        }
        "field" => {
            if let (Some(name), Some(value)) = (
                node.child_by_field_name("name"),
                node.child_by_field_name("value").filter(is_function),
            ) {
                add(source, name, value, found);
            }
        }
        _ => {}
    }

    for child in node.children() {
        collect(source, child, found);
    }
}

/// The named functions of a source file, in the order they are written.
pub fn functions(source: &str) -> Vec<Function> {
    let tree = parse(source);
    let mut found = Vec::new();
    collect(source, tree.root_node(), &mut found);

    found.into_iter().map(|found| found.function).collect()
}

/// The first and last line of every named function of a source file.
pub fn function_lines(source: &str) -> Vec<(String, usize, usize)> {
    let tree = parse(source);
    let mut found = Vec::new();
    collect(source, tree.root_node(), &mut found);

    found
        .into_iter()
        .map(|found| {
            let length = text(source, &found.node).matches('\n').count();
            let line = found.function.line;

            (found.function.name, line, line + length)
        })
        .collect()
}

/// Copies the arguments of the next call of the function written at `line`.
pub fn wait_for(chunk: String, line: usize, parameters: Vec<String>) {
    *held(&WAIT) = Some(Waiting {
        chunk,
        line: c_int::try_from(line).unwrap_or(c_int::MAX),
        parameters,
        caught: None,
    });
    WAITING.store(true, Ordering::Relaxed);
}

/// The call that was waited for, or why it can't be made again.
pub fn caught() -> Option<Result<Call, String>> {
    held(&WAIT).as_ref()?.caught.clone()
}

pub fn stop_waiting() {
    WAITING.store(false, Ordering::Relaxed);
    *held(&WAIT) = None;
}

pub fn waiting() -> bool {
    WAITING.load(Ordering::Relaxed)
}

fn quoted(bytes: &[u8]) -> String {
    let mut text = String::from("\"");

    for chunk in bytes.utf8_chunks() {
        for character in chunk.valid().chars() {
            match character {
                '"' => text.push_str("\\\""),
                '\\' => text.push_str("\\\\"),
                '\n' => text.push_str("\\n"),
                control if control.is_ascii_control() => {
                    let _ = write!(text, "\\{:03}", u32::from(control));
                }
                other => text.push(other),
            }
        }

        for byte in chunk.invalid() {
            let _ = write!(text, "\\{byte:03}");
        }
    }

    text.push('"');

    text
}

fn number(lua: &Lua, index: c_int) -> String {
    if lua.is_integer(index) {
        return match lua.to_integer(index) {
            i64::MIN => "math.mininteger".to_owned(),
            integer => integer.to_string(),
        };
    }

    let number = lua.to_number(index);

    if number.is_nan() {
        "(0/0)".to_owned()
    } else if number == f64::INFINITY {
        "(1/0)".to_owned()
    } else if number == f64::NEG_INFINITY {
        "(-1/0)".to_owned()
    } else {
        format!("{number:?}")
    }
}

fn is_name(text: &str) -> bool {
    let is_part = |(at, byte): (usize, u8)| {
        byte == b'_' || byte.is_ascii_alphabetic() || (at > 0 && byte.is_ascii_digit())
    };

    !text.is_empty() && text.bytes().enumerate().all(is_part) && !RESERVED.contains(&text)
}

#[derive(Clone, Copy)]
struct Writing {
    hides: bool,
    longest: usize,
}

impl Writing {
    fn value(self, lua: &mut Lua, index: c_int, depth: usize) -> Result<String, String> {
        match lua.kind(index) {
            lua::Type::Nil | lua::Type::None => Ok("nil".to_owned()),
            lua::Type::Boolean => Ok(lua.to_bool(index).to_string()),
            lua::Type::Number => Ok(number(lua, index)),
            lua::Type::String => {
                let text = lua.bytes(index).unwrap_or_default();

                if text.len() > self.longest {
                    Err("a text that is too long".to_owned())
                } else {
                    Ok(quoted(text))
                }
            }
            lua::Type::Table => self.table(lua, index, depth),
            lua::Type::Function => Err("a function".to_owned()),
            _ => Err("an element or another value of astral".to_owned()),
        }
    }

    fn entry(self, lua: &mut Lua, depth: usize) -> Result<String, String> {
        let name = lua.is_string(-2).then(|| lua.text(-2)).flatten();

        let value = if self.hides && name.as_deref().is_some_and(is_private) {
            quoted(HIDDEN.as_bytes())
        } else {
            self.value(lua, -1, depth)?
        };

        match name {
            Some(name) if is_name(&name) => Ok(format!("{name} = {value}")),
            _ => Ok(format!("[{}] = {value}", self.value(lua, -2, 0)?)),
        }
    }

    fn table(self, lua: &mut Lua, index: c_int, depth: usize) -> Result<String, String> {
        let depth = depth
            .checked_sub(1)
            .ok_or_else(|| "a table that is too deep".to_owned())?;
        let index = lua.absolute(index);
        let count = lua.raw_len(index);
        let mut parts = Vec::new();
        let mut length = 0;

        for position in 1..=count {
            lua.raw_get_index(index, i64::try_from(position).unwrap_or(i64::MAX));
            let part = self.value(lua, -1, depth);
            lua.pop(1);
            length += self.fits(length, &part)?;
            parts.push(part?);
        }

        lua.push_nil();

        while lua.next(index) {
            let is_listed = lua.is_integer(-2)
                && u64::try_from(lua.to_integer(-2)).is_ok_and(|key| (1..=count).contains(&key));

            if !is_listed {
                let part = self.entry(lua, depth);
                length += self.fits(length, &part)?;
                parts.push(part?);
            }

            lua.pop(1);
        }

        Ok(if parts.is_empty() {
            "{}".to_owned()
        } else {
            format!("{{ {} }}", parts.join(", "))
        })
    }

    fn fits(self, so_far: usize, part: &Result<String, String>) -> Result<usize, String> {
        let length = part.as_ref().map_err(Clone::clone)?.len();

        if so_far + length > self.longest {
            Err("a value that is too large".to_owned())
        } else {
            Ok(length)
        }
    }
}

fn written(lua: &mut Lua, index: c_int, hides: bool, longest: usize) -> Result<String, String> {
    let top = lua.top();
    let index = lua.absolute(index);
    let text = Writing { hides, longest }.value(lua, index, DEEPEST);
    lua.set_top(top);

    text
}

/// A value as Lua code, or what in it is not plain data.
pub fn code_of(lua: &mut Lua, index: c_int) -> Result<String, String> {
    written(lua, index, false, LONGEST)
}

fn read_state(lua: &mut Lua, function: c_int, depth: usize, state: &mut BTreeMap<String, String>) {
    let function = lua.absolute(function);

    for slot in 1..=MOST_UPVALUES {
        let Some(name) = lua.get_upvalue(function, slot) else {
            break;
        };

        if lua.is_function(-1) {
            if depth > 0 {
                read_state(lua, -1, depth - 1, state);
            }
        } else if name != "_ENV"
            && let Ok(code) = written(lua, -1, true, LONGEST_STATE)
        {
            let shown = if is_private(&name) {
                HIDDEN.to_owned()
            } else {
                code
            };

            state.insert(name, shown);
        }

        lua.pop(1);
    }
}

fn argument(lua: &mut Lua, name: &str) -> Result<Argument, String> {
    let problem = |what: String| format!("{name} holds {what}, which can't be pinned");

    Ok(Argument {
        name: name.to_owned(),
        code: code_of(lua, -1).map_err(problem)?,
        shared: if is_private(name) {
            quoted(HIDDEN.as_bytes())
        } else {
            written(lua, -1, true, LONGEST).map_err(problem)?
        },
    })
}

fn takes(lua: &mut Lua, frame: CallFrame, parameters: &[String]) -> bool {
    let top = lua.top();
    let is_same = (1..).zip(parameters).all(|(slot, name)| {
        lua.get_local(frame, slot)
            .is_some_and(|found| found == *name || !is_name(name))
    });
    lua.set_top(top);

    is_same
}

fn copied(lua: &mut Lua, frame: CallFrame, parameters: &[String]) -> Result<Call, String> {
    let mut call = Call::default();

    for (slot, name) in (1..).zip(parameters) {
        if lua.get_local(frame, slot).is_none() {
            break;
        }

        call.arguments.push(argument(lua, name)?);
        lua.pop(1);
    }

    if lua.push_frame_function(frame) {
        read_state(lua, -1, DEEPEST_STATE, &mut call.state);
        lua.pop(1);
    }

    Ok(call)
}

pub(crate) fn on_line(lua: &mut Lua, frame: CallFrame, info: &FrameInfo) {
    let mut guard = held(&WAIT);

    let Some(waiting) = guard.as_mut().filter(|waiting| {
        waiting.line == info.line_defined
            && chunk_of(&info.source).as_deref() == Some(waiting.chunk.as_str())
    }) else {
        return;
    };

    if !takes(lua, frame, &waiting.parameters) {
        return;
    }

    let top = lua.top();
    waiting.caught = Some(copied(lua, frame, &waiting.parameters));
    lua.set_top(top);
    WAITING.store(false, Ordering::Relaxed);
}

/// Keeps this function of every plugin loaded from now on under [`PINNED`].
pub fn keep(target: Option<Target>) {
    *held(&TARGET) = target;
}

pub fn keeping() -> bool {
    held(&TARGET).is_some()
}

/// Where `source` must hand over the pinned function.
pub(crate) fn insertions(chunk: &str, source: &str) -> Vec<Insertion> {
    let guard = held(&TARGET);

    let Some(target) = guard.as_ref().filter(|target| target.chunk == chunk) else {
        return Vec::new();
    };

    let tree = parse(source);
    let mut found = Vec::new();
    collect(source, tree.root_node(), &mut found);

    let Some(Found { node, .. }) = found
        .into_iter()
        .find(|found| found.function.name == target.name && found.function.which == target.which)
    else {
        return Vec::new();
    };

    let insertion = |at: usize, text: String| Insertion { at, text };

    if is_function(&node) {
        vec![
            insertion(node.start_byte(), format!("{KEEP}(")),
            insertion(node.end_byte(), ")".to_owned()),
        ]
    } else {
        vec![insertion(
            node.end_byte(),
            format!(" {KEEP}({});", target.name),
        )]
    }
}

fn hand_over(lua: &mut Lua) -> Outcome {
    lua.set_top(1);
    lua.push_value(1);
    lua.set_global(PINNED);

    Ok(1)
}

pub(crate) fn install(lua: &mut Lua) {
    lua.push_function(hand_over);
    lua.set_global(KEEP);
}

/// A value a pinned call gave back, as Lua code, or why it can't be written down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Returned {
    pub code: Option<String>,
    pub problem: Option<String>,
    /// Whether something private is in it.
    pub is_private: bool,
}

/// The value at `index`, for [`Returned`].
pub(crate) fn returned(lua: &mut Lua, index: c_int) -> Returned {
    let shared = written(lua, index, true, LONGEST);

    match code_of(lua, index) {
        Ok(code) => Returned {
            is_private: shared.as_ref() != Ok(&code),
            code: Some(code),
            problem: None,
        },
        Err(problem) => Returned {
            code: None,
            problem: Some(problem),
            is_private: false,
        },
    }
}

/// What the kept function can read besides its arguments, or nothing when the plugin has not made it.
pub fn state_now(lua: &mut Lua) -> Option<BTreeMap<String, String>> {
    let top = lua.top();
    lua.get_global(PINNED);
    let mut state = BTreeMap::new();
    let is_kept = lua.is_function(-1);

    if is_kept {
        read_state(lua, -1, DEEPEST_STATE, &mut state);
    }

    lua.set_top(top);

    is_kept.then_some(state)
}
