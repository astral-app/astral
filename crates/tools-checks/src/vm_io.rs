use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use astral_pluto_vm::{Error, Kind, Value, Vm};

use crate::vm_runner::{argument, bytes_of, library, text_of};

struct File {
    data: Vec<u8>,
    position: usize,
    appending_to: Option<String>,
}

impl File {
    fn read_line(&mut self, keep_newline: bool) -> Option<Vec<u8>> {
        let rest = self
            .data
            .get(self.position..)
            .filter(|rest| !rest.is_empty())?;

        let (line, consumed) = match rest.iter().position(|byte| *byte == b'\n') {
            Some(index) if keep_newline => (&rest[..=index], index + 1),
            Some(index) => (&rest[..index], index + 1),
            None => (rest, rest.len()),
        };

        let line = line.to_vec();
        self.position += consumed;
        Some(line)
    }

    fn read_all(&mut self) -> Vec<u8> {
        let rest = self.data.get(self.position..).unwrap_or_default().to_vec();
        self.position = self.data.len();
        rest
    }

    fn read_count(&mut self, count: usize) -> Option<Vec<u8>> {
        if self.position >= self.data.len() && count > 0 {
            return None;
        }

        let end = (self.position + count).min(self.data.len());
        let chunk = self.data[self.position..end].to_vec();
        self.position = end;
        Some(chunk)
    }

    fn read(&mut self, format: &Value) -> Value {
        let read = match format.kind() {
            Kind::Int(count) => self.read_count(usize::try_from(count).unwrap_or(0)),
            _ => match text_of(format).trim_start_matches('*').chars().next() {
                Some('a') => Some(self.read_all()),
                Some('L') => self.read_line(true),
                _ => self.read_line(false),
            },
        };

        read.map_or(Value::Nil, |bytes| Value::bytes(&bytes))
    }

    fn append(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let Some(path) = &self.appending_to else {
            self.data.extend_from_slice(bytes);
            return Ok(());
        };

        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?
            .write_all(bytes)
    }
}

fn file_value(vm: &mut Vm, file: File) -> Value {
    let state = Rc::new(RefCell::new(file));
    let reader = state.clone();
    let read = Value::native("read", move |_, arguments| {
        let mut file = reader.borrow_mut();

        if arguments.len() < 2 {
            return Ok(vec![file.read(&Value::str("l"))]);
        }

        Ok(arguments[1..]
            .iter()
            .map(|format| file.read(format))
            .collect())
    });
    let liner = state.clone();
    let lines = Value::native("lines", move |_, _| {
        let source = liner.clone();
        Ok(vec![Value::native("lines_iterator", move |_, _| {
            let line = source.borrow_mut().read_line(false);
            Ok(vec![line.map_or(Value::Nil, |line| Value::bytes(&line))])
        })])
    });
    let writer = state;
    let write = Value::native("write", move |_, arguments| {
        let mut file = writer.borrow_mut();

        for value in arguments.iter().skip(1) {
            file.append(&bytes_of(value))
                .map_err(|error| Error::message(error.to_string()))?;
        }

        Ok(vec![argument(&arguments, 0)])
    });
    let close = Value::native("close", |_, _| Ok(vec![Value::Bool(true)]));
    Value::Table(library(
        vm,
        vec![
            ("read", read),
            ("lines", lines),
            ("write", write),
            ("close", close),
        ],
    ))
}

fn open(vm: &mut Vm, arguments: &[Value]) -> Result<Vec<Value>, Error> {
    let path = text_of(&argument(arguments, 0));
    let mode = arguments.get(1).map(text_of).unwrap_or_else(|| "r".into());

    let failure = |error: std::io::Error| {
        Ok(vec![
            Value::Nil,
            Value::str(&format!("{path}: {error}")),
            Value::Int(i64::from(error.raw_os_error().unwrap_or(2))),
        ])
    };

    let file = if mode.starts_with('a') {
        File {
            data: Vec::new(),
            position: 0,
            appending_to: Some(path.clone()),
        }
    } else {
        match std::fs::read(&path) {
            Ok(data) => File {
                data,
                position: 0,
                appending_to: None,
            },
            Err(error) => return failure(error),
        }
    };

    Ok(vec![file_value(vm, file)])
}

fn write(_: &mut Vm, arguments: &[Value]) -> Result<Vec<Value>, Error> {
    let mut out = std::io::stdout().lock();

    for value in arguments {
        out.write_all(&bytes_of(value))
            .map_err(|error| Error::message(error.to_string()))?;
    }

    Ok(Vec::new())
}

pub fn install(vm: &mut Vm) {
    let io = library(
        vm,
        vec![
            (
                "open",
                Value::native("open", |vm, arguments| open(vm, &arguments)),
            ),
            (
                "write",
                Value::native("write", |vm, arguments| write(vm, &arguments)),
            ),
        ],
    );
    vm.set_global("io", Value::Table(io));
}
