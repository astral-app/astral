use crate::text::Str;
use crate::value::Kind;
use std::cell::RefCell;
use std::rc::Rc;

use crate::value::{FALLBACK, TableRef, Value, number_text, parse_number};
use crate::vm::{Error, Status, Vm, display};

pub fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or_default()
}

pub fn bad_argument(index: usize, function: &str, message: &str) -> Error {
    Error::message(format!(
        "bad argument #{} to '{function}' ({message})",
        index + 1
    ))
}

pub fn expected(arguments: &[Value], index: usize, function: &str, wanted: &str) -> Error {
    let got = match arguments.get(index) {
        None => "no value",
        Some(value) => value.type_name(),
    };

    bad_argument(index, function, &format!("{wanted} expected, got {got}"))
}

pub fn check_table(arguments: &[Value], index: usize, function: &str) -> Result<TableRef, Error> {
    match arguments.get(index).map(Value::kind) {
        Some(Kind::Table(table)) => Ok(table.clone()),
        _ => Err(expected(arguments, index, function, "table")),
    }
}

pub fn check_function(arguments: &[Value], index: usize, function: &str) -> Result<Value, Error> {
    match arguments.get(index).map(Value::kind) {
        Some(Kind::Lua(_) | Kind::Native(_)) => Ok(argument(arguments, index)),
        _ => Err(expected(arguments, index, function, "function")),
    }
}

pub fn check_integer(arguments: &[Value], index: usize, function: &str) -> Result<i64, Error> {
    match arguments.get(index).map(Value::kind) {
        Some(Kind::Int(int)) => Ok(int),
        Some(value @ (Kind::Float(_) | Kind::Str(_))) => match value.to_integer() {
            Some(int) => Ok(int),
            None if value.to_number().is_some() => Err(bad_argument(
                index,
                function,
                "number has no integer representation",
            )),
            None => Err(expected(arguments, index, function, "number")),
        },
        _ => Err(expected(arguments, index, function, "number")),
    }
}

/// A count or position from a program: nothing below zero, and as much as fits above.
pub(crate) fn clamped_size(value: i64) -> usize {
    usize::try_from(value.max(0)).unwrap_or(usize::MAX)
}

pub fn optional_integer(
    arguments: &[Value],
    index: usize,
    function: &str,
    default: i64,
) -> Result<i64, Error> {
    match arguments.get(index) {
        None => Ok(default),
        Some(value) if value.is_nil() => Ok(default),
        _ => check_integer(arguments, index, function),
    }
}

pub fn check_number(arguments: &[Value], index: usize, function: &str) -> Result<Value, Error> {
    match arguments.get(index).and_then(Value::to_number) {
        Some(number) => Ok(number),
        None => Err(expected(arguments, index, function, "number")),
    }
}

pub fn check_bytes(arguments: &[Value], index: usize, function: &str) -> Result<Str, Error> {
    match arguments.get(index).and_then(Value::as_bytes) {
        Some(bytes) => Ok(bytes),
        None => Err(expected(arguments, index, function, "string")),
    }
}

fn first(results: Vec<Value>) -> Value {
    results.into_iter().next().unwrap_or_default()
}

fn print(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let mut line = Vec::new();

    for (index, value) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(b'\t');
        }

        match vm.tostring(value)?.kind() {
            Kind::Str(text) => line.extend_from_slice(&text),
            other => line.extend_from_slice(display(&other.to_value()).as_bytes()),
        }
    }

    line.push(b'\n');
    (vm.output)(&line);
    Ok(Vec::new())
}

const COMPILE_STEPS_PER_BYTE: usize = 4;

fn tonumber(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let value = argument(&arguments, 0);

    if arguments.get(1).is_none_or(Value::is_nil) {
        if arguments.is_empty() {
            return Err(bad_argument(0, "tonumber", "value expected"));
        }

        return Ok(vec![match value.kind() {
            Kind::Int(_) | Kind::Float(_) => value.clone(),
            Kind::Str(text) => {
                vm.charge_bytes(text.len())?;
                parse_number(&text).unwrap_or_default()
            }
            _ => Value::Nil,
        }]);
    }

    let base = check_integer(&arguments, 1, "tonumber")?;

    if !(2..=36).contains(&base) {
        return Err(bad_argument(1, "tonumber", "base out of range"));
    }

    let Kind::Str(text) = value.kind() else {
        return Err(expected(&arguments, 0, "tonumber", "string"));
    };

    vm.charge_bytes(text.len())?;
    let text = String::from_utf8_lossy(&text);
    let text = text.trim();

    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };

    if digits.is_empty() {
        return Ok(vec![Value::Nil]);
    }

    let mut result: i64 = 0;

    for character in digits.chars() {
        let Some(digit) = character
            .to_digit(36)
            .filter(|digit| i64::from(*digit) < base)
        else {
            return Ok(vec![Value::Nil]);
        };

        result = result.wrapping_mul(base).wrapping_add(i64::from(digit));
    }

    Ok(vec![Value::Int(if negative {
        result.wrapping_neg()
    } else {
        result
    })])
}

