use std::collections::HashMap;
use std::rc::Rc;

use astral_pluto_vm::{Error, HookMask, TableRef, Value, Vm};

const BOOTSTRAP: &str = include_str!("vm-bootstrap.lua");

pub fn text_of(value: &Value) -> String {
    String::from_utf8_lossy(&bytes_of(value)).into_owned()
}

pub fn bytes_of(value: &Value) -> Vec<u8> {
    value
        .as_bytes()
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default()
}

pub fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or(Value::Nil)
}

pub fn library(vm: &mut Vm, functions: Vec<(&'static str, Value)>) -> TableRef {
    let table = vm.new_table();

    {
        let mut borrowed = table.borrow_mut();

        for (name, function) in functions {
            borrowed.set_str(name, function);
        }
    }

    table
}

#[expect(clippy::needless_pass_by_value)]
fn sethook(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let hook = argument(&arguments, 0);

    if hook.is_nil() {
        vm.set_hook(None, HookMask::default());
        return Ok(Vec::new());
    }

    let count = arguments
        .get(2)
        .and_then(Value::to_integer)
        .and_then(|count| u32::try_from(count).ok())
        .unwrap_or(0);
    let lines = text_of(&argument(&arguments, 1)).contains('l');
    let called = hook.clone();
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, _| {
            vm.call(called.clone(), vec![Value::str("count")])
                .map(|_| ())
        })),
        HookMask { count, lines },
    );
    Ok(Vec::new())
}

fn install_debug(vm: &mut Vm) {
    let debug = match vm.global("debug").table() {
        Some(table) => (*table).clone(),
        None => {
            let table = vm.new_table();
            vm.set_global("debug", Value::Table(table.clone()));
            table
        }
    };

    debug
        .borrow_mut()
        .set_str("sethook", Value::native("sethook", sethook));
}

fn message_of(error: &Error) -> String {
    text_of(&error.value())
}

pub fn run(files: &[String], environment: &[(&str, &str)]) -> Result<(), String> {
    let Some((main, rest)) = files.split_first() else {
        return Err("lua: no file to run".into());
    };

    let environment: HashMap<String, String> = environment
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    let mut vm = Vm::new();
    crate::vm_io::install(&mut vm);
    crate::vm_os::install(&mut vm, environment);
    install_debug(&mut vm);
    crate::vm_modules::install(&mut vm);

    let arg = vm.new_table();

    for (index, file) in files.iter().enumerate() {
        arg.borrow_mut()
            .set(Value::Int(index as i64), Value::str(file))
            .map_err(String::from)?;
    }

    vm.set_global("arg", Value::Table(arg));

    let bootstrap = vm
        .load(BOOTSTRAP.as_bytes(), "=vm-bootstrap")
        .map_err(|error| message_of(&error))?;
    vm.call(bootstrap, Vec::new())
        .map_err(|error| message_of(&error))?;

    let source = std::fs::read(main).map_err(|error| format!("{main}: {error}"))?;
    let chunk = vm
        .load(&source, &format!("@{main}"))
        .map_err(|error| format!("{main}: {}", message_of(&error)))?;
    let arguments = rest.iter().map(|file| Value::str(file)).collect();
    vm.call(chunk, arguments)
        .map_err(|error| message_of(&error))?;
    Ok(())
}
