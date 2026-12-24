use std::rc::Rc;

use crate::base::{argument, bad_argument, check_bytes, check_function, check_integer};
use crate::base::{expected, optional_integer};
use crate::value::{Kind, TableRef, Userdata, Value, number_text, quote_utf8};
use crate::vm::{Error, Vm};

type Results = Result<Vec<Value>, Error>;

const VERSION: &str = "Pluto 0.14.1";
const VALUE_STEPS: usize = 16;
const DUMP_DEPTH: usize = 180;
const TOO_DEEP: &str = "C stack overflow";

fn range(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let (start, end, step) = if argument(&arguments, 1).is_nil() {
        (1, check_integer(&arguments, 0, "range")?, 1)
    } else {
        (
            check_integer(&arguments, 0, "range")?,
            check_integer(&arguments, 1, "range")?,
            optional_integer(&arguments, 2, "range", 1)?,
        )
    };

    if step < 1 && start <= end {
        return Err(bad_argument(2, "range", "step must be positive"));
    }

    let list = vm.fresh_table(0, 0);
    let mut next = Some(start);
    let mut index = 1;

    while let Some(value) = next.filter(|value| *value <= end) {
        list.borrow_mut()
            .set(Value::Int(index), Value::Int(value))
            .map_err(Error::message)?;
        vm.charge(1)?;
        vm.check_memory()?;
        next = value.checked_add(step);
        index += 1;
    }

    Ok(vec![Value::Table(list)])
}

fn version_parts(text: &[u8]) -> Vec<i64> {
    text.split(|byte| matches!(byte, b'-' | b'.'))
        .map(|part| {
            let digits = part.iter().take_while(|byte| byte.is_ascii_digit()).count();
            std::str::from_utf8(&part[..digits])
                .ok()
                .and_then(|digits| digits.parse().ok())
                .unwrap_or(-1)
        })
        .collect()
}

fn compareversions(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let texts = arguments.iter().take(2).filter_map(Value::str_bytes);
    vm.charge(texts.map(<[u8]>::len).sum())?;
    let mut left = version_parts(&check_bytes(&arguments, 0, "compareversions")?);
    let mut right = version_parts(&check_bytes(&arguments, 1, "compareversions")?);
    let length = left.len().max(right.len());
    left.resize(length, 0);
    right.resize(length, 0);
    Ok(vec![Value::Int(left.cmp(&right) as i64)])
}

fn newuserdata(vm: &mut Vm, _: Vec<Value>) -> Results {
    let userdata = Userdata::holding(());
    *userdata.meta.borrow_mut() = Some(vm.new_table());
    Ok(vec![Value::Userdata(Rc::new(userdata))])
}

fn warn(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let mut warning = check_bytes(&arguments, 0, "warn")?.to_vec();

    for index in 1..arguments.len() {
        warning.extend_from_slice(&check_bytes(&arguments, index, "warn")?);
    }

    if let Some(warnings) = &mut vm.warnings {
        warnings.extend_from_slice(&warning);
        warnings.push(b'\n');
    }

    Ok(Vec::new())
}

fn wcall(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let function = check_function(&arguments, 0, "wcall")?;
    let outer = vm.warnings.replace(Vec::new());
    let outcome = vm.call(function, Vec::new());
    let warnings = std::mem::replace(&mut vm.warnings, outer).unwrap_or_default();
    outcome?;
    Ok(vec![Value::bytes(&warnings)])
}

fn callonce(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let function = check_function(&arguments, 0, "callonce")?;
    let place = vm.call_site();

    if let Some((_, result)) = vm.called_once.iter().find(|(known, _)| *known == place) {
        return Ok(vec![result.clone()]);
    }

    let result = vm
        .call(function, Vec::new())?
        .into_iter()
        .next()
        .unwrap_or_default();
    vm.called_once.push((place, result.clone()));
    Ok(vec![result])
}

struct Dump {
    text: Vec<u8>,
    exported: bool,
    parents: Vec<TableRef>,
}

impl Dump {
    fn indent(&mut self, depth: usize) {
        self.text.resize(self.text.len() + depth, b'\t');
    }

    fn number(&mut self, value: &Value) {
        let text = match value.float() {
            Some(float) if self.exported && float.is_nan() => "0/0".to_owned(),
            Some(f64::INFINITY) if self.exported => "math.huge".to_owned(),
            Some(f64::NEG_INFINITY) if self.exported => "-math.huge".to_owned(),
            _ => number_text(value),
        };

        self.text.extend_from_slice(text.as_bytes());
    }