fn tostring(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    if arguments.is_empty() {
        return Err(bad_argument(0, "tostring", "value expected"));
    }

    Ok(vec![vm.tostring(&arguments[0])?])
}

fn tostring_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let text = match (vm.quick_argument(base, count, 0))
        .as_ref()
        .map(|value| value.kind())
    {
        Some(Kind::Str(_)) => return Ok(1),
        Some(value @ (Kind::Int(_) | Kind::Float(_))) => {
            Value::str(&number_text(&value.to_value()))
        }
        _ => return Ok(FALLBACK),
    };

    vm.quick_put(base, text)?;
    Ok(1)
}

fn next_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let Some(Kind::Table(table)) = (vm.quick_argument(base, count, 0))
        .as_ref()
        .map(|value| value.kind())
    else {
        return Ok(FALLBACK);
    };

    let key = vm
        .quick_argument(base, count, 1)
        .cloned()
        .unwrap_or_default();

    let Ok(entry) = table.borrow().next(&key) else {
        return Ok(FALLBACK);
    };

    match entry {
        Some((key, value)) => {
            vm.quick_put(base, key)?;
            vm.quick_put(base + 1, value)?;
            Ok(2)
        }
        None => {
            vm.quick_put(base, Value::Nil)?;
            Ok(1)
        }
    }
}

fn ipairs_step_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let (Some(Kind::Table(table)), Some(Kind::Int(index))) = (
        (vm.quick_argument(base, count, 0))
            .as_ref()
            .map(|value| value.kind()),
        (vm.quick_argument(base, count, 1))
            .as_ref()
            .map(|value| value.kind()),
    ) else {
        return Ok(FALLBACK);
    };

    let index = index.wrapping_add(1);
    let table = table.borrow();

    if table.meta.is_some() {
        return Ok(FALLBACK);
    }

    let value = table.get_int(index);
    drop(table);

    if value.is_nil() {
        vm.quick_put(base, Value::Nil)?;
        return Ok(1);
    }

    vm.quick_put(base, Value::Int(index))?;
    vm.quick_put(base + 1, value)?;
    Ok(2)
}

fn kind(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    match arguments.first() {
        Some(value) => Ok(vec![Value::str(value.type_name())]),
        None => Err(bad_argument(0, "type", "value expected")),
    }
}

const TYPE_NAMES: [&str; 8] = [
    "nil", "boolean", "number", "string", "table", "function", "userdata", "thread",
];

fn type_function(vm: &mut Vm) -> Value {
    let names = TYPE_NAMES.map(|name| vm.interned(name));

    Value::native_answering("type", kind, move |arguments| {
        let place = match arguments.first()?.kind() {
            Kind::Nil => 0,
            Kind::Bool(_) => 1,
            Kind::Int(_) | Kind::Float(_) => 2,
            Kind::Str(_) => 3,
            Kind::Table(_) => 4,
            Kind::Lua(_) | Kind::Native(_) => 5,
            Kind::Thread(_) => 7,
            Kind::Userdata(_) | Kind::LightUserdata(_) => 6,
        };

        Some(names[place].clone())
    })
}

fn tonumber_answer(arguments: &[Value]) -> Option<Value> {
    let [value] = arguments else { return None };

    matches!(value.kind(), Kind::Int(_) | Kind::Float(_)).then(|| value.clone())
}

fn rawget_answer(arguments: &[Value]) -> Option<Value> {
    let [table, key] = arguments else { return None };

    let Kind::Table(table) = table.kind() else {
        return None;
    };

    Some(table.borrow().get(key))
}

fn rawlen_answer(arguments: &[Value]) -> Option<Value> {
    match arguments.first()?.kind() {
        Kind::Table(table) => Some(Value::Int(table.borrow().length())),
        Kind::Str(text) => Some(Value::Int(text.len() as i64)),
        _ => None,
    }
}

