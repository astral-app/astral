use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use astral_pluto::includes;
use astral_pluto_vm::{Closure, Error, HookMask, Kind, Value, Vm, display, dump};
use toml::Table;

const PRELUDE: &str = include_str!("upstream/prelude.pluto");
const SKIPPED: &str = include_str!("upstream/skipped.toml");
const FOLDER_VARIABLE: &str = "PLUTO_TESTES";
const MEMORY_LIMIT: usize = 512 << 20;
const SLICE: u32 = 1_000_000;
const MAX_SLICES: usize = 4_000;

fn folder() -> PathBuf {
    std::env::var_os(FOLDER_VARIABLE).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../pluto/tests/corpus"),
        PathBuf::from,
    )
}

fn files(folder: &Path) -> Vec<String> {
    let mut names = Vec::new();

    for part in ["", "pluto"] {
        let entries = std::fs::read_dir(folder.join(part)).expect("folder of upstream tests");

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_test = name.ends_with(".lua") || (!part.is_empty() && name.ends_with(".pluto"));

            if is_test {
                names.push(Path::new(part).join(name).to_string_lossy().into_owned());
            }
        }
    }

    names.sort();
    names
}

fn field<'a>(entry: &'a Table, name: &str) -> Option<&'a str> {
    entry.get(name).and_then(toml::Value::as_str)
}

fn texts<'a>(entry: &'a Table, name: &str) -> impl Iterator<Item = &'a str> {
    entry
        .get(name)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
}

type Span = std::ops::RangeInclusive<usize>;

fn line_with(lines: &[&str], text: &str, after: usize) -> Option<usize> {
    lines[after..]
        .iter()
        .position(|line| line.contains(text))
        .map(|offset| after + offset)
}

/// The outermost `do` block, or test function, around the line that contains `text`.
fn block_around(lines: &[&str], text: &str) -> Option<Span> {
    let inside = line_with(lines, text, 0)?;
    let opens = |line: &&str| line.starts_with("do") || line.starts_with("if ");
    let first = lines[..=inside].iter().rposition(opens)?;
    let last = inside
        + lines[inside..]
            .iter()
            .position(|line| line.starts_with("end"))?;

    Some(first..=last)
}

fn skipped_span(lines: &[&str], entry: &Table) -> Option<Span> {
    if let Some(text) = field(entry, "block") {
        return block_around(lines, text);
    }

    if let Some(text) = field(entry, "line") {
        let line = line_with(lines, text, 0)?;
        return Some(line..=line);
    }

    let first = line_with(lines, field(entry, "from")?, 0)?;
    Some(first..=line_with(lines, field(entry, "through")?, first)?)
}

/// Empties the skipped lines, so the others keep their numbers.
fn prepare(source: &str, entries: &[&Table]) -> Result<String, String> {
    let mut lines: Vec<&str> = source.split('\n').collect();

    for entry in entries {
        if let Some(text) = field(entry, "every") {
            for line in &mut lines {
                if line.contains(text) {
                    *line = "";
                }
            }

            continue;
        }

        for text in texts(entry, "blocks") {
            let span = block_around(&lines, text)
                .ok_or_else(|| format!("no block in the file has this text: {text}"))?;
            lines[span].fill("");
        }

        if entry.contains_key("blocks") {
            continue;
        }

        let span = skipped_span(&lines, entry)
            .ok_or_else(|| format!("nothing in the file matches this skip: {entry}"))?;
        lines[span].fill("");
    }

    Ok(lines.join("\n"))
}

fn closure_at(arguments: &[Value]) -> Option<Rc<Closure>> {
    match arguments.first().map(Value::kind) {
        Some(Kind::Lua(closure)) => Some((*closure).clone()),
        _ => None,
    }
}

fn number_at(arguments: &[Value], index: usize) -> Option<usize> {
    match arguments.get(index).map(Value::kind) {
        Some(Kind::Int(number)) => usize::try_from(number - 1).ok(),
        _ => None,
    }
}

fn upvalue_id(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let id = closure_at(&arguments)
        .zip(number_at(&arguments, 1))
        .and_then(|(closure, index)| {
            let shared = closure.upvalues.get(index)?;
            Some(Value::Int(Rc::as_ptr(shared).addr() as i64))
        });

    Ok(id.into_iter().collect())
}

fn dump_function(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let closure = closure_at(&arguments).ok_or_else(|| Error::message("a function is needed"))?;

    Ok(vec![Value::bytes(&dump(&closure.proto, false))])
}

/// Adds the parts of the standard library that plugins don't get but the tests lean on.
fn install_helpers(vm: &mut Vm, folder: &Path) {
    let folder = folder.to_owned();

    let read_file = move |_: &mut Vm, arguments: Vec<Value>| {
        let name = arguments.first().map(display).unwrap_or_default();
        let bytes = std::fs::read(folder.join(name)).ok();
        Ok(bytes.iter().map(|bytes| Value::bytes(bytes)).collect())
    };

    let debug = vm.debug_library();
    debug
        .borrow_mut()
        .set_str("upvalueid", Value::native("upvalueid", upvalue_id));
    vm.set_global("debug", Value::Table(debug));
    vm.set_global("read_file", Value::native("read_file", read_file));
    vm.set_global("dump_function", Value::native("dump", dump_function));
}

fn run(source: &[u8], name: &str, folder: &Path, limited: bool) -> Result<(), String> {
    let mut vm = Vm::new();
    vm.output = Box::new(|_| ());
    vm.set_memory_limit(MEMORY_LIMIT);

    if limited {
        let slices = std::cell::Cell::new(0);

        let stop = move |vm: &mut Vm, _| {
            slices.set(slices.get() + 1);

            if slices.get() < MAX_SLICES {
                return Ok(());
            }

            Err(vm.runtime_error("the test takes too long"))
        };

        let mask = HookMask {
            count: SLICE,
            lines: false,
        };

        vm.set_hook(Some(Rc::new(stop)), mask);
    }

    install_helpers(&mut vm, folder);
    let failure = |error: Error| display(&error.value());
    vm.run(PRELUDE.as_bytes(), "=prelude").map_err(failure)?;
    includes::from_folder(
        folder,
        |source| Cow::Borrowed(source),
        || vm.run(source, &format!("@{name}")).map_err(failure),
    )?;

    Ok(())
}

fn check(folder: &Path, name: &str, entries: &[&Table]) -> Result<(), String> {
    let bytes = std::fs::read(folder.join(name)).map_err(|error| error.to_string())?;
    let source: String = bytes.iter().map(|byte| char::from(*byte)).collect();
    let source: Vec<u8> = prepare(&source, entries)?
        .chars()
        .map(|character| character as u8)
        .collect();
    run(&source, name, folder, true)?;

    run(&source, name, folder, false).map_err(|problem| format!("without a budget: {problem}"))
}

#[test]
fn plutos_own_tests_pass() {
    let skipped: Table = SKIPPED.parse().expect("valid list of skipped tests");
    let folder = folder();
    let mut failures = Vec::new();

    for name in files(&folder) {
        let entries: Vec<&Table> = skipped
            .get(&name)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_table)
            .collect();
        assert!(
            entries
                .iter()
                .all(|entry| field(entry, "reason").is_some_and(|reason| !reason.is_empty())),
            "{name} skips something without a reason"
        );
        let is_skipped = entries.iter().any(|entry| entry.len() == 1);

        if is_skipped {
            continue;
        }

        if let Err(problem) = check(&folder, &name, &entries) {
            failures.push(format!("{name}: {problem}"));
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