    fn value(&mut self, vm: &mut Vm, value: &Value, is_key: bool) -> Result<(), Error> {
        let bytes = value.str_bytes().map_or(0, <[u8]>::len);
        vm.charge(VALUE_STEPS + self.parents.len() + bytes)?;
        vm.reserve(self.text.len() + bytes)?;

        match value.kind() {
            Kind::Table(table) => return self.table(vm, &table),
            Kind::Int(_) | Kind::Float(_) => self.number(value),
            Kind::Str(text) => {
                if !self.exported && !is_key {
                    let label = format!("string({}) ", text.len());
                    self.text.extend_from_slice(label.as_bytes());
                }

                self.text.extend_from_slice(&quote_utf8(&text));
            }
            Kind::Nil | Kind::Bool(_) => self.described(vm, value)?,
            Kind::Lua(_) | Kind::Native(_) if self.exported => {
                return Err(Error::message("Can't export C function"));
            }
            _ if self.exported => {
                return Err(Error::message(format!(
                    "can not export variables of type {}",
                    value.type_name()
                )));
            }
            _ => self.described(vm, value)?,
        }

        Ok(())
    }

    fn described(&mut self, vm: &mut Vm, value: &Value) -> Result<(), Error> {
        let text = vm.tostring(value)?;
        self.text
            .extend_from_slice(text.str_bytes().unwrap_or_default());
        Ok(())
    }

    fn table(&mut self, vm: &mut Vm, table: &TableRef) -> Result<(), Error> {
        if self.parents.iter().any(|parent| Rc::ptr_eq(parent, table)) {
            if self.exported {
                return Err(Error::message("Can't export recursive table"));
            }

            self.text.extend_from_slice(b"*RECURSION*");
            return Ok(());
        }

        if self.parents.len() >= DUMP_DEPTH {
            return Err(Error::message(TOO_DEEP));
        }

        self.parents.push(table.clone());
        let depth = self.parents.len();

        let name = match &table.borrow().meta {
            Some(meta) if !self.exported => meta.borrow().get_str("__name"),
            _ => Value::Nil,
        };

        let mut key = Value::Nil;
        let mut empty = true;
        self.text.push(b'{');

        loop {
            let entry = table.borrow().next(&key).map_err(Error::message)?;

            let Some((next_key, value)) = entry else {
                break;
            };

            if std::mem::take(&mut empty) {
                if !name.is_nil() {
                    self.text.extend_from_slice(b" -- ");
                    self.described(vm, &name)?;
                }

                self.text.push(b'\n');
            }

            self.indent(depth);
            self.text.push(b'[');
            self.value(vm, &next_key, true)?;
            self.text.extend_from_slice(b"] = ");
            self.value(vm, &value, false)?;
            self.text.extend_from_slice(b",\n");
            key = next_key;
        }

        if !empty {
            self.indent(depth - 1);
        } else if !name.is_nil() {
            self.text.extend_from_slice(b" --[[ ");
            self.described(vm, &name)?;
            self.text.extend_from_slice(b" ]] ");
        }

        self.text.push(b'}');
        self.parents.pop();
        Ok(())
    }
}

fn dump(vm: &mut Vm, value: &Value, exported: bool) -> Results {
    let mut dump = Dump {
        text: Vec::new(),
        exported,
        parents: Vec::new(),
    };

    dump.value(vm, value, false)?;
    Ok(vec![Value::bytes(&dump.text)])
}

fn dumpvar(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    match arguments.first() {
        None => Ok(vec![Value::str("(no value)")]),
        Some(value) => dump(vm, value, false),
    }
}

fn exportvar(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    match arguments.first() {
        None => Err(bad_argument(0, "exportvar", "value expected")),
        Some(value) => dump(vm, value, true),
    }
}

fn xresume(vm: &mut Vm, mut arguments: Vec<Value>) -> Results {
    let coroutine = match arguments.first().map(Value::kind) {
        Some(Kind::Thread(thread)) => (*thread).clone(),
        _ => return Err(expected(&arguments, 0, "xresume", "coroutine")),
    };

    arguments.remove(0);
    vm.resume(&coroutine, arguments).map_err(Error::unlocated)
}

pub fn install(vm: &mut Vm) {
    let math = vm.global("math");

    for name in ["sdiv", "udiv", "smod", "umod"] {
        if let Some(math) = math.table() {
            let function = math.borrow().get_str(name);
            vm.set_global(name, function);
        }
    }

    for (name, function) in [
        ("range", Value::native("range", range)),
        (
            "compareversions",
            Value::native("compareversions", compareversions),
        ),
        ("newuserdata", Value::native("newuserdata", newuserdata)),
        ("warn", Value::native("warn", warn)),
        ("wcall", Value::native("wcall", wcall)),
        ("callonce", Value::native("callonce", callonce)),
        ("dumpvar", Value::native("dumpvar", dumpvar)),
        ("exportvar", Value::native("exportvar", exportvar)),
        ("utonumber", vm.global("tonumber")),
        ("utostring", vm.global("tostring")),
        ("_PVERSION", Value::str(VERSION)),
    ] {
        vm.set_global(name, function);
    }

    if let Some(coroutine) = vm.global("coroutine").table() {
        coroutine
            .borrow_mut()
            .set_str("xresume", Value::native("xresume", xresume));
    }

    if let Some(string) = vm.global("string").table() {
        let format = string.borrow().get_str("format");
        string.borrow_mut().set_str("uformat", format);
    }
}