fn select_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let answer = match vm.quick_argument(base, count, 0).map(Value::kind) {
        Some(Kind::Str(text)) if &**text == b"#" => Value::Int(count as i64 - 1),
        Some(Kind::Int(index)) if index > 0 => {
            vm.skipped = clamped_size(index).min(count);
            return Ok(count - vm.skipped);
        }
        _ => return Ok(FALLBACK),
    };

    vm.quick_put(base, answer)?;
    Ok(1)
}

fn next(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let table = check_table(&arguments, 0, "next")?;
    let entry = table
        .borrow()
        .next(&argument(&arguments, 1))
        .map_err(Error::message)?;
    Ok(match entry {
        Some((key, value)) => vec![key, value],
        None => vec![Value::Nil],
    })
}

fn pairs(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let value = argument(&arguments, 0);

    if let Some(meta) = vm.metatable(&value) {
        let custom = meta.borrow().get_str("__pairs");

        if !custom.is_nil() {
            let mut results = vm.call(custom, vec![value])?;
            results.resize(4, Value::Nil);
            return Ok(results);
        }
    }

    if arguments.is_empty() {
        return Err(expected(&arguments, 0, "pairs", "table"));
    }

    Ok(vec![vm.global("next"), value, Value::Nil])
}

fn ipairs_step(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let index = match (argument(&arguments, 1)).kind() {
        Kind::Int(index) => index.wrapping_add(1),
        _ => 1,
    };

    let value = vm.index(&argument(&arguments, 0), &Value::Int(index))?;
    Ok(if value.is_nil() {
        vec![Value::Nil]
    } else {
        vec![Value::Int(index), value]
    })
}

fn select(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let count = arguments.len() as i64 - 1;

    if let Some(Kind::Str(text)) = arguments.first().as_ref().map(|value| value.kind())
        && &**text == b"#"
    {
        return Ok(vec![Value::Int(count)]);
    }

    let index = check_integer(&arguments, 0, "select")?;

    let start = if index < 0 {
        if -index > count {
            return Err(bad_argument(0, "select", "index out of range"));
        }

        count + index + 1
    } else if index == 0 {
        return Err(bad_argument(0, "select", "index out of range"));
    } else {
        index
    };

    Ok(arguments.into_iter().skip(clamped_size(start)).collect())
}

fn error(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let value = argument(&arguments, 0);

    if value.is_nil() {
        return Err(Error::Runtime(Value::str("<no error object>")));
    }

    let level = match arguments.get(1) {
        None => 1,
        Some(value) if value.is_nil() => 1,
        _ => check_integer(&arguments, 1, "error")?,
    };

    if let Kind::Str(text) = value.kind()
        && level > 0
        && !(vm.called_from_native && level == 1)
        && let Some(position) = vm.where_at(clamped_size(level))
    {
        let mut located = position.into_bytes();
        located.push(b' ');
        located.extend_from_slice(&text);
        return Err(Error::Runtime(Value::Str(Str::from(located))));
    }

    Err(Error::Runtime(value))
}

fn assert(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    match arguments.first() {
        None => Err(bad_argument(0, "assert", "value expected")),
        Some(value) if value.truthy() => Ok(arguments),
        Some(_) => match arguments.get(1).map(Value::kind) {
            None | Some(Kind::Nil) => Err(Error::message("assertion failed!")),
            Some(Kind::Str(message)) => Err(Error::message(
                String::from_utf8_lossy(&message).into_owned(),
            )),
            Some(message) => Err(Error::Runtime(message.to_value())),
        },
    }
}

fn pcall(vm: &mut Vm, mut arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    if arguments.is_empty() {
        return Err(bad_argument(0, "pcall", "value expected"));
    }

    let function = arguments.remove(0);
    Ok(match vm.call(function, arguments) {
        Ok(mut results) => {
            results.insert(0, Value::Bool(true));
            results
        }
        Err(error) => vec![Value::Bool(false), error.value()],
    })
}

fn xpcall(vm: &mut Vm, mut arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    if arguments.len() < 2 {
        return Err(bad_argument(1, "xpcall", "value expected"));
    }

    let function = arguments.remove(0);
    let handler = arguments.remove(0);
    Ok(match vm.call(function, arguments) {
        Ok(mut results) => {
            results.insert(0, Value::Bool(true));
            results
        }
        Err(error) => {
            let handled = vm
                .call(handler, vec![error.value()])
                .map(first)
                .unwrap_or_else(|nested| nested.value());
            vec![Value::Bool(false), handled]
        }
    })
}

