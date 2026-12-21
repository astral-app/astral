use std::collections::HashMap;

use astral_pluto_vm::{Error, Value, Vm};

use crate::plugin_tests::format_utc;
use crate::vm_runner::{argument, library, text_of};

fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

fn date(_: &mut Vm, arguments: &[Value]) -> Result<Vec<Value>, Error> {
    let format = arguments
        .first()
        .map(text_of)
        .unwrap_or_else(|| "%Y-%m-%d %H:%M:%S".into());
    let seconds = arguments
        .get(1)
        .and_then(Value::to_integer)
        .unwrap_or_else(unix_seconds);
    let formatted = format_utc(&format, seconds).map_err(Error::message)?;
    Ok(vec![Value::str(&formatted)])
}

pub fn install(vm: &mut Vm, environment: HashMap<String, String>) {
    let started = std::time::Instant::now();
    let getenv = Value::native("getenv", move |_, arguments| {
        let name = text_of(&argument(&arguments, 0));
        let value = environment
            .get(&name)
            .cloned()
            .or_else(|| std::env::var(&name).ok());
        Ok(vec![value.map_or(Value::Nil, |value| Value::str(&value))])
    });
    let clock = Value::native("clock", move |_, _| {
        Ok(vec![Value::Float(started.elapsed().as_secs_f64())])
    });
    let time = Value::native("time", |_, _| Ok(vec![Value::Int(unix_seconds())]));
    let os = library(
        vm,
        vec![
            ("getenv", getenv),
            ("clock", clock),
            ("time", time),
            (
                "date",
                Value::native("date", |vm, arguments| date(vm, &arguments)),
            ),
        ],
    );
    vm.set_global("os", Value::Table(os));
}
