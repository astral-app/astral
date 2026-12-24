use crate::base::{argument, bad_argument, check_bytes, check_integer, clamped_size};
use crate::load::{PF_VAHID, PF_VATAB};
use crate::value::{Closure, Kind, TableRef, Value};
use crate::vm::{Error, FrameInfo, Vm, chunk_id};

type Results = Result<Vec<Value>, Error>;

const KNOWN_OPTIONS: &[u8] = b"SlnrutLf";
const DEFAULT_OPTIONS: &[u8] = b"flnSrtu";
const FIRST_LEVELS: usize = 10;
const LAST_LEVELS: usize = 11;

fn describe_closure(closure: &Closure) -> FrameInfo {
    let proto = &closure.proto;

    FrameInfo {
        source: proto.source.clone(),
        current_line: -1,
        line_defined: proto.line_defined,
        last_line_defined: proto.last_line_defined,
        is_main: proto.line_defined == 0,
        params: proto.params,
        upvalues: closure.upvalues.len(),
        is_vararg: proto.flag & (PF_VAHID | PF_VATAB) != 0,
    }
}

fn active_lines(vm: &mut Vm, function: &Value) -> Result<Value, Error> {
    let Kind::Lua(closure) = function.kind() else {
        return Ok(Value::Nil);
    };

    let lines = vm.new_table();

    for line in (0..closure.proto.code.len()).filter_map(|pc| closure.proto.line(pc)) {
        lines
            .borrow_mut()
            .set(Value::Int(i64::from(line)), Value::Bool(true))
            .map_err(Error::message)?;
    }

    Ok(Value::Table(lines))
}

fn fill(record: &TableRef, options: &[u8], info: Option<&FrameInfo>) {
    let mut record = record.borrow_mut();
    let number = |pick: fn(&FrameInfo) -> i32| Value::Int(info.map_or(-1, pick).into());
    let count = |pick: fn(&FrameInfo) -> usize| Value::Int(info.map_or(0, pick) as i64);
    let source = info.map_or(&b"=[C]"[..], |info| &info.source);

    let what = match info {
        None => "C",
        Some(info) if info.is_main => "main",
        Some(_) => "Lua",
    };

    if options.contains(&b'S') {
        record.set_str("source", Value::bytes(source));
        record.set_str("short_src", Value::str(&chunk_id(source)));
        record.set_str("linedefined", number(|info| info.line_defined));
        record.set_str("lastlinedefined", number(|info| info.last_line_defined));
        record.set_str("what", Value::str(what));
    }

    if options.contains(&b'l') {
        record.set_str("currentline", number(|info| info.current_line));
    }

    if options.contains(&b'u') {
        record.set_str("nups", count(|info| info.upvalues));
        record.set_str("nparams", count(|info| info.params));
        record.set_str(
            "isvararg",
            Value::Bool(info.is_none_or(|info| info.is_vararg)),
        );
    }

    if options.contains(&b'n') {
        record.set_str("namewhat", Value::str(""));
    }

    if options.contains(&b'r') {
        record.set_str("ftransfer", Value::Int(0));
        record.set_str("ntransfer", Value::Int(0));
    }

    if options.contains(&b't') {
        record.set_str("istailcall", Value::Bool(false));
        record.set_str("extraargs", Value::Int(0));
    }
}

fn getinfo(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let options = if argument(&arguments, 1).is_nil() {
        DEFAULT_OPTIONS.to_vec()
    } else {
        check_bytes(&arguments, 1, "getinfo")?.to_vec()
    };

    if options.iter().any(|option| !KNOWN_OPTIONS.contains(option)) {
        return Err(bad_argument(1, "getinfo", "invalid option"));
    }

    let subject = argument(&arguments, 0);
    let mut name = None;

    let (info, function) = match subject.kind() {
        Kind::Lua(closure) => (Some(describe_closure(&closure)), subject),
        Kind::Native(_) => (None, subject),
        _ => {
            let level = check_integer(&arguments, 0, "getinfo")?;

            match usize::try_from(level) {
                Ok(0) => (None, Value::native("getinfo", getinfo)),
                Ok(level) => match vm.frame_info(level - 1) {
                    Some(info) => {
                        name = vm.frame_name(level - 1);
                        (Some(info), vm.frame_function(level - 1).unwrap_or_default())
                    }
                    None => return Ok(vec![Value::Nil]),
                },
                Err(_) => return Ok(vec![Value::Nil]),
            }
        }
    };

    let record = vm.new_table();
    fill(&record, &options, info.as_ref());

    if options.contains(&b'n')
        && let Some((name, kind)) = name
    {
        let mut record = record.borrow_mut();
        record.set_str("name", Value::Str(name));
        record.set_str("namewhat", Value::str(&kind.to_string_lossy()));
    }

    if options.contains(&b'L') {
        let lines = active_lines(vm, &function)?;
        record.borrow_mut().set_str("activelines", lines);
    }

    if options.contains(&b'f') {
        record.borrow_mut().set_str("func", function);
    }

    Ok(vec![Value::Table(record)])
}

fn traceback_line(info: &FrameInfo) -> String {
    let source = chunk_id(&info.source);

    let place = if info.is_main {
        "main chunk".to_owned()
    } else {
        format!("function <{source}:{}>", info.line_defined)
    };

    format!("\n\t{source}:{}: in {place}", info.current_line)
}

fn traceback(vm: &mut Vm, mut arguments: Vec<Value>) -> Results {
    let is_thread = matches!(argument(&arguments, 0).kind(), Kind::Thread(_));

    if is_thread {
        arguments.remove(0);
    }

    let message = argument(&arguments, 0);

    if !message.is_nil() && !matches!(message.kind(), Kind::Str(_) | Kind::Int(_) | Kind::Float(_))
    {
        return Ok(vec![message]);
    }

    let mut text = if message.is_nil() {
        Vec::new()
    } else {
        let mut text = check_bytes(&arguments, 0, "traceback")?.to_vec();
        text.push(b'\n');
        text
    };

    text.extend_from_slice(b"stack traceback:");

    if is_thread {
        return Ok(vec![Value::bytes(&text)]);
    }

    let first = if argument(&arguments, 1).is_nil() {
        0
    } else {
        clamped_size(check_integer(&arguments, 1, "traceback")?.saturating_sub(1))
    };

    let count = vm.frame_count();
    let skipped = first.saturating_add(FIRST_LEVELS)..count.saturating_sub(LAST_LEVELS);

    for level in first..count {
        if level == skipped.start && !skipped.is_empty() {
            let note = format!("\n\t...\t(skipping {} levels)", skipped.len());
            text.extend_from_slice(note.as_bytes());
        }

        if !skipped.contains(&level)
            && let Some(info) = vm.frame_info(level)
        {
            text.extend_from_slice(traceback_line(&info).as_bytes());
        }
    }

    Ok(vec![Value::bytes(&text)])
}

impl Vm {
    /// The part of the debug library that cannot reach into other functions.
    pub fn debug_library(&mut self) -> TableRef {
        let library = self.new_table();
        library
            .borrow_mut()
            .set_str("getinfo", Value::native("getinfo", getinfo));
        library
            .borrow_mut()
            .set_str("traceback", Value::native("traceback", traceback));
        library
    }
}