fn setmetatable(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let table = check_table(&arguments, 0, "setmetatable")?;

    let meta = match (argument(&arguments, 1)).kind() {
        Kind::Nil => None,
        Kind::Table(meta) => Some((*meta).clone()),
        _ => return Err(expected(&arguments, 1, "setmetatable", "nil or table")),
    };

    if let Some(existing) = &table.borrow().meta
        && !existing.borrow().get_str("__metatable").is_nil()
    {
        return Err(Error::message("cannot change a protected metatable"));
    }

    vm.set_metatable(&table, meta);
    Ok(vec![Value::Table(table)])
}

const KILOBYTE: f64 = 1024.0;

fn collectgarbage(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let option = match (argument(&arguments, 0)).kind() {
        Kind::Nil => b"collect".to_vec(),
        Kind::Str(text) => text.to_vec(),
        _ => return Err(expected(&arguments, 0, "collectgarbage", "string")),
    };

    match option.as_slice() {
        b"collect" | b"step" => {
            vm.collect_garbage();
            Ok(vec![Value::Int(0)])
        }
        b"count" => {
            let kilobytes = vm.memory() as f64 / KILOBYTE;
            Ok(vec![Value::Float(kilobytes)])
        }
        b"isrunning" => Ok(vec![Value::Bool(true)]),
        b"incremental" | b"generational" => Ok(vec![Value::str("incremental")]),
        b"stop" | b"restart" => Ok(vec![Value::Int(0)]),
        _ => Err(Error::message(format!(
            "bad argument #1 to 'collectgarbage' (invalid option '{}')",
            String::from_utf8_lossy(&option)
        ))),
    }
}

fn getmetatable(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let Some(meta) = vm.metatable(&argument(&arguments, 0)) else {
        return Ok(vec![Value::Nil]);
    };

    let protected = meta.borrow().get_str("__metatable");
    Ok(vec![if protected.is_nil() {
        Value::Table(meta)
    } else {
        protected
    }])
}

fn rawget(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let table = check_table(&arguments, 0, "rawget")?;
    let value = table.borrow().get(&argument(&arguments, 1));
    Ok(vec![value])
}

fn rawset(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let table = check_table(&arguments, 0, "rawset")?;
    table
        .borrow_mut()
        .set(argument(&arguments, 1), argument(&arguments, 2))
        .map_err(Error::message)?;
    Ok(vec![Value::Table(table)])
}

fn rawequal(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    if arguments.len() < 2 {
        return Err(bad_argument(arguments.len(), "rawequal", "value expected"));
    }

    Ok(vec![Value::Bool(
        argument(&arguments, 0).raw_equals(&argument(&arguments, 1)),
    )])
}

fn rawlen(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    match (argument(&arguments, 0)).kind() {
        Kind::Table(table) => Ok(vec![Value::Int(table.borrow().length())]),
        Kind::Str(text) => Ok(vec![Value::Int(text.len() as i64)]),
        _ => Err(bad_argument(0, "rawlen", "table or string expected")),
    }
}

fn load(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let chunk = match (argument(&arguments, 0)).kind() {
        Kind::Str(text) => (*text).clone(),
        Kind::Lua(_) | Kind::Native(_) => {
            let reader = argument(&arguments, 0);
            let mut source = Vec::new();

            loop {
                let piece = match vm.call(reader.clone(), Vec::new()) {
                    Ok(pieces) => first(pieces),
                    Err(error) => return Ok(vec![Value::Nil, error.value()]),
                };

                match piece.kind() {
                    Kind::Str(text) if !text.is_empty() => source.extend_from_slice(&text),
                    _ => break,
                }
            }

            Str::from(source)
        }
        _ => return Err(expected(&arguments, 0, "load", "string")),
    };

    vm.charge(chunk.len().saturating_mul(COMPILE_STEPS_PER_BYTE))?;

    let name = match (argument(&arguments, 1)).kind() {
        Kind::Str(name) => String::from_utf8_lossy(&name).into_owned(),
        _ => String::from_utf8_lossy(&chunk).into_owned(),
    };

    let is_binary = chunk.starts_with(b"\x1bLua");

    if let Kind::Str(mode) = argument(&arguments, 2).kind()
        && !mode.contains(if is_binary { &b'b' } else { &b't' })
    {
        let kind = if is_binary { "binary" } else { "text" };
        let mode = String::from_utf8_lossy(&mode);
        let problem = format!("attempt to load a {kind} chunk (mode is '{mode}')");
        return Ok(vec![Value::Nil, Value::str(&problem)]);
    }

    let loaded = if is_binary {
        vm.load_bytecode(&chunk)
    } else {
        vm.load(&chunk, &name)
    };

    match loaded {
        Ok(function) => {
            if let (Kind::Lua(closure), Some(environment)) = (function.kind(), arguments.get(3))
                && let Some(first) = closure.upvalues.first()
            {
                *first.borrow_mut() = crate::value::Upvalue::Closed(environment.clone());
            }

            Ok(vec![function])
        }
        Err(error) => Ok(vec![Value::Nil, error.value()]),
    }
}

fn unpack(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let list = argument(&arguments, 0);
    let start = optional_integer(&arguments, 1, "unpack", 1)?;

    let end = match arguments.get(2) {
        _ if arguments.get(2).is_none_or(Value::is_nil) => match vm.length(&list)?.kind() {
            Kind::Int(length) => length,
            _ => 0,
        },
        _ => check_integer(&arguments, 2, "unpack")?,
    };

    if start > end {
        return Ok(Vec::new());
    }

    if (end as i128 - start as i128) >= 1_000_000 {
        return Err(Error::message("too many results to unpack"));
    }

    let count = clamped_size(end - start + 1);
    vm.charge(count)?;
    vm.reserve(count * size_of::<Value>())?;
    let mut results = Vec::with_capacity(count);

    for index in start..=end {
        results.push(match list.kind() {
            Kind::Table(table) if table.borrow().meta.is_none() => table.borrow().get_int(index),
            _ => vm.index(&list, &Value::Int(index))?,
        });
    }

    Ok(results)
}

fn coroutine_of(
    arguments: &[Value],
    function: &str,
) -> Result<Rc<RefCell<crate::vm::Coroutine>>, Error> {
    match arguments.first().as_ref().map(|value| value.kind()) {
        Some(Kind::Thread(thread)) => Ok(thread.clone()),
        _ => Err(expected(arguments, 0, function, "coroutine")),
    }
}

fn install_coroutine(vm: &mut Vm) {
    let library = vm.new_table();
    let mut entries: Vec<(&'static str, Value)> = Vec::new();

    entries.push((
        "create",
        Value::native("create", |vm, arguments| {
            match arguments.first().as_ref().map(|value| value.kind()) {
                Some(body @ (Kind::Lua(_) | Kind::Native(_))) => {
                    Ok(vec![vm.create_coroutine(body.to_value())])
                }
                _ => Err(expected(&arguments, 0, "create", "function")),
            }
        }),
    ));
    entries.push((
        "resume",
        Value::native("resume", |vm, mut arguments| {
            let coroutine = coroutine_of(&arguments, "resume")?;
            arguments.remove(0);
            Ok(match vm.resume(&coroutine, arguments) {
                Ok(mut results) => {
                    results.insert(0, Value::Bool(true));
                    results
                }
                Err(error) => vec![Value::Bool(false), error.value()],
            })
        }),
    ));
    let yielder = Value::native("yield", |vm, arguments| {
        if !vm.is_yieldable() {
            return Err(Error::message("attempt to yield from outside a coroutine"));
        }

        Err(Error::Yield(arguments))
    });
    vm.yielder = Some(yielder.clone());
    entries.push(("yield", yielder));
    entries.push((
        "status",
        Value::native("status", |vm, arguments| {
            let coroutine = coroutine_of(&arguments, "status")?;
            let status = coroutine.borrow().status;
            let current = coroutine.borrow().id == vm.current;
            Ok(vec![Value::str(match status {
                _ if current => "running",
                Status::Suspended => "suspended",
                Status::Running => "running",
                Status::Normal => "normal",
                Status::Dead => "dead",
            })])
        }),
    ));
    entries.push((
        "running",
        Value::native("running", |vm, _| {
            let (thread, main) = vm.running();
            Ok(vec![thread, Value::Bool(main)])
        }),
    ));
    entries.push((
        "isyieldable",
        Value::native("isyieldable", |vm, arguments| {
            let yieldable = match arguments.first().map(Value::kind) {
                Some(Kind::Thread(coroutine)) => coroutine.borrow().id != 0,
                _ => vm.can_yield(),
            };

            Ok(vec![Value::Bool(yieldable)])
        }),
    ));
    entries.push((
        "close",
        Value::native("close", |vm, arguments| {
            let coroutine = coroutine_of(&arguments, "close")?;
            Ok(match vm.close_coroutine(&coroutine)? {
                Some(failure) => vec![Value::Bool(false), failure],
                None => vec![Value::Bool(true)],
            })
        }),
    ));
    entries.push((
        "wrap",
        Value::native("wrap", |vm, arguments| {
            let body = match arguments.first().as_ref().map(|value| value.kind()) {
                Some(body @ (Kind::Lua(_) | Kind::Native(_))) => body.to_value(),
                _ => return Err(expected(&arguments, 0, "wrap", "function")),
            };

            let created = vm.create_coroutine(body);

            Ok(vec![Value::native_holding(
                "wrap",
                vec![created],
                |vm, held, arguments| {
                    let coroutine = coroutine_of(held, "wrap")?;
                    vm.resume(&coroutine, arguments)
                        .map_err(|error| match error.value().kind() {
                            Kind::Str(text) if !text.starts_with(b"cannot resume") => {
                                Error::Runtime(Value::Str((*text).clone()))
                            }
                            Kind::Str(text) => Error::Runtime(Value::str(
                                &vm.located(&String::from_utf8_lossy(&text), 1),
                            )),
                            _ => Error::Runtime(error.value().clone()),
                        })
                },
            )])
        }),
    ));

    {
        let mut table = library.borrow_mut();

        for (name, value) in entries {
            table.set_str(name, value);
        }
    }

    vm.set_global("coroutine", Value::Table(library));
}

pub fn install(vm: &mut Vm) {
    let functions: Vec<(&'static str, Value)> = vec![
        ("print", Value::native("print", print)),
        (
            "tonumber",
            Value::native_answering("tonumber", tonumber, tonumber_answer),
        ),
        (
            "tostring",
            Value::native_with_quick("tostring", tostring, tostring_quick),
        ),
        ("type", type_function(vm)),
        ("next", Value::native_with_quick("next", next, next_quick)),
        ("pairs", Value::native("pairs", pairs)),
        (
            "select",
            Value::native_with_quick("select", select, select_quick),
        ),
        ("error", Value::native("error", error)),
        ("assert", Value::native("assert", assert)),
        ("setmetatable", Value::native("setmetatable", setmetatable)),
        (
            "collectgarbage",
            Value::native("collectgarbage", collectgarbage),
        ),
        ("getmetatable", Value::native("getmetatable", getmetatable)),
        (
            "rawget",
            Value::native_answering("rawget", rawget, rawget_answer),
        ),
        ("rawset", Value::native("rawset", rawset)),
        (
            "rawequal",
            Value::native_answering("rawequal", rawequal, |arguments| match arguments {
                [left, right] => Some(Value::Bool(left.raw_equals(right))),
                _ => None,
            }),
        ),
        (
            "rawlen",
            Value::native_answering("rawlen", rawlen, rawlen_answer),
        ),
        ("load", Value::native("load", load)),
    ];

    for (name, value) in functions {
        vm.set_global(name, value);
    }

    let step = Value::native_with_quick("ipairs_step", ipairs_step, ipairs_step_quick);
    vm.set_global(
        "ipairs",
        Value::native("ipairs", move |_, arguments| {
            if arguments.is_empty() {
                return Err(bad_argument(0, "ipairs", "table expected, got no value"));
            }

            Ok(vec![step.clone(), argument(&arguments, 0), Value::Int(0)])
        }),
    );

    let protected = Value::native("pcall", pcall);
    let handled = Value::native("xpcall", xpcall);
    vm.pcall = Some(protected.clone());
    vm.xpcall = Some(handled.clone());
    vm.pairs = Some(vm.global("pairs"));
    vm.set_global("pcall", protected);
    vm.set_global("xpcall", handled);
    vm.set_global("unpack", Value::native("unpack", unpack));
    vm.set_global("_VERSION", Value::str("Lua 5.5"));
    let globals = Value::Table(vm.globals.clone());
    vm.set_global("_G", globals);
    install_coroutine(vm);
    crate::tablelib::install(vm);
    crate::mathlib::install(vm);
    crate::stringlib::install(vm);
    crate::utf8lib::install(vm);
    crate::baseextra::install(vm);
    let _ = number_text;
}
